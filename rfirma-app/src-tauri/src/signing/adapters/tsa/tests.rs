use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver};

use super::{HttpTimestampAuthority, ANSWER_TIMEOUT};
use crate::signing::domain::tsa::Tsa;
use crate::signing::ports::TimestampAuthority;

const A_REQUEST: &[u8] = b"\x30\x03\x02\x01\x01";
const AN_ANSWER: &[u8] = b"\x30\x03\x02\x01\x00";

struct Received {
    head: String,
    body: Vec<u8>,
}

fn received_by(stream: &TcpStream) -> Received {
    let mut reader = BufReader::new(stream);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert_ne!(reader.read_line(&mut head).expect("se lee la cabecera"), 0);
    }
    let head = head.to_ascii_lowercase();
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .map_or(0, |length| length.parse().expect("es un número"));
    let mut body = vec![0; length];
    reader.read_exact(&mut body).expect("se lee el cuerpo");
    Received { head, body }
}

/// Un servidor que contesta una vez `status` y `body`; devuelve `host:puerto` y lo que le llegó.
fn a_server_answering(status: &'static str, body: &'static [u8]) -> (String, Receiver<Received>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    let address = listener.local_addr().expect("tiene dirección").to_string();
    let (sender, received) = channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("llega la petición");
        sender
            .send(received_by(&stream))
            .expect("la prueba escucha");
        let head = format!(
            "HTTP/1.1 {status}\r\nLocation: /otra\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream
            .write_all(&[head.as_bytes(), body].concat())
            .expect("se contesta");
    });
    (address, received)
}

fn tsa_at(url: &str, login: Option<(&str, &str)>) -> Tsa {
    Tsa::at(url, login).expect("la URL vale")
}

#[test]
fn the_request_is_posted_as_a_timestamp_query_and_the_answer_comes_back_untouched() {
    let (address, received) = a_server_answering("200 OK", AN_ANSWER);

    let answer = HttpTimestampAuthority
        .answer(
            &tsa_at(&format!("http://{address}/sello?a=1"), None),
            A_REQUEST,
        )
        .expect("la TSA contesta");

    assert_eq!(answer, AN_ANSWER);
    let received = received.recv().expect("le llegó la petición");
    assert!(
        received.head.starts_with("post /sello?a=1 "),
        "{}",
        received.head
    );
    assert!(received
        .head
        .contains("content-type: application/timestamp-query"));
    assert!(!received.head.contains("authorization"));
    assert_eq!(received.body, A_REQUEST);
}

#[test]
fn the_login_goes_as_basic_authentication_and_wins_over_the_one_in_the_url() {
    for (credentials, login, basic) in [
        ("", Some(("alice", "s3cr3t")), "ywxpy2u6cznjcjn0"),
        ("bob:otra@", Some(("alice", "s3cr3t")), "ywxpy2u6cznjcjn0"),
        ("alice:s3cr3t@", None, "ywxpy2u6cznjcjn0"),
    ] {
        let (address, received) = a_server_answering("200 OK", AN_ANSWER);

        HttpTimestampAuthority
            .answer(
                &tsa_at(&format!("http://{credentials}{address}/"), login),
                A_REQUEST,
            )
            .expect("la TSA contesta");

        let head = received.recv().expect("le llegó la petición").head;
        assert_eq!(head.matches("authorization:").count(), 1, "{head}");
        assert!(
            head.contains(&format!("authorization: basic {basic}")),
            "{head}"
        );
    }
}

fn failure_at(address: &str) -> String {
    let url = format!("http://alice:s3cr3t@{address}/?clave=en-la-url");
    let failure = HttpTimestampAuthority
        .answer(&tsa_at(&url, None), A_REQUEST)
        .expect_err("la TSA no da respuesta");
    for secret in ["alice", "s3cr3t", "en-la-url"] {
        assert!(!failure.contains(secret), "sale «{secret}»: {failure}");
    }
    failure
}

#[test]
fn an_http_error_fails_with_its_status_and_without_what_the_server_writes() {
    for status in ["401 Unauthorized", "500 Internal Server Error", "302 Found"] {
        let (address, _received) = a_server_answering(status, b"alice:s3cr3t no entra");

        let failure = failure_at(&address);

        assert!(failure.contains(status), "{failure}");
    }
}

#[test]
fn nobody_listening_fails_without_telling_the_url() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    let address = listener.local_addr().expect("tiene dirección").to_string();
    drop(listener);

    assert!(!failure_at(&address).is_empty());
}

#[test]
fn a_tsa_that_never_answers_is_given_up_on() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    let address = listener.local_addr().expect("tiene dirección").to_string();
    let started = std::time::Instant::now();

    let failure = failure_at(&address);

    assert!(failure.contains("no contesta"), "{failure}");
    assert!(started.elapsed() < ANSWER_TIMEOUT * 5);
}

#[test]
fn it_answers_inside_a_runtime_of_one_thread() {
    let (address, _received) = a_server_answering("200 OK", AN_ANSWER);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("el runtime se crea");

    let answer = runtime.block_on(async {
        HttpTimestampAuthority.answer(&tsa_at(&format!("http://{address}/"), None), A_REQUEST)
    });

    assert_eq!(answer.as_deref(), Ok(AN_ANSWER));
}

#[test]
fn while_the_tsa_thinks_the_runtime_goes_on_with_its_other_tasks() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    let address = listener.local_addr().expect("tiene dirección").to_string();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .build()
        .expect("el runtime se crea");
    let (sender, done) = channel();

    let signing = runtime.spawn(async move {
        let other = sender.clone();
        tokio::spawn(async move { other.send("la otra tarea") });
        let answer =
            HttpTimestampAuthority.answer(&tsa_at(&format!("http://{address}/"), None), A_REQUEST);
        assert!(answer.is_err());
        sender.send("la TSA")
    });

    runtime
        .block_on(signing)
        .expect("la firma acaba")
        .expect("la prueba escucha");
    assert_eq!(done.iter().collect::<Vec<_>>(), ["la otra tarea", "la TSA"]);
}
