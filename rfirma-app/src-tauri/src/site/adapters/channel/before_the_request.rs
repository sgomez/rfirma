//! Una conexión del canal hasta el primer byte de su petición: la observa y avisa de cómo queda si no llega; no decide la causa.

use std::sync::atomic::{AtomicU64, Ordering};

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::TcpStream;

use crate::site::adapters::channel::acceptor::{
    rejected_the_certificate, LocalTlsAcceptor, LocalTlsStream,
};
use crate::site::domain::connection_signs::{ConnectionId, ConnectionSign};
use crate::site::ports::Inbox;

/// El flujo cifrado, con los primeros bytes de la petición aún por leer.
pub(super) type SpokenStream = BufReader<LocalTlsStream>;

/// En el puerto fijo, irse callada tras el TLS es lo que hace otra rFirma para saber quién lo ocupa (ADR-0024).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortKind {
    /// Uno de los que sorteó la sede.
    Drawn,
    /// El del protocolo v3, igual para todos.
    Fixed,
}

/// Lleva la conexión hasta el primer byte de su petición, o avisa al buzón de por qué no llega.
pub(super) async fn up_to_its_first_byte(
    stream: TcpStream,
    acceptor: &LocalTlsAcceptor,
    port: PortKind,
    inbox: &Inbox,
) -> Option<SpokenStream> {
    let connection = next_connection();
    let tell = |sign| inbox.connection_gave(connection, sign);

    tell(ConnectionSign::Opened);
    if left_without_a_byte(&stream).await {
        tell(ConnectionSign::LeftWithoutAByte);
        return None;
    }
    let mut encrypted = match acceptor.accept(stream).await {
        Ok(encrypted) => BufReader::new(encrypted),
        Err(error) => {
            tell(if rejected_the_certificate(&error) {
                ConnectionSign::CertificateRejected
            } else {
                ConnectionSign::Nothing
            });
            return None;
        }
    };

    tell(ConnectionSign::SilentAndOpen);
    if encrypted
        .fill_buf()
        .await
        .is_ok_and(|bytes| !bytes.is_empty())
    {
        tell(ConnectionSign::Nothing);
        return Some(encrypted);
    }
    tell(match port {
        PortKind::Drawn => ConnectionSign::SilentAndGone,
        PortKind::Fixed => ConnectionSign::Nothing,
    });
    None
}

fn next_connection() -> ConnectionId {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    ConnectionId(NEXT.fetch_add(1, Ordering::Relaxed))
}

async fn left_without_a_byte(stream: &TcpStream) -> bool {
    !matches!(stream.peek(&mut [0]).await, Ok(read) if read > 0)
}
