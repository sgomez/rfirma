//! `Loopback`, la dirección de `127.0.0.1` a la que vuelve el navegador tras aceptar en Google; no entiende lo que trae, solo espera a que alguien lo reconozca.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::lock;
use crate::rounds::domain::error::{RoundError, Situation};
use crate::rounds::domain::google::Reply;
use crate::rounds::ports::WayBack;

const PATIENCE: Duration = Duration::from_secs(10);
const LARGEST_REQUEST: u64 = 16 * 1024;

enum Arrival {
    Request {
        target: String,
        connection: TcpStream,
    },
    Cancelled,
}

/// Escucha en un puerto libre mientras exista.
pub struct Loopback {
    listening: SocketAddr,
    address: String,
    goodbye: String,
    arrivals: Mutex<Receiver<Arrival>>,
    sender: Sender<Arrival>,
    closed: Arc<AtomicBool>,
}

impl Loopback {
    /// Empieza a escuchar; `goodbye` es lo que se lee en el navegador al acabar.
    pub fn listening(goodbye: &str) -> Result<Self, RoundError> {
        let unexpected = |error: std::io::Error| {
            RoundError::new(
                Situation::Unexpected,
                format!("escuchar la vuelta: {error}"),
            )
        };
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(unexpected)?;
        let listening = listener.local_addr().map_err(unexpected)?;
        let (sender, arrivals) = channel();
        let closed = Arc::new(AtomicBool::new(false));
        let (to_whoever_waits, over) = (sender.clone(), closed.clone());
        std::thread::spawn(move || {
            for connection in listener.incoming() {
                if over.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(connection) = connection else { continue };
                let sender = to_whoever_waits.clone();
                std::thread::spawn(move || {
                    if let Some(target) = target_asked_by(&connection) {
                        let _ = sender.send(Arrival::Request { target, connection });
                    }
                });
            }
        });
        Ok(Self {
            listening,
            address: format!("http://{listening}"),
            goodbye: goodbye.to_owned(),
            arrivals: Mutex::new(arrivals),
            sender,
            closed,
        })
    }
}

impl WayBack for Loopback {
    fn address(&self) -> &str {
        &self.address
    }

    fn wait(&self, understood: &dyn Fn(&str) -> Option<Reply>) -> Option<Reply> {
        let arrivals = lock(&self.arrivals);
        while let Ok(Arrival::Request { target, connection }) = arrivals.recv() {
            if let Some(reply) = understood(&target) {
                answer(connection, "200 OK", &self.goodbye);
                return Some(reply);
            }
            answer(connection, "404 Not Found", "");
        }
        None
    }

    fn cancel(&self) {
        let _ = self.sender.send(Arrival::Cancelled);
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&self.listening, PATIENCE);
    }
}

/// Lo que pide un GET, tras leer sus cabeceras enteras; nada, si no lo es.
fn target_asked_by(connection: &TcpStream) -> Option<String> {
    connection.set_read_timeout(Some(PATIENCE)).ok()?;
    connection.set_write_timeout(Some(PATIENCE)).ok()?;
    let mut lines = BufReader::new(connection.take(LARGEST_REQUEST)).lines();
    let first = lines.next()?.ok()?;
    lines
        .take_while(|line| line.as_ref().is_ok_and(|line| !line.is_empty()))
        .for_each(drop);
    let mut words = first.split(' ');
    let is_a_get = words.next() == Some("GET");
    words.next().filter(|_| is_a_get).map(str::to_owned)
}

fn answer(mut connection: TcpStream, status: &str, text: &str) {
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>rFirma</title>\
         <body style=\"font:1.25rem system-ui;text-align:center;margin-top:20vh\">{text}"
    );
    let _ = write!(
        connection,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}
