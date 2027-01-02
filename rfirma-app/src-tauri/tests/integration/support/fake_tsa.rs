//! Una TSA RFC 3161 por HTTP en el bucle local, sobre `openssl ts`, para las pruebas del sello de tiempo (ADR-0030).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Una TSA RFC 3161 por HTTP: cada petición la contesta `openssl ts -reply`.
pub(crate) struct FakeTsa {
    url: String,
    #[cfg_attr(not(feature = "rades"), allow(dead_code))]
    certificate: PathBuf,
}

impl FakeTsa {
    pub(crate) fn start(name: &str) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&folder).expect("debería poder crearse la carpeta de la TSA");
        write_the_authority(&folder);
        let certificate = folder.join("tsa.pem");
        let listener = TcpListener::bind("127.0.0.1:0").expect("debería abrirse un puerto");
        let url = format!(
            "http://{}/tsa",
            listener.local_addr().expect("el puerto tiene dirección")
        );
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                answer(stream, &folder);
            }
        });
        Self { url, certificate }
    }

    pub(crate) fn url(&self) -> &str {
        &self.url
    }

    /// El certificado con el que sella, en PEM.
    #[cfg(feature = "rades")]
    pub(crate) fn certificate(&self) -> &Path {
        &self.certificate
    }
}

/// Una URL de TSA en un puerto donde no escucha nadie.
pub(crate) fn unreachable_url() -> String {
    let probe = TcpListener::bind("127.0.0.1:0").expect("debería abrirse un puerto");
    let address = probe.local_addr().expect("el puerto tiene dirección");
    drop(probe);
    format!("http://{address}/tsa")
}

fn write_the_authority(folder: &Path) {
    let key = folder.join("tsa.key");
    let certificate = folder.join("tsa.pem");
    let made = Command::new("openssl")
        .args([
            "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
        ])
        .args(["-subj", "/CN=rfirma fake TSA"])
        .args(["-addext", "extendedKeyUsage=critical,timeStamping"])
        .arg("-keyout")
        .arg(&key)
        .arg("-out")
        .arg(&certificate)
        .output()
        .expect("debería ejecutarse openssl req");
    assert!(
        made.status.success(),
        "openssl no creó el certificado de la TSA: {}",
        String::from_utf8_lossy(&made.stderr)
    );
    std::fs::write(folder.join("serial"), "01\n").expect("debería escribirse el serial");
    std::fs::write(
        folder.join("tsa.cnf"),
        format!(
            "[ tsa ]\ndefault_tsa = fake\n[ fake ]\nserial = {}\nsigner_digest = sha256\n\
             default_policy = 0.4.0.2023.1.1\ndigests = sha1, sha256, sha384, sha512\n\
             ess_cert_id_alg = sha256\n",
            folder.join("serial").display()
        ),
    )
    .expect("debería escribirse la configuración de la TSA");
}

fn answer(mut stream: TcpStream, folder: &Path) {
    let query = folder.join("query.tsq");
    std::fs::write(&query, request_body(&stream)).expect("debería guardarse la petición");
    let reply = reply_to(&query, folder);
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/timestamp-reply\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        reply.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&reply);
}

fn request_body(stream: &TcpStream) -> Vec<u8> {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .expect("debería leerse la cabecera");
        if line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().expect("Content-Length es un número");
            }
        }
    }
    let mut body = vec![0; length];
    reader
        .read_exact(&mut body)
        .expect("debería leerse la petición");
    body
}

fn reply_to(query: &Path, folder: &Path) -> Vec<u8> {
    let reply = folder.join("reply.tsr");
    let made = Command::new("openssl")
        .args(["ts", "-reply", "-config"])
        .arg(folder.join("tsa.cnf"))
        .arg("-queryfile")
        .arg(query)
        .arg("-signer")
        .arg(folder.join("tsa.pem"))
        .arg("-inkey")
        .arg(folder.join("tsa.key"))
        .arg("-out")
        .arg(&reply)
        .output()
        .expect("debería ejecutarse openssl ts");
    assert!(
        made.status.success(),
        "openssl no selló la petición: {}",
        String::from_utf8_lossy(&made.stderr)
    );
    std::fs::read(reply).expect("debería leerse la respuesta de la TSA")
}
