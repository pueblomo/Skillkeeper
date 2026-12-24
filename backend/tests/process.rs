use std::{fs, net::TcpListener, process::Command};
use tempfile::TempDir;

fn frontend() -> TempDir {
    let dir = tempfile::tempdir().expect("temporary directory");
    fs::write(dir.path().join("index.html"), "<h1>Skillkeeper</h1>").expect("index");
    dir
}

fn command(dir: &TempDir) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_skillkeeper"));
    command
        .env("SKILLKEEPER_BIND_ADDR", "127.0.0.1:0")
        .env("SKILLKEEPER_STATIC_DIR", dir.path());
    command
}

#[test]
fn invalid_bind_or_missing_frontend_causes_nonzero_exit() {
    let dir = frontend();
    let invalid = command(&dir)
        .env("SKILLKEEPER_BIND_ADDR", "invalid")
        .output()
        .expect("run with invalid bind");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("AddrParseError"));

    let empty = tempfile::tempdir().expect("temporary directory");
    let missing = command(&empty).output().expect("run without frontend");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("No such file"));
}

#[test]
fn occupied_address_fails_instead_of_reporting_healthy() {
    let dir = frontend();
    let listener = TcpListener::bind("127.0.0.1:0").expect("reserve socket");
    let output = command(&dir)
        .env(
            "SKILLKEEPER_BIND_ADDR",
            listener.local_addr().expect("address").to_string(),
        )
        .output()
        .expect("run with occupied address");
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("Skillkeeper listening"));
}

#[cfg(unix)]
#[test]
fn non_unicode_bind_is_rejected() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let dir = frontend();
    let output = command(&dir)
        .env("SKILLKEEPER_BIND_ADDR", OsString::from_vec(vec![0xff]))
        .output()
        .expect("run with non-Unicode bind");
    assert!(!output.status.success());
}

#[cfg(unix)]
#[test]
fn real_process_serves_http_and_shuts_down_cleanly() {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{SocketAddr, TcpStream},
        process::{Child, Stdio},
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    struct Running(Child);
    impl Drop for Running {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }

    let dir = frontend();
    let mut child = Running(
        command(&dir)
            .stderr(Stdio::piped())
            .spawn()
            .expect("server process"),
    );
    let stderr = child.0.stderr.take().expect("stderr pipe");
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let result = BufReader::new(stderr).read_line(&mut line).map(|_| line);
        let _ = send.send(result);
    });
    let line = receive
        .recv_timeout(Duration::from_secs(10))
        .expect("startup deadline")
        .expect("startup output");
    let address: SocketAddr = line
        .trim()
        .strip_prefix("Skillkeeper listening on ")
        .expect("startup address")
        .parse()
        .expect("valid socket address");
    let mut stream =
        TcpStream::connect_timeout(&address, Duration::from_secs(3)).expect("connect to server");
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .expect("read timeout");
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .expect("send request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("HTTP response");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.ends_with("{\"status\":\"ok\"}"));

    // Exercise the same SIGTERM shutdown used by Docker. A normal exit also lets
    // LLVM write real subprocess coverage, rather than excluding the binary.
    let signal = Command::new("kill")
        .arg("-TERM")
        .arg(child.0.id().to_string())
        .status()
        .expect("send SIGTERM");
    assert!(signal.success());
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.0.try_wait().expect("poll process") {
            assert!(status.success(), "graceful exit: {status}");
            break;
        }
        assert!(Instant::now() < deadline, "shutdown timed out");
        thread::sleep(Duration::from_millis(20));
    }
}
