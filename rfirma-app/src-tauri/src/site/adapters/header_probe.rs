//! Los servidores HTTP de una petición con los que se prueban los cuatro clientes de sede: devuelven el `Authorization`, rechazan, tardan, ponen una cookie o presentan un certificado TLS sin CA de confianza; solo en pruebas.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

/// `alice:s3cr3t` en base64, tal como sale en la cabecera.
pub(in crate::site::adapters) const ALICE_BASIC: &str = "Basic YWxpY2U6czNjcjN0";

/// Sirve una petición en el bucle local; devuelve `host:puerto/servicio` y el receptor de la cabecera.
pub(in crate::site::adapters) fn authorization_probe() -> (String, mpsc::Receiver<Option<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    let address = listener.local_addr().expect("tiene direccion");
    let (sender, received) = mpsc::channel();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("llega la peticion");
        let mut reader = BufReader::new(stream);
        let mut authorization = None;
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("se lee la cabecera");
            if line == "\r\n" || line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                match name.to_ascii_lowercase().as_str() {
                    "authorization" => authorization = Some(value.trim().to_owned()),
                    "content-length" => length = value.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("se lee el cuerpo");
        reader
            .get_mut()
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .expect("se contesta");
        sender.send(authorization).expect("la prueba escucha");
    });
    (format!("{address}/servicio"), received)
}

/// La URL con `alice:s3cr3t@` delante del host.
pub(in crate::site::adapters) fn with_alice(address_and_path: &str) -> String {
    format!("http://alice:s3cr3t@{address_and_path}")
}

pub(in crate::site::adapters) fn without_credentials(address_and_path: &str) -> String {
    format!("http://{address_and_path}")
}

/// Sirve una petición con `status` y `body`; devuelve la URL completa.
pub(in crate::site::adapters) fn rejecting_server(status: &str, body: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    let url = format!(
        "http://{}/servicio",
        listener.local_addr().expect("tiene direccion")
    );
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("llega la peticion");
        let mut reader = BufReader::new(stream);
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("se lee la cabecera");
            if line == "\r\n" || line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
        }
        let mut request_body = vec![0; length];
        reader
            .read_exact(&mut request_body)
            .expect("se lee el cuerpo");
        reader
            .get_mut()
            .write_all(answer.as_bytes())
            .expect("se contesta");
    });
    url
}

/// Sirve una petición y contesta `200` con `body` pasados `delay`; devuelve la URL completa.
pub(in crate::site::adapters) fn slow_server(
    delay: std::time::Duration,
    body: &'static str,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    let url = format!(
        "http://{}/servicio",
        listener.local_addr().expect("tiene direccion")
    );
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("llega la peticion");
        let mut reader = BufReader::new(stream);
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("se lee la cabecera");
            if line == "\r\n" || line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
        }
        let mut request_body = vec![0; length];
        reader
            .read_exact(&mut request_body)
            .expect("se lee el cuerpo");
        std::thread::sleep(delay);
        let answer = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = reader.get_mut().write_all(answer.as_bytes());
    });
    url
}

/// Más que el límite que el cliente conserva para conectar.
pub(in crate::site::adapters) const BEYOND_CONNECT_LIMIT: std::time::Duration =
    super::CONNECT_TIMEOUT.saturating_add(std::time::Duration::from_millis(500));

/// Sirve una petición que pone `set_cookie`; devuelve la URL y el receptor de la cabecera `Cookie` que llegó.
pub(in crate::site::adapters) fn cookie_probe(
    set_cookie: &'static str,
) -> (String, mpsc::Receiver<Option<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    let url = format!(
        "http://{}/servicio",
        listener.local_addr().expect("tiene direccion")
    );
    let (sender, received) = mpsc::channel();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("llega la peticion");
        let mut reader = BufReader::new(stream);
        let mut cookie = None;
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("se lee la cabecera");
            if line == "\r\n" || line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                match name.to_ascii_lowercase().as_str() {
                    "cookie" => cookie = Some(value.trim().to_owned()),
                    "content-length" => length = value.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("se lee el cuerpo");
        let answer = format!(
            "HTTP/1.1 200 OK\r\nSet-Cookie: {set_cookie}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        reader
            .get_mut()
            .write_all(answer.as_bytes())
            .expect("se contesta");
        sender.send(cookie).expect("la prueba escucha");
    });
    (url, received)
}

/// Sirve por TLS, con un certificado que ninguna CA del sistema avala, y devuelve la URL; el saludo falla en el cliente.
pub(in crate::site::adapters) fn untrusted_tls_server() -> String {
    tls_server_answering("").0
}

/// Sirve una petición por TLS con `body`; devuelve la URL y el PEM de la CA que avala al servidor.
pub(in crate::site::adapters) fn tls_server_answering(body: &'static str) -> (String, Vec<u8>) {
    use crate::site::adapters::channel::acceptor::LocalTlsAcceptor;
    use crate::site::adapters::tls::LocalServerCertificate;
    use crate::site::domain::local_ca::{ChannelMark, LocalCa};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let ca = LocalCa::generate(ChannelMark::Native).expect("se genera la CA");
    let certificate = LocalServerCertificate::issued_by(&ca).expect("se emite el certificado");
    let acceptor = LocalTlsAcceptor::from_pem(
        &certificate.certificate_pem().expect("certificado en PEM"),
        &certificate.private_key_pem().expect("clave en PEM"),
    )
    .expect("el aceptador se crea");
    let listener = TcpListener::bind("127.0.0.1:0").expect("hay un puerto libre");
    listener
        .set_nonblocking(true)
        .expect("tokio pide el socket no bloqueante");
    let url = format!(
        "https://{}/servicio",
        listener.local_addr().expect("tiene direccion")
    );
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
            .expect("se crea el runtime")
            .block_on(async move {
                let listener =
                    tokio::net::TcpListener::from_std(listener).expect("tokio adopta el socket");
                let (stream, _) = listener.accept().await.expect("llega la conexion");
                let Ok(mut stream) = acceptor.accept(stream).await else {
                    return;
                };
                let _ = stream.read(&mut [0; 4096]).await;
                let answer = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(answer.as_bytes()).await;
                let _ = stream.shutdown().await;
            });
    });
    (url, ca.certificate_pem().expect("la CA en PEM"))
}
