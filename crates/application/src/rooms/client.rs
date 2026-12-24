use std::fmt;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use serde::{Deserialize, Serialize};

use super::state::{DiskRoom, RoomFile, Session};
use super::transport::{self, Operation, Request, Response};
use super::{
    MemberId, RoomAction, RoomError, RoomId, RoomRole, RoomSnapshot, hash_matches, is_hex,
    random_hex,
};

/// Persist in the application's private credential store.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomCredentials {
    pub endpoint: SocketAddr,
    pub room_id: RoomId,
    pub member_id: MemberId,
    server_pin: String,
    token: String,
}

impl fmt::Debug for RoomCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RoomCredentials")
            .field("endpoint", &self.endpoint)
            .field("room_id", &self.room_id)
            .field("member_id", &self.member_id)
            .finish_non_exhaustive()
    }
}

impl RoomCredentials {
    pub(super) fn validate(&self) -> Result<(), RoomError> {
        validate_endpoint(self.endpoint)?;
        if !is_hex(&self.room_id, 32)
            || !is_hex(&self.member_id, 32)
            || !is_hex(&self.server_pin, 64)
            || !is_hex(&self.token, 64)
        {
            return Err(RoomError::Authentication);
        }
        Ok(())
    }

    pub(super) fn same_member(&self, other: &Self) -> bool {
        self.room_id == other.room_id
            && self.member_id == other.member_id
            && hash_matches(&self.server_pin, &other.server_pin)
            && hash_matches(&self.token, &other.token)
    }

    /// Use a local port forwarded by an existing private tunnel.
    ///
    /// # Errors
    /// Returns an error for non-loopback addresses or port zero.
    pub fn with_endpoint(mut self, endpoint: SocketAddr) -> Result<Self, RoomError> {
        validate_endpoint(endpoint)?;
        self.endpoint = endpoint;
        Ok(self)
    }
}

/// An authenticated participant. Clones retain the same identity.
#[derive(Clone, Debug)]
pub struct RoomClient {
    credentials: RoomCredentials,
}

impl RoomClient {
    /// Redeem an invitation and create a new participant.
    ///
    /// # Errors
    /// Returns a connection, invitation, validation or host-side storage error.
    pub fn join(endpoint: SocketAddr, invite: &str, name: &str) -> Result<Self, RoomError> {
        validate_endpoint(endpoint)?;
        let mut parts = invite.trim().split('.');
        let room_id = parts.next().ok_or(RoomError::Authentication)?;
        let pin = parts.next().ok_or(RoomError::Authentication)?;
        let invite = parts.next().ok_or(RoomError::Authentication)?;
        if parts.next().is_some() || !is_hex(room_id, 32) || !is_hex(pin, 64) || !is_hex(invite, 64)
        {
            return Err(RoomError::Authentication);
        }
        let request = Request::Join {
            room_id: room_id.to_owned(),
            invite: invite.to_owned(),
            name: name.to_owned(),
        };
        let Response::Joined { member_id, token } = transport::send(endpoint, pin, &request)?
        else {
            return Err(RoomError::Invalid);
        };
        Ok(Self::from_credentials(RoomCredentials {
            endpoint,
            room_id: room_id.to_owned(),
            member_id,
            server_pin: pin.to_owned(),
            token,
        }))
    }

    #[must_use]
    pub const fn from_credentials(credentials: RoomCredentials) -> Self {
        Self { credentials }
    }

    #[must_use]
    pub const fn credentials(&self) -> &RoomCredentials {
        &self.credentials
    }

    /// Create a single-use, 24-hour invitation for this room.
    ///
    /// # Errors
    /// Returns an error when the host is unavailable, permissions are missing,
    /// or the invitation cannot be saved.
    pub fn invite(&self, role: RoomRole) -> Result<String, RoomError> {
        match self.request(Operation::Invite(role))? {
            Response::Invite(invite) => Ok(format!(
                "{}.{}.{invite}",
                self.credentials.room_id, self.credentials.server_pin
            )),
            _ => Err(RoomError::Invalid),
        }
    }

    /// Revoke a teammate's access.
    ///
    /// # Errors
    /// Returns an error on connection failure, missing permissions or an
    /// unknown member.
    pub fn revoke(&self, member_id: &str) -> Result<(), RoomError> {
        match self.request(Operation::Revoke(member_id.to_owned()))? {
            Response::Revoked => Ok(()),
            _ => Err(RoomError::Invalid),
        }
    }

    /// Read the current room state scoped to this participant.
    ///
    /// # Errors
    /// Returns an error on connection failure or loss of access.
    pub fn poll(&self) -> Result<RoomSnapshot, RoomError> {
        match self.request(Operation::Poll)? {
            Response::Snapshot(snapshot) => Ok(*snapshot),
            _ => Err(RoomError::Invalid),
        }
    }

    /// Generate an identifier to retain while retrying a submission.
    ///
    /// # Errors
    /// Returns an error if the system random source is unavailable.
    pub fn new_request_id() -> Result<String, RoomError> {
        random_hex::<16>()
    }

    /// Submit a new action. An ephemeral presence update returns zero.
    ///
    /// # Errors
    /// Returns an error on connection failure, missing permissions, a capacity
    /// limit or an invalid action.
    pub fn send(&self, action: RoomAction) -> Result<u64, RoomError> {
        self.submit(&Self::new_request_id()?, action)
    }

    /// Retry a durable action with its original request ID and payload.
    ///
    /// # Errors
    /// Reusing a request ID with a different payload returns a conflict.
    /// Connection, permission, validation and storage errors may also occur.
    pub fn submit(&self, request_id: &str, action: RoomAction) -> Result<u64, RoomError> {
        match self.request(Operation::Send {
            request_id: request_id.to_owned(),
            action,
        })? {
            Response::Event(event) => Ok(event),
            _ => Err(RoomError::Invalid),
        }
    }

    fn request(&self, operation: Operation) -> Result<Response, RoomError> {
        let credential = &self.credentials;
        credential.validate()?;
        let request = Request::Member {
            room_id: credential.room_id.clone(),
            member_id: credential.member_id.clone(),
            token: credential.token.clone(),
            operation,
        };
        transport::send(credential.endpoint, &credential.server_pin, &request)
    }
}

/// A running project room tied to an application profile. Dropping it stops
/// its listener. The same owner can resume it using saved credentials.
pub struct RoomHost {
    endpoint: SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RoomHost {
    /// Create a room and its initial owner. Pass an application profile outside
    /// the project checkout.
    ///
    /// # Errors
    /// Returns an error if the name is invalid or the local room cannot be
    /// saved or started.
    pub fn create(
        profile: &Path,
        project: &str,
        owner: &str,
    ) -> Result<(Self, RoomClient), RoomError> {
        let listener = bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)))?;
        let endpoint = listener.local_addr().map_err(|_| RoomError::Unavailable)?;
        let room_id = random_hex::<16>()?;
        let member_id = random_hex::<16>()?;
        let token = random_hex::<32>()?;
        let disk = DiskRoom::new(
            room_id.clone(),
            endpoint,
            transport::new_key()?,
            project,
            owner,
            member_id.clone(),
            &token,
        )?;
        let file = RoomFile::open(profile, &room_id)?;
        let (tls, server_pin) = transport::configure_host(&disk.private_key)?;
        file.save(&disk)?;
        let host = Self::start(listener, endpoint, tls, Session::new(disk, file))?;
        let owner = RoomClient::from_credentials(RoomCredentials {
            endpoint,
            room_id,
            member_id,
            server_pin,
            token,
        });
        Ok((host, owner))
    }

    /// Open an existing room at its original loopback endpoint.
    ///
    /// # Errors
    /// Returns an error if the owner credentials cannot be validated, the room
    /// is already open, or its state or endpoint is unavailable.
    pub fn resume(profile: &Path, credentials: &RoomCredentials) -> Result<Self, RoomError> {
        credentials.validate()?;
        let file = RoomFile::open(profile, &credentials.room_id)?;
        let disk = file.load(&credentials.room_id)?;
        let member = disk.authenticate(&credentials.member_id, &credentials.token)?;
        if member.role != RoomRole::Owner {
            return Err(RoomError::Forbidden);
        }
        let endpoint = disk.endpoint;
        let (tls, pin) = transport::configure_host(&disk.private_key)?;
        if !hash_matches(&credentials.server_pin, &pin) {
            return Err(RoomError::Authentication);
        }
        let listener = bind(endpoint)?;
        Self::start(listener, endpoint, tls, Session::new(disk, file))
    }

    #[must_use]
    pub const fn endpoint(&self) -> SocketAddr {
        self.endpoint
    }

    fn start(
        listener: TcpListener,
        endpoint: SocketAddr,
        tls: Arc<rustls::ServerConfig>,
        session: Session,
    ) -> Result<Self, RoomError> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("magenta-room".into())
            .spawn(move || transport::serve(&listener, &tls, session, &worker_stop))
            .map_err(|_| RoomError::Unavailable)?;
        Ok(Self {
            endpoint,
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for RoomHost {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

pub(super) fn bind(endpoint: SocketAddr) -> Result<TcpListener, RoomError> {
    // An immediately restarted room can still have a closing listener, for
    // example while a concurrent Git process is between fork and exec. Keep
    // the saved endpoint and retry only that transient failure. The caller
    // already holds the room lock and has verified the owner and host pin.
    let mut result = TcpListener::bind(endpoint);
    if endpoint.port() != 0 {
        for delay in [10, 20, 40, 80, 160, 320] {
            if !matches!(&result, Err(error) if error.kind() == std::io::ErrorKind::AddrInUse) {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(delay));
            result = TcpListener::bind(endpoint);
        }
    }
    let listener = result.map_err(|_| RoomError::Unavailable)?;
    listener
        .set_nonblocking(true)
        .map_err(|_| RoomError::Unavailable)?;
    Ok(listener)
}

const fn validate_endpoint(endpoint: SocketAddr) -> Result<(), RoomError> {
    if !endpoint.ip().is_loopback() || endpoint.port() == 0 {
        return Err(RoomError::Invalid);
    }
    Ok(())
}
