use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{TcpListener, TcpStream},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use futures_util::io::AsyncReadExt as _;
use http_client::{AsyncBody, FakeHttpClient, Response};
use magenta_core::{Attachment, EffortLevel, FinishReason, GenerationEvent};

use super::*;
use crate::contract::{assert_failure_contract, request};

const MODEL: &str = "fixture:latest";
const TIMEOUT: Duration = Duration::from_secs(5);
const STATUS: &str = r#"{"cloud":{"disabled":true}}"#;
const TAGS: &str = r#"{"models":[{"name":"fixture:latest","model":"fixture:latest","size":2}]}"#;
const SHOW: &str = r#"{"capabilities":["completion"],"model_info":{"general.architecture":"llama","llama.context_length":16384}}"#;

#[test]
fn ollama_delivers_ndjson_incrementally_through_a_loopback_socket() {
    let (received, first_event) = mpsc::channel();
    let (provider, server) = loopback(move |connection| {
        let mut socket = serve_discovery(&connection);
        start_chunks(&mut socket);
        write_chunk(
            &mut socket,
            b"{\"model\":\"fixture:latest\",\"message\":{\"content\":\"first",
        )
        .unwrap();
        write_chunk(&mut socket, b"\"},\"done\":false}\n").unwrap();
        first_event.recv_timeout(TIMEOUT).unwrap();
        write_chunk(&mut socket, b"{\"model\":\"fixture:latest\",\"message\":{\"content\":\" second\"},\"done\":true,\"done_reason\":\"length\",\"eval_count\":1024,\"prompt_eval_count\":24}\n").unwrap();
        _ = socket.write_all(b"0\r\n\r\n");
    });
    smol::block_on(async {
        let mut stream = provider.stream(request(ID, MODEL, "fixture prompt"));
        assert!(matches!(
            stream.next().await,
            Some(Ok(GenerationEvent::Started))
        ));
        assert_eq!(
            stream.next().await.unwrap().unwrap(),
            GenerationEvent::TextDelta("first".to_owned())
        );
        received.send(()).unwrap();
        assert_eq!(
            stream.next().await.unwrap().unwrap(),
            GenerationEvent::TextDelta(" second".to_owned())
        );
        let GenerationEvent::Completed(outcome) = stream.next().await.unwrap().unwrap() else {
            panic!("expected a terminal Ollama event");
        };
        assert_eq!(outcome.finish_reason, FinishReason::Length);
        assert_eq!(outcome.usage.unwrap().input_tokens, 24);
        assert!(stream.next().await.is_none());
    });
    server.join().unwrap();
}

#[test]
fn dropping_the_ollama_stream_closes_an_in_progress_loopback_request() {
    let (provider, server) = loopback(|connection| {
        let mut socket = serve_discovery(&connection);
        start_chunks(&mut socket);
        write_chunk(
            &mut socket,
            b"{\"model\":\"fixture:latest\",\"message\":{\"content\":\"first\"},\"done\":false}\n",
        )
        .unwrap();
        let result = socket.read(&mut [0; 1]);
        assert!(
            matches!(result, Ok(0))
                || result.is_err_and(|error| error.kind() == std::io::ErrorKind::ConnectionReset)
        );
    });
    smol::block_on(async {
        let mut stream = provider.stream(request(ID, MODEL, "fixture prompt"));
        assert!(matches!(
            stream.next().await,
            Some(Ok(GenerationEvent::Started))
        ));
        assert_eq!(
            stream.next().await.unwrap().unwrap(),
            GenerationEvent::TextDelta("first".to_owned())
        );
        drop(stream);
    });
    server.join().unwrap();
}

#[test]
fn ollama_rejects_redirects_before_disclosing_a_prompt() {
    let (provider, server) = loopback(|listener| {
        let (method, mut socket, _) = accept_request(&listener);
        assert_eq!(method, "GET /api/status HTTP/1.1");
        socket.write_all(b"HTTP/1.1 302 Found\r\nLocation: /never-follow-this\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    let error = assert_failure_contract(&provider, request(ID, MODEL, "fixture prompt"));
    assert_eq!(
        error.diagnostic,
        Some(ProviderErrorDiagnostic::HttpStatus(302))
    );
    server.join().unwrap();
}

#[test]
fn ollama_catalog_uses_only_installed_local_completion_models() {
    let client = FakeHttpClient::create(|incoming| async move {
        let body = match incoming.uri().path() {
            "/api/status" => STATUS,
            "/api/tags" => {
                r#"{"models":[
                {"name":"fixture:latest","size":1},
                {"name":"alternate:latest","size":1},
                {"name":"tag:cloud","size":1},
                {"name":"tag:22b-cloud","size":1},
                {"name":"tag-cloud:latest","size":1},
                {"name":"registry.example/team/model:latest","size":1},
                {"name":"alias-reported-remote:latest","size":1,"remote_model":"remote-model"},
                {"name":"missing-size:latest","size":0},
                {"name":"embed:latest","size":1}
            ]}"#
            }
            "/api/show" => {
                let mut bytes = Vec::new();
                incoming.into_body().read_to_end(&mut bytes).await.unwrap();
                let body: Value = serde_json::from_slice(&bytes).unwrap();
                match body["model"].as_str().unwrap() {
                    MODEL => SHOW,
                    "alternate:latest" => {
                        r#"{"remote_host":"https://remote.invalid","capabilities":["completion"]}"#
                    }
                    "embed:latest" => r#"{"capabilities":["embedding"]}"#,
                    model => panic!("unsupported model reached metadata lookup: {model}"),
                }
            }
            path => panic!("unexpected endpoint {path}"),
        };
        Ok(Response::new(AsyncBody::from(body.to_owned())))
    });
    let provider = OllamaProvider {
        http: PreviewHttp {
            provider: ID,
            client,
        },
        base: BASE.to_owned(),
    };
    let models = smol::block_on(provider.models()).unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id.0, MODEL);
    assert_eq!(models[0].supported_efforts, [EffortLevel::None]);
    assert_eq!(models[0].limits.context_window_tokens, MAX_CONTEXT_TOKENS);
    let commands = provider.commands(&ProviderId::new(ID));
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].id.0, "explain");
}

#[test]
fn ollama_rejects_cloud_mode_unavailable_models_and_images_before_chat() {
    let client = FakeHttpClient::create(|incoming| async move {
        assert_eq!(incoming.uri().path(), "/api/status");
        Ok(Response::new(AsyncBody::from(
            r#"{"cloud":{"disabled":false}}"#.to_owned(),
        )))
    });
    let provider = OllamaProvider {
        http: PreviewHttp {
            provider: ID,
            client,
        },
        base: BASE.to_owned(),
    };
    let error = assert_failure_contract(&provider, request(ID, MODEL, "private prompt"));
    assert_eq!(error.kind, ProviderErrorKind::PermissionDenied);
    assert!(smol::block_on(provider.models()).is_err());

    let client = FakeHttpClient::create(|incoming| async move {
        let response = match incoming.uri().path() {
            "/api/status" => STATUS,
            "/api/tags" => TAGS,
            path => panic!("unavailable input reached {path}"),
        };
        Ok(Response::new(AsyncBody::from(response.to_owned())))
    });
    let provider = OllamaProvider {
        http: PreviewHttp {
            provider: ID,
            client,
        },
        base: BASE.to_owned(),
    };
    for model in ["missing:latest", "fixture:cloud"] {
        assert_eq!(
            assert_failure_contract(&provider, request(ID, model, "private prompt")).kind,
            ProviderErrorKind::InvalidRequest
        );
    }
    let mut image = request(ID, MODEL, "Private prompt with image");
    image.messages[0].attachments.push(Attachment {
        name: "do-not-open.png".to_owned(),
        path: "do-not-open.png".into(),
        mime_type: "image/png".to_owned(),
        byte_size: 10,
        managed: true,
    });
    assert_eq!(
        assert_failure_contract(&provider, image).kind,
        ProviderErrorKind::InvalidRequest
    );
}

fn loopback(
    serve: impl FnOnce(TcpListener) + Send + 'static,
) -> (OllamaProvider, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let provider = OllamaProvider {
        base: format!("http://{}", listener.local_addr().unwrap()),
        ..OllamaProvider::new()
    };
    (provider, thread::spawn(move || serve(listener)))
}

fn serve_discovery(listener: &TcpListener) -> TcpStream {
    for (expected, body) in [
        ("GET /api/status HTTP/1.1", STATUS),
        ("GET /api/tags HTTP/1.1", TAGS),
        ("POST /api/show HTTP/1.1", SHOW),
    ] {
        let (method, mut socket, _) = accept_request(listener);
        assert_eq!(method, expected);
        write!(&mut socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    }
    let (method, socket, body) = accept_request(listener);
    assert_eq!(method, "POST /api/chat HTTP/1.1");
    let payload: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload["model"], MODEL);
    assert_eq!(payload["messages"][0]["content"], "fixture prompt");
    assert_eq!(payload["options"]["num_ctx"], 8_192);
    assert_eq!(payload["options"]["num_predict"], 2_048);
    assert_eq!(payload["truncate"], false);
    assert_eq!(payload["shift"], false);
    socket
}

fn accept_request(listener: &TcpListener) -> (String, TcpStream, Vec<u8>) {
    let start = Instant::now();
    let socket = loop {
        match listener.accept() {
            Ok((socket, _)) => break socket,
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock && start.elapsed() < TIMEOUT =>
            {
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("loopback request was not accepted: {error}"),
        }
    };
    socket.set_read_timeout(Some(TIMEOUT)).unwrap();
    socket.set_write_timeout(Some(TIMEOUT)).unwrap();
    let mut reader = BufReader::new(socket);
    let mut method = String::new();
    reader.read_line(&mut method).unwrap();
    let mut content_length = 0;
    loop {
        let mut header = String::new();
        assert!(reader.read_line(&mut header).unwrap() > 0);
        if header == "\r\n" {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            content_length = value.trim().parse::<usize>().unwrap();
        }
    }
    let mut body = vec![0; content_length];
    reader.read_exact(&mut body).unwrap();
    (method.trim_end().to_owned(), reader.into_inner(), body)
}

fn start_chunks(socket: &mut TcpStream) {
    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n").unwrap();
}

fn write_chunk(socket: &mut TcpStream, data: &[u8]) -> std::io::Result<()> {
    write!(socket, "{:x}\r\n", data.len())?;
    socket.write_all(data)?;
    socket.write_all(b"\r\n")?;
    socket.flush()
}
