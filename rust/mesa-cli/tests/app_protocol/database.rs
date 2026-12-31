//! The PostgreSQL messages one data request exchanges, answered by hand.
use super::secure::{input, send};
use crate::common::Live;
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend((body.len() as i32 + 4).to_be_bytes());
    out.extend(body);
    out
}

fn next(tcp: &mut TcpStream) -> Option<(u8, Vec<u8>)> {
    let mut head = [0; 5];
    tcp.read_exact(&mut head).ok()?;
    let size = i32::from_be_bytes(head[1..].try_into().unwrap()) as usize - 4;
    let mut body = vec![0; size];
    tcp.read_exact(&mut body).unwrap();
    Some((head[0], body))
}

/// A row description of text columns.
fn columns(names: &[&str]) -> Vec<u8> {
    let mut body = (names.len() as i16).to_be_bytes().to_vec();
    for name in names {
        body.extend(name.as_bytes());
        body.extend([0; 7]);
        body.extend(25i32.to_be_bytes());
        body.extend((-1i16).to_be_bytes());
        body.extend((-1i32).to_be_bytes());
        body.extend([0; 2]);
    }
    message(b'T', &body)
}

fn row(cells: &[&str]) -> Vec<u8> {
    let mut body = (cells.len() as i16).to_be_bytes().to_vec();
    for cell in cells {
        body.extend((cell.len() as i32).to_be_bytes());
        body.extend(cell.as_bytes());
    }
    message(b'D', &body)
}

#[test]
fn api_protocol_postgres_reads_in_a_read_only_transaction() {
    let live = Live::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().unwrap();
        let mut size = [0; 4];
        tcp.read_exact(&mut size).unwrap();
        let mut hello = vec![0; i32::from_be_bytes(size) as usize - 4];
        tcp.read_exact(&mut hello).unwrap();
        let hello = String::from_utf8_lossy(&hello).into_owned();
        assert!(hello.contains("user\0crew\0") && hello.contains("database\0fleet\0"));
        tcp.write_all(&message(b'R', &3i32.to_be_bytes())).unwrap();
        assert_eq!(next(&mut tcp).unwrap(), (b'p', b"invented-once\0".to_vec()));
        let ready = message(b'Z', b"T");
        tcp.write_all(&[message(b'R', &0i32.to_be_bytes()), ready.clone()].concat())
            .unwrap();
        let mut queries = vec![];
        while let Some((kind, body)) = next(&mut tcp) {
            let said = String::from_utf8_lossy(&body)
                .trim_end_matches('\0')
                .to_owned();
            let answer = match kind {
                b'P' => message(b'1', b""),
                b'D' => [
                    message(b't', &0i16.to_be_bytes()),
                    columns(&["name", "token"]),
                ]
                .concat(),
                b'S' => ready.clone(),
                b'C' => message(b'3', b""),
                b'Q' => {
                    let rows = if said.starts_with("DECLARE") {
                        [
                            message(b'C', b"DECLARE CURSOR\0"),
                            columns(&["name", "token"]),
                            row(&["Kelp", "invented-row"]),
                            row(&["Buoy", "invented-row"]),
                            message(b'C', b"FETCH 2\0"),
                        ]
                        .concat()
                    } else {
                        message(b'C', b"DONE\0")
                    };
                    queries.push(said);
                    [rows, ready.clone()].concat()
                }
                _ => break,
            };
            tcp.write_all(&answer).unwrap();
        }
        queries
    });
    let origin = format!("postgres://{addr}");
    let mut draft = input(
        &format!("{origin}/fleet"),
        json!({"kind":"Data","limit":1}),
        "SELECT name, token FROM ship;",
    );
    draft["request"]["auth"] = json!("basic");
    draft["connection"] = json!({"origin":origin,
        "credentials":{"username":"crew","password":"invented-once"}});
    let result = send(&live, &draft);
    let event = &result["data"]["events"][0];
    assert_eq!(event["columns"], json!(["name", "token"]), "{result}");
    assert_eq!(event["rows"], json!([["Kelp", "[redacted]"]]));
    assert_eq!(event["truncated"], true);
    assert_eq!(
        server.join().unwrap(),
        [
            "BEGIN READ ONLY; SELECT 1",
            "DECLARE mesa NO SCROLL CURSOR FOR SELECT name, token FROM ship; FETCH 2 FROM mesa",
            "ROLLBACK"
        ]
    );
}
