use super::*;
use crate::repo::assets::reserve;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
};

#[test]
#[ignore = "Uses installed Git LFS and a loopback-only lock server"]
fn reservation_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init(root);
    fs::write(root.join("art.png"), "sample").unwrap();
    do_it(root, "save", &["art.png"]).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    git(
        root,
        &[
            "remote",
            "add",
            "origin",
            &format!("http://{address}/test.git"),
        ],
    )
    .unwrap();
    git(root, &["config", "credential.helper", ""]).unwrap();
    let server = std::thread::spawn(move || {
        let lock = r#"{"id":"1","path":"art.png","owner":{"name":"Test"},"locked_at":"2026-01-01T00:00:00Z"}"#;
        let mut held = false;
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let mut stream = BufReader::new(&socket);
            let mut line = String::new();
            stream.read_line(&mut line).unwrap();
            if line.starts_with("STOP") {
                break;
            }
            let mut length = 0;
            loop {
                let mut header = String::new();
                stream.read_line(&mut header).unwrap();
                if header.trim().is_empty() {
                    break;
                }
                if let Some(n) = header.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse::<usize>().unwrap()
                }
            }
            stream.read_exact(&mut vec![0; length]).unwrap();
            let entries = if held { lock } else { "" };
            let body = if line.contains("/locks/verify") {
                format!(r#"{{"ours":[{entries}],"theirs":[]}}"#)
            } else if line.starts_with("GET ") {
                format!(r#"{{"locks":[{entries}]}}"#)
            } else {
                held = !line.contains("/unlock");
                format!(r#"{{"lock":{lock}}}"#)
            };
            let status = if line.contains("/locks HTTP") {
                "201 Created"
            } else {
                "200 OK"
            };
            write!(socket,"HTTP/1.1 {status}\r\nContent-Type: application/vnd.git-lfs+json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let check = git(root, &["lfs", "locks", "--verify", "--json"]).unwrap();
    eprintln!("Empty reservation response: {check}");
    assert!(reserve(root, "art.png", "lock").unwrap().is_some());
    assert!(reserve(root, "art.png", "unlock").unwrap().is_none());
    studio::configure(root, true).unwrap();
    let old = request(root, "save", &[]).head;
    fs::write(root.join("art.png"), "edit").unwrap();
    assert_eq!(
        studio::reserve_edits(root, &Default::default())
            .unwrap()
            .len(),
        1
    );
    do_it(root, "save", &["art.png"]).unwrap();
    let head = request(root, "save", &[]).head;
    studio::mark(root, "main", &head).unwrap();
    assert!(studio::complete(root, "main", &old).is_err());
    assert!(reserve(root, "art.png", "check").unwrap().is_some());
    studio::complete(root, "main", &head).unwrap();
    assert!(reserve(root, "art.png", "check").unwrap().is_none());
    std::net::TcpStream::connect(address)
        .unwrap()
        .write_all(b"STOP\n")
        .unwrap();
    server.join().unwrap();
}
