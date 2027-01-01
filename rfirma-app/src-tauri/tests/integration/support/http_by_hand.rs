//! El HTTP mínimo de los servidores falsos: leer una petición y contestarla, contando lo que se mueve; no sabe qué se pide.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

use serde_json::Value;

/// De cuánto en cuánto se lee y se escribe.
const CHUNK: usize = 64 * 1024;

/// Una petición recibida.
#[derive(Clone, Debug)]
pub struct Received {
    pub method: String,
    pub path: String,
    pub authorization: Option<String>,
}

/// Una respuesta por escribir.
pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub location: Option<String>,
    pub range: Option<String>,
    pub body: Vec<u8>,
}

impl Answer {
    /// Solo el código.
    pub fn status(status: u16) -> Self {
        Self {
            status,
            kind: "application/json",
            location: None,
            range: None,
            body: Vec::new(),
        }
    }

    /// Con ese cuerpo.
    pub fn json(status: u16, body: &Value) -> Self {
        Self {
            body: body.to_string().into_bytes(),
            ..Self::status(status)
        }
    }

    /// Con esa cabecera `Location`.
    pub fn located(url: String) -> Self {
        Self {
            location: Some(url),
            ..Self::status(200)
        }
    }
}

/// La petición, con sus cabeceras y su cuerpo.
pub fn read_request(
    connection: &TcpStream,
) -> Option<(Received, BTreeMap<String, String>, Vec<u8>)> {
    read_request_telling(connection, &|_, _| {})
}

/// Como `read_request`, contando cada trozo del cuerpo que llega: cuántos bytes había y cuántos hay.
pub fn read_request_telling(
    connection: &TcpStream,
    arrived: &dyn Fn(usize, usize),
) -> Option<(Received, BTreeMap<String, String>, Vec<u8>)> {
    let mut reader = BufReader::new(connection);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let mut words = first.split_whitespace();
    let (method, path) = (words.next()?.to_owned(), words.next()?.to_owned());
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(": ") else {
            break;
        };
        headers.insert(name.to_ascii_lowercase(), value.to_owned());
    }
    let length = headers
        .get("content-length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    let mut read = 0;
    for chunk in body.chunks_mut(CHUNK) {
        reader.read_exact(chunk).ok()?;
        arrived(read, read + chunk.len());
        read += chunk.len();
    }
    let received = Received {
        method,
        path,
        authorization: headers.get("authorization").cloned(),
    };
    Some((received, headers, body))
}

/// Contesta con la hora de ese reloj y cierra.
pub fn write_answer(connection: TcpStream, answer: &Answer, clock: u64) -> std::io::Result<()> {
    write_answer_telling(connection, answer, clock, &|_, _| {})
}

/// Como `write_answer`, contando cada trozo del cuerpo antes de mandarlo: cuántos bytes iban y cuántos van.
pub fn write_answer_telling(
    mut connection: TcpStream,
    answer: &Answer,
    clock: u64,
    leaves: &dyn Fn(usize, usize),
) -> std::io::Result<()> {
    let location = answer
        .location
        .as_ref()
        .map(|url| format!("Location: {url}\r\n"))
        .unwrap_or_default();
    let range = answer
        .range
        .as_ref()
        .map(|range| format!("Range: {range}\r\n"))
        .unwrap_or_default();
    let date = chrono::DateTime::from_timestamp(clock.try_into().expect("cabe"), 0)
        .expect("es una fecha")
        .format("%a, %d %b %Y %H:%M:%S GMT");
    write!(
        connection,
        "HTTP/1.1 {} -\r\nDate: {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{location}{range}\
         Connection: close\r\n\r\n",
        answer.status,
        date,
        answer.kind,
        answer.body.len()
    )?;
    let mut sent = 0;
    for chunk in answer.body.chunks(CHUNK) {
        leaves(sent, sent + chunk.len());
        connection.write_all(chunk)?;
        sent += chunk.len();
    }
    Ok(())
}

/// Las dos partes de una subida: los metadatos y el contenido.
pub fn split_multipart(kind: &str, body: &[u8]) -> (Value, Vec<u8>) {
    let boundary = kind.split_once("boundary=").expect("lleva separador").1;
    let separator = format!("--{boundary}").into_bytes();
    let starts: Vec<usize> = body
        .windows(separator.len())
        .enumerate()
        .filter(|(_, window)| *window == separator)
        .map(|(at, _)| at)
        .collect();
    let [first, second, end] = starts[..] else {
        panic!("tienen que ser dos partes: {starts:?}");
    };
    let part = |from: usize, to: usize| {
        let part = &body[from..to - 2];
        let head = part
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("cada parte tiene cabeceras");
        part[head + 4..].to_vec()
    };
    (metadata_in(&part(first, second)), part(second, end))
}

/// Los metadatos que trae ese cuerpo.
pub fn metadata_in(body: &[u8]) -> Value {
    serde_json::from_slice(body).expect("los metadatos son JSON")
}
