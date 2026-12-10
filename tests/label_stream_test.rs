use std::io::{self, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use balikobot::{Client, Config, Error};

const LABEL_LIMIT: usize = 4 << 20;

struct Scripted {
    port: u16,
    requests: Receiver<String>,
}

struct Response {
    status_line: &'static str,
    content_type: &'static str,
    content_disposition: Option<String>,
    payload: Vec<u8>,
}

impl Response {
    fn label(content_type: &'static str, payload: &[u8]) -> Self {
        Self {
            status_line: "200 OK",
            content_type,
            content_disposition: None,
            payload: payload.to_vec(),
        }
    }

    fn with_disposition(mut self, value: &str) -> Self {
        self.content_disposition = Some(value.to_owned());
        self
    }
}

fn script<F>(build: F) -> Scripted
where
    F: FnOnce(u16) -> Vec<Response>,
{
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("local address").port();
    let responses = build(port);
    let (sender, requests) = mpsc::channel();
    thread::spawn(move || {
        for entry in responses {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut raw = Vec::new();
            let mut buffer = [0u8; 1024];
            while !raw.windows(4).any(|window| window == b"\r\n\r\n") {
                let count = stream.read(&mut buffer).expect("read");
                if count == 0 {
                    break;
                }
                raw.extend_from_slice(&buffer[..count]);
            }
            sender.send(String::from_utf8_lossy(&raw).into_owned()).ok();
            let mut headers = format!("content-type: {}\r\n", entry.content_type);
            if let Some(disposition) = &entry.content_disposition {
                headers.push_str(&format!("content-disposition: {disposition}\r\n"));
            }
            let mut response = format!(
                "HTTP/1.1 {}\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n",
                entry.status_line,
                entry.payload.len()
            )
            .into_bytes();
            response.extend_from_slice(&entry.payload);
            stream.write_all(&response).expect("write");
            stream.flush().expect("flush");
        }
    });
    Scripted { port, requests }
}

fn loopback_client(port: u16) -> Client {
    Client::new(Config::new("user", "key").with_base_url(format!("http://127.0.0.1:{port}")))
        .expect("client")
}

fn assert_no_request(server: &Scripted) {
    let outcome = server.requests.recv_timeout(Duration::from_millis(250));
    assert!(
        matches!(outcome, Err(RecvTimeoutError::Timeout)),
        "a rejected call reached the network: {outcome:?}"
    );
}

#[derive(Default)]
struct CountingWriter {
    bytes: Vec<u8>,
}

impl Write for CountingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.bytes.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct FailingWriter {
    kind: io::ErrorKind,
    message: &'static str,
}

impl Write for FailingWriter {
    fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(self.kind, self.message))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct FailingAfterPrefix {
    allowed: usize,
}

impl Write for FailingAfterPrefix {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if buffer.len() > self.allowed {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "target full"));
        }
        self.allowed -= buffer.len();
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn stream_label_writes_the_body_and_returns_the_metadata() {
    let pdf = b"%PDF-1.4 streamed label";
    let server = script(|_| {
        vec![
            Response::label("application/pdf", pdf)
                .with_disposition(r#"attachment; filename="label-42.pdf""#),
        ]
    });
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/2026/label.pdf", server.port);

    let mut writer = CountingWriter::default();
    let download = client
        .download_label_to_writer(&url, &mut writer)
        .expect("streamed label");

    assert_eq!(writer.bytes, pdf);
    assert_eq!(download.filename, "label-42.pdf");
    assert_eq!(download.content_type, "application/pdf");
    let request = server.requests.recv().expect("label request");
    assert!(request.starts_with("GET /labels/2026/label.pdf "));
    assert!(!request.to_ascii_lowercase().contains("\r\nauthorization:"));
}

#[test]
fn stream_label_names_the_file_from_the_url_without_a_disposition() {
    let zpl = b"^XA^FO50,50^FDLABEL^FS^XZ";
    let server = script(|_| vec![Response::label("application/zpl", zpl)]);
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/label.zpl", server.port);

    let mut writer = CountingWriter::default();
    let download = client
        .download_label_to_writer(&url, &mut writer)
        .expect("streamed label");

    assert_eq!(writer.bytes, zpl);
    assert_eq!(download.filename, "label.zpl");
    assert_eq!(download.content_type, "application/zpl");
}

#[test]
fn stream_label_falls_back_to_the_media_type_for_a_directory_url() {
    let pdf = b"%PDF-1.4 label";
    let server = script(|_| vec![Response::label("application/pdf", pdf)]);
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/", server.port);

    let mut writer = CountingWriter::default();
    let download = client
        .download_label_to_writer(&url, &mut writer)
        .expect("streamed label");

    assert_eq!(download.filename, "label.pdf");
}

#[test]
fn stream_label_never_returns_a_path_in_the_filename() {
    let pdf = b"%PDF-1.4 label";
    let server = script(|_| {
        vec![
            Response::label("application/pdf", pdf)
                .with_disposition(r#"attachment; filename="../../etc/passwd""#),
        ]
    });
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels.bin", server.port);

    let mut writer = CountingWriter::default();
    let download = client
        .download_label_to_writer(&url, &mut writer)
        .expect("streamed label");

    assert_eq!(download.filename, "passwd");
}

#[test]
fn stream_label_rejects_a_foreign_host_before_any_request() {
    let server = script(|_| vec![Response::label("application/pdf", b"%PDF-1.4 label")]);
    let client = loopback_client(server.port);

    let mut writer = CountingWriter::default();
    let error = client
        .download_label_to_writer("https://hostile.example.test/label.pdf", &mut writer)
        .unwrap_err();

    assert_eq!(error, Error::InvalidRequest);
    assert!(writer.bytes.is_empty());
    assert_no_request(&server);
}

#[test]
fn stream_label_validates_the_prefix_before_writing() {
    let cases: [(&str, &str, &[u8]); 4] = [
        ("wrong magic", "application/pdf", b"not a pdf"),
        ("short prefix", "application/pdf", b"%PD"),
        ("empty body", "application/pdf", b""),
        ("zip for one label", "application/zip", b"PK\x03\x04archive"),
    ];
    for (name, content_type, body) in cases {
        let server = script(|_| vec![Response::label(content_type, body)]);
        let client = loopback_client(server.port);
        let url = format!("http://127.0.0.1:{}/labels/label.pdf", server.port);

        let mut writer = CountingWriter::default();
        let error = client
            .download_label_to_writer(&url, &mut writer)
            .unwrap_err();

        assert_eq!(error, Error::InvalidResponse, "{name}");
        assert!(writer.bytes.is_empty(), "{name}");
    }
}

#[test]
fn stream_label_rejects_an_unexpected_content_type() {
    let server = script(|_| vec![Response::label("text/html", b"<html></html>")]);
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/label.pdf", server.port);

    let mut writer = CountingWriter::default();
    let error = client
        .download_label_to_writer(&url, &mut writer)
        .unwrap_err();

    assert_eq!(error, Error::InvalidResponse);
    assert!(writer.bytes.is_empty());
}

#[test]
fn stream_label_stops_at_the_label_limit() {
    let mut oversized = b"%PDF-".to_vec();
    oversized.resize(LABEL_LIMIT + 1, b'a');
    let server = script(|_| vec![Response::label("application/pdf", &oversized)]);
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/label.pdf", server.port);

    let mut writer = CountingWriter::default();
    let error = client
        .download_label_to_writer(&url, &mut writer)
        .unwrap_err();

    assert_eq!(error, Error::InvalidResponse);
    assert!(!writer.bytes.is_empty());
    assert!(writer.bytes.len() <= LABEL_LIMIT);
}

#[test]
fn stream_label_accepts_a_body_at_the_label_limit() {
    let mut exact = b"%PDF-".to_vec();
    exact.resize(LABEL_LIMIT, b'a');
    let server = script(|_| vec![Response::label("application/pdf", &exact)]);
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/label.pdf", server.port);

    let mut writer = CountingWriter::default();
    let download = client
        .download_label_to_writer(&url, &mut writer)
        .expect("streamed label");

    assert_eq!(writer.bytes.len(), LABEL_LIMIT);
    assert_eq!(download.content_type, "application/pdf");
}

#[test]
fn stream_label_propagates_a_writer_failure() {
    let server = script(|_| vec![Response::label("application/pdf", b"%PDF-1.4 label")]);
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/label.pdf", server.port);

    let mut writer = FailingWriter {
        kind: io::ErrorKind::BrokenPipe,
        message: "target writer closed",
    };
    let error = client
        .download_label_to_writer(&url, &mut writer)
        .unwrap_err();

    match error {
        Error::Write { kind, message } => {
            assert_eq!(kind, io::ErrorKind::BrokenPipe);
            assert_eq!(message, "target writer closed");
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn stream_label_surfaces_a_writer_failure_after_the_prefix() {
    let mut pdf = b"%PDF-1.4 ".to_vec();
    pdf.resize(4 << 10, b'a');
    let server = script(|_| vec![Response::label("application/pdf", &pdf)]);
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/label.pdf", server.port);

    let mut writer = FailingAfterPrefix {
        allowed: b"%PDF-".len(),
    };
    let error = client
        .download_label_to_writer(&url, &mut writer)
        .unwrap_err();

    match error {
        Error::Write { kind, message } => {
            assert_eq!(kind, io::ErrorKind::WriteZero);
            assert_eq!(message, "target full");
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(writer.allowed, 0);
}

#[test]
fn stream_batch_labels_append_every_body() {
    let pdf = b"%PDF-1.4 first label";
    let zpl = b"^XA^XZ second label";
    let server = script(|_| {
        vec![
            Response::label("application/pdf", pdf)
                .with_disposition("attachment; filename=one.pdf"),
            Response::label("application/zpl", zpl),
        ]
    });
    let client = loopback_client(server.port);
    let urls = vec![
        format!("http://127.0.0.1:{}/labels/one.pdf", server.port),
        format!("http://127.0.0.1:{}/labels/two.zpl", server.port),
    ];

    let mut writer = CountingWriter::default();
    let downloads = client
        .download_batch_labels_to_writer(&urls, &mut writer)
        .expect("streamed labels");

    let mut expected = pdf.to_vec();
    expected.extend_from_slice(zpl);
    assert_eq!(writer.bytes, expected);
    assert_eq!(downloads.len(), 2);
    assert_eq!(downloads[0].filename, "one.pdf");
    assert_eq!(downloads[0].content_type, "application/pdf");
    assert_eq!(downloads[1].filename, "two.zpl");
    assert_eq!(downloads[1].content_type, "application/zpl");
}

#[test]
fn stream_batch_labels_accept_a_zip_archive() {
    let archive = b"PK\x03\x04zip archive bytes";
    let server = script(|_| vec![Response::label("application/zip", archive)]);
    let client = loopback_client(server.port);
    let urls = vec![format!(
        "http://127.0.0.1:{}/labels/archive.zip",
        server.port
    )];

    let mut writer = CountingWriter::default();
    let downloads = client
        .download_batch_labels_to_writer(&urls, &mut writer)
        .expect("streamed archive");

    assert_eq!(writer.bytes, archive);
    assert_eq!(downloads.len(), 1);
    assert_eq!(downloads[0].filename, "archive.zip");
    assert_eq!(downloads[0].content_type, "application/zip");
}

#[test]
fn stream_batch_labels_validate_every_host_before_writing() {
    let server = script(|_| vec![Response::label("application/pdf", b"%PDF-1.4 label")]);
    let client = loopback_client(server.port);
    let urls = vec![
        format!("http://127.0.0.1:{}/labels/one.pdf", server.port),
        "https://hostile.example.test/label.pdf".to_owned(),
    ];

    let mut writer = CountingWriter::default();
    let error = client
        .download_batch_labels_to_writer(&urls, &mut writer)
        .unwrap_err();

    assert_eq!(error, Error::InvalidRequest);
    assert!(writer.bytes.is_empty());
    assert_no_request(&server);
}

#[test]
fn stream_batch_labels_validate_the_url_list_before_any_request() {
    let server = script(|_| vec![Response::label("application/pdf", b"%PDF-1.4 label")]);
    let client = loopback_client(server.port);
    let too_many: Vec<String> = (0..=1_000)
        .map(|index| format!("http://127.0.0.1:{}/labels/{index}.pdf", server.port))
        .collect();
    let cases = [("missing urls", Vec::new()), ("too many urls", too_many)];

    for (name, urls) in cases {
        let mut writer = CountingWriter::default();
        let error = client
            .download_batch_labels_to_writer(&urls, &mut writer)
            .unwrap_err();

        assert_eq!(error, Error::InvalidRequest, "{name}");
        assert!(writer.bytes.is_empty(), "{name}");
    }
    assert_no_request(&server);
}

#[test]
fn buffered_downloads_stay_available() {
    let pdf = b"%PDF-1.4 buffered label";
    let server = script(|_| vec![Response::label("application/pdf", pdf)]);
    let client = loopback_client(server.port);
    let url = format!("http://127.0.0.1:{}/labels/label.pdf", server.port);

    let (body, media_type) = client.download_label(&url).expect("buffered label");

    assert_eq!(body, pdf);
    assert_eq!(media_type, "application/pdf");
}
