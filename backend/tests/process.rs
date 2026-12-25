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
        .env("SKILLKEEPER_STATIC_DIR", dir.path())
        .env("SKILLKEEPER_DATA_DIR", dir.path().join("data"))
        .env_remove("SKILLKEEPER_SETUP_TOKEN")
        .env_remove("SKILLKEEPER_COOKIE_SECURE");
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
mod running {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{SocketAddr, TcpStream},
        process::{Child, Command, Stdio},
        sync::mpsc,
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };

    pub struct Running {
        child: Child,
        pub address: SocketAddr,
        stderr: Option<JoinHandle<String>>,
    }

    impl Drop for Running {
        fn drop(&mut self) {
            if self.child.try_wait().ok().flatten().is_none() {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
    }

    pub fn start(mut command: Command) -> Running {
        let mut child = command
            .stderr(Stdio::piped())
            .spawn()
            .expect("server process");
        let pipe = child.stderr.take().expect("stderr pipe");
        let (send, receive) = mpsc::channel();
        let stderr = thread::spawn(move || {
            let mut all = String::new();
            let mut reader = BufReader::new(pipe);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    return all;
                }
                if let Some(address) = line.trim().strip_prefix("Skillkeeper listening on ") {
                    let _ = send.send(address.to_owned());
                }
                all.push_str(&line);
            }
        });
        let mut running = Running {
            child,
            address: SocketAddr::from(([127, 0, 0, 1], 0)),
            stderr: Some(stderr),
        };
        running.address = receive
            .recv_timeout(Duration::from_secs(10))
            .expect("startup deadline")
            .parse()
            .expect("valid socket address");
        running
    }

    impl Running {
        pub fn send(&self, request_line: &str, body: &str) -> String {
            let mut stream = TcpStream::connect_timeout(&self.address, Duration::from_secs(3))
                .expect("connect to server");
            stream
                .set_read_timeout(Some(Duration::from_secs(30)))
                .expect("read timeout");
            let request = format!(
                "{request_line} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
                 Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(request.as_bytes()).expect("send request");
            let mut response = String::new();
            stream.read_to_string(&mut response).expect("HTTP response");
            response
        }

        /// SIGTERM, require a clean exit and return everything written to stderr.
        pub fn stop(mut self) -> String {
            let signal = Command::new("kill")
                .arg("-TERM")
                .arg(self.child.id().to_string())
                .status()
                .expect("send SIGTERM");
            assert!(signal.success());
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                if let Some(status) = self.child.try_wait().expect("poll process") {
                    assert!(status.success(), "graceful exit: {status}");
                    break;
                }
                assert!(Instant::now() < deadline, "shutdown timed out");
                thread::sleep(Duration::from_millis(20));
            }
            let stderr = self.stderr.take().expect("stderr reader");
            stderr.join().expect("stderr")
        }
    }
}

#[cfg(unix)]
#[test]
fn real_process_serves_http_and_shuts_down_cleanly() {
    let dir = frontend();
    let server = running::start(command(&dir));
    let response = server.send("GET /health", "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.ends_with("{\"status\":\"ok\"}"));
    // R1: the database is created in the configured data directory.
    assert!(dir.path().join("data/skillkeeper.db").is_file());

    // Exercise the same SIGTERM shutdown used by Docker. A normal exit also lets
    // LLVM write real subprocess coverage, rather than excluding the binary.
    server.stop();
}

// R2
#[cfg(unix)]
#[test]
fn unset_or_empty_setup_token_starts_with_setup_refused() {
    for token in [None, Some("")] {
        let dir = frontend();
        let mut command = command(&dir);
        if let Some(token) = token {
            command.env("SKILLKEEPER_SETUP_TOKEN", token);
        }
        let server = running::start(command);
        let response = server.send(
            "POST /api/v1/auth/setup",
            r#"{"setupToken":"","username":"alice","password":"correct horse battery"}"#,
        );
        assert!(response.starts_with("HTTP/1.1 403"), "{response}");
        server.stop();
    }
}

// R5, R6
#[cfg(unix)]
#[test]
fn environment_configures_setup_and_secrets_are_never_logged() {
    let token = "exactly-16-chars";
    let password = "process password secret";
    for (secure, expected) in [(None, true), (Some("true"), true), (Some("false"), false)] {
        let dir = frontend();
        let mut command = command(&dir);
        command.env("SKILLKEEPER_SETUP_TOKEN", token);
        if let Some(value) = secure {
            command.env("SKILLKEEPER_COOKIE_SECURE", value);
        }
        let server = running::start(command);
        let body =
            format!(r#"{{"setupToken":"{token}","username":"alice","password":"{password}"}}"#);
        let created = server.send("POST /api/v1/auth/setup", &body);
        assert!(created.starts_with("HTTP/1.1 201"), "{created}");
        let cookie = created
            .lines()
            .find(|line| line.to_ascii_lowercase().starts_with("set-cookie:"))
            .expect("session cookie");
        assert_eq!(cookie.contains("; Secure"), expected, "{cookie}");
        let session = cookie
            .split("skillkeeper_session=")
            .nth(1)
            .and_then(|rest| rest.split(';').next())
            .expect("session token");
        let bad = server.send(
            "POST /api/v1/auth/login",
            r#"{"username":"alice","password":"wrong password secret"}"#,
        );
        assert!(bad.starts_with("HTTP/1.1 401"), "{bad}");
        let log = server.stop();
        for secret in [token, password, "wrong password secret", session, "$argon2"] {
            assert!(!log.contains(secret), "secret in log: {log}");
        }
    }
}

// R2 and configuration: a weak token or an unknown cookie setting stops startup.
#[test]
fn short_setup_token_or_bad_cookie_setting_fails_startup() {
    for (name, value) in [
        ("SKILLKEEPER_SETUP_TOKEN", "fifteen-chars!!"),
        ("SKILLKEEPER_COOKIE_SECURE", "yes"),
        ("SKILLKEEPER_COOKIE_SECURE", ""),
    ] {
        let dir = frontend();
        // An occupied address keeps a wrongly accepted setting from serving forever.
        let listener = TcpListener::bind("127.0.0.1:0").expect("reserve socket");
        let output = command(&dir)
            .env(
                "SKILLKEEPER_BIND_ADDR",
                listener.local_addr().expect("address").to_string(),
            )
            .env(name, value)
            .output()
            .expect("run with bad setting");
        assert!(!output.status.success(), "{name}={value}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(name), "{name}={value}: {stderr}");
        assert!(!stderr.contains("fifteen-chars!!"), "{stderr}");
    }
}
