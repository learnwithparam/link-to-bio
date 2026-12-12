//! The real binary: what it logs, how it starts, and what survives a restart.
#![allow(clippy::unwrap_used)]

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Command, Stdio},
};

const PASSWORD: &str = "a-long-password-that-is-never-logged";

/// Starts the API, sends each raw request, stops it, and returns the replies and all its output.
fn run(database: &Path, password: &str, requests: &[String]) -> (Vec<String>, String) {
    let mut server = Command::new(env!("CARGO_BIN_EXE_api"))
        .envs([
            ("API_ADDR", "127.0.0.1:0"),
            ("DATABASE_PATH", database.to_str().unwrap()),
            ("STATS_PASSWORD", password),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());
    let mut log = String::new();
    stdout.read_line(&mut log).unwrap();
    let address = log.trim().rsplit('/').next().unwrap().to_owned();

    let replies = requests
        .iter()
        .map(|request| {
            let mut stream = TcpStream::connect(&address).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut reply = String::new();
            stream.read_to_string(&mut reply).unwrap();
            reply
        })
        .collect();

    server.kill().unwrap();
    server.wait().unwrap();
    stdout.read_to_string(&mut log).unwrap();
    let mut stderr = server.stderr.take().unwrap();
    stderr.read_to_string(&mut log).unwrap();
    (replies, log)
}

fn request(line: &str, body: &str) -> String {
    format!(
        "{line} HTTP/1.1\r\nHost: api\r\nConnection: close\r\nUser-Agent: SecretAgent/7\r\n\
         X-Forwarded-For: 203.0.113.77\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn c6_c10_c12_the_server_keeps_clicks_and_logs_no_secret() {
    let database = std::env::temp_dir().join(format!("server-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&database);
    let rows = || -> i64 {
        rusqlite::Connection::open(&database)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM clicks", [], |row| row.get(0))
            .unwrap()
    };
    let click = request("POST /api/click", r#"{"link_id":"x"}"#);
    let refused = request("POST /api/click", r#"{"link_id":"nope"}"#);
    let stats = request("GET /api/analytics", "");
    let profile = request("GET /api/profiles/learnwithparam", "");

    // The second start has no usable password and an existing database.
    for (password, expected_rows) in [(PASSWORD, 1), ("too-short-password", 2)] {
        let requests = [&click, &refused, &stats, &profile].map(Clone::clone);
        let (replies, log) = run(&database, password, &requests);
        for (reply, status) in replies.iter().zip(["204", "404", "401", "200"]) {
            assert!(
                reply.starts_with(&format!("HTTP/1.1 {status}")),
                "{status}: {reply}"
            );
        }
        assert_eq!(rows(), expected_rows);
        for secret in ["203.0.113.77", "SecretAgent", password] {
            assert!(!log.contains(secret), "{log}");
        }
    }

    // A failing database is logged, still without the visitor.
    rusqlite::Connection::open(&database)
        .unwrap()
        .execute_batch("DROP TABLE clicks")
        .unwrap();
    let (replies, log) = run(&database, PASSWORD, &[click]);
    assert!(replies[0].starts_with("HTTP/1.1 500"), "{}", replies[0]);
    assert!(log.contains("internal error"), "{log}");
    for secret in ["203.0.113.77", "SecretAgent", PASSWORD] {
        assert!(!log.contains(secret), "{log}");
    }
    std::fs::remove_file(&database).unwrap();
}
