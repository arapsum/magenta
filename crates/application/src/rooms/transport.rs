use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{
    WebPkiSupportedAlgorithms, ring as tls_ring, verify_tls13_signature_with_raw_key,
};
use rustls::pki_types::{
    CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer,
    UnixTime,
};
use rustls::server::AlwaysResolvesServerRawPublicKeys;
use rustls::sign::CertifiedKey;
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, ServerConfig, ServerConnection,
    SignatureScheme, StreamOwned, version,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::state::Session;
use super::{RoomAction, RoomError, RoomRole, RoomSnapshot, digest, hash_matches};

const MAX_REQUEST_BYTES: usize = 2 * 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 20 * 1024 * 1024;
const SOCKET_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Request {
    Join {
        room_id: String,
        invite: String,
        name: String,
    },
    Member {
        room_id: String,
        member_id: String,
        token: String,
        operation: Operation,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Operation {
    Poll,
    Invite(RoomRole),
    Revoke(String),
    Send {
        request_id: String,
        action: RoomAction,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Response {
    Joined { member_id: String, token: String },
    Snapshot(Box<RoomSnapshot>),
    Invite(String),
    Revoked,
    Event(u64),
}

type Reply = Result<Response, RoomError>;

pub(super) fn new_key() -> Result<Vec<u8>, RoomError> {
    ring::signature::Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new())
        .map(|key| key.as_ref().to_vec())
        .map_err(|_| RoomError::Storage)
}

pub(super) fn configure_host(private_key: &[u8]) -> Result<(Arc<ServerConfig>, String), RoomError> {
    let provider = tls_ring::default_provider();
    let private_key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(private_key.to_vec()));
    let key = provider
        .key_provider
        .load_private_key(private_key)
        .map_err(|_| RoomError::Storage)?;
    let public_key = key.public_key().ok_or(RoomError::Storage)?;
    let pin = digest(public_key.as_ref());
    let cert = CertificateDer::from(public_key.as_ref().to_vec());
    let resolver =
        AlwaysResolvesServerRawPublicKeys::new(Arc::new(CertifiedKey::new(vec![cert], key)));
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&version::TLS13])
        .map_err(|_| RoomError::Storage)?
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(resolver));
    Ok((Arc::new(config), pin))
}

#[derive(Debug)]
struct PinnedHost {
    key_hash: String,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for PinnedHost {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if intermediates.is_empty() && hash_matches(&self.key_hash, &digest(end_entity.as_ref())) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General(
            "Room TLS requires TLS 1.3".to_owned(),
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature_with_raw_key(
            message,
            &SubjectPublicKeyInfoDer::from(cert.as_ref()),
            dss,
            &self.algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

pub(super) fn send(endpoint: SocketAddr, pin: &str, request: &Request) -> Reply {
    if !endpoint.ip().is_loopback() || endpoint.port() == 0 {
        return Err(RoomError::Invalid);
    }
    let provider = tls_ring::default_provider();
    let pin = PinnedHost {
        key_hash: pin.to_owned(),
        algorithms: provider.signature_verification_algorithms,
    };
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&version::TLS13])
        .map_err(|_| RoomError::Unavailable)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(pin))
        .with_no_client_auth();
    let server_name =
        ServerName::try_from("magenta-room.invalid").map_err(|_| RoomError::Invalid)?;
    let connection =
        ClientConnection::new(Arc::new(config), server_name).map_err(|_| RoomError::Unavailable)?;
    let socket = TcpStream::connect_timeout(&endpoint, CONNECT_TIMEOUT)
        .map_err(|error| network_error(error.kind()))?;
    let mut stream = StreamOwned::new(connection, DeadlineSocket::new(socket));
    write_frame(&mut stream, request, MAX_REQUEST_BYTES)?;
    read_frame(&mut stream, MAX_RESPONSE_BYTES)?
}

pub(super) fn serve(
    listener: &TcpListener,
    tls: &Arc<ServerConfig>,
    mut session: Session,
    stop: &AtomicBool,
) {
    while !stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((socket, remote)) if remote.ip().is_loopback() => {
                let Ok(connection) = ServerConnection::new(Arc::clone(tls)) else {
                    continue;
                };
                let mut stream = StreamOwned::new(connection, DeadlineSocket::new(socket));
                let result = read_frame(&mut stream, MAX_REQUEST_BYTES)
                    .and_then(|request| session.handle(request));
                let _ = write_frame(&mut stream, &result, MAX_RESPONSE_BYTES);
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::park_timeout(Duration::from_millis(10));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

fn write_frame<T: Serialize>(
    stream: &mut impl Write,
    data: &T,
    max_bytes: usize,
) -> Result<(), RoomError> {
    let bytes = serde_json::to_vec(data).map_err(|_| RoomError::Invalid)?;
    if bytes.len() > max_bytes {
        return Err(RoomError::Limit);
    }
    let length = u32::try_from(bytes.len()).map_err(|_| RoomError::Limit)?;
    stream
        .write_all(&length.to_be_bytes())
        .and_then(|()| stream.write_all(&bytes))
        .and_then(|()| stream.flush())
        .map_err(|error| network_error(error.kind()))
}

fn read_frame<T: DeserializeOwned>(
    stream: &mut impl Read,
    max_bytes: usize,
) -> Result<T, RoomError> {
    let mut size = [0; 4];
    stream
        .read_exact(&mut size)
        .map_err(|error| network_error(error.kind()))?;
    let length = usize::try_from(u32::from_be_bytes(size)).map_err(|_| RoomError::Limit)?;
    if length > max_bytes {
        return Err(RoomError::Limit);
    }
    let mut bytes = vec![0; length];
    stream
        .read_exact(&mut bytes)
        .map_err(|error| network_error(error.kind()))?;
    serde_json::from_slice(&bytes).map_err(|_| RoomError::Invalid)
}

const fn network_error(kind: io::ErrorKind) -> RoomError {
    match kind {
        io::ErrorKind::InvalidData => RoomError::Authentication,
        _ => RoomError::Unavailable,
    }
}

struct DeadlineSocket {
    socket: TcpStream,
    deadline: Instant,
}

impl DeadlineSocket {
    fn new(socket: TcpStream) -> Self {
        Self {
            socket,
            deadline: Instant::now() + SOCKET_TIMEOUT,
        }
    }

    fn remaining(&self) -> io::Result<Duration> {
        let duration = self.deadline.saturating_duration_since(Instant::now());
        if duration.is_zero() {
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        Ok(duration)
    }
}

impl Read for DeadlineSocket {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        self.socket.set_read_timeout(Some(self.remaining()?))?;
        self.socket.read(data)
    }
}

impl Write for DeadlineSocket {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.socket.set_write_timeout(Some(self.remaining()?))?;
        self.socket.write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}
