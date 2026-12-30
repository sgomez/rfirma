//! Quién ocupa ya el puerto fijo del canal: otra rFirma, que se reconoce por la CA local que firma su certificado, o un programa ajeno (ADR-0024).

use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use openssl::error::ErrorStack;
use openssl::ssl::{SslConnector, SslMethod};
use openssl::x509::store::X509StoreBuilder;

use crate::site::domain::local_ca::{LocalCa, PERMITTED_DNS_NAME};

const PATIENCE: Duration = Duration::from_secs(2);

/// Si quien escucha en el puerto es otra rFirma. Solo hace el saludo TLS: con el de WebSocket sería el primer cliente, y al irse cerraría esa instancia (ADR-0024).
pub(crate) fn is_another_instance(port: u16, ca: &LocalCa) -> bool {
    let Ok(connector) = connector_trusting_only(ca) else {
        return false;
    };
    connect(port).is_ok_and(|stream| connector.connect(PERMITTED_DNS_NAME, stream).is_ok())
}

fn connector_trusting_only(ca: &LocalCa) -> Result<SslConnector, ErrorStack> {
    let mut trusted = X509StoreBuilder::new()?;
    trusted.add_cert(ca.certificate().to_owned())?;
    let mut builder = SslConnector::builder(SslMethod::tls_client())?;
    builder.set_cert_store(trusted.build());
    Ok(builder.build())
}

fn connect(port: u16) -> std::io::Result<TcpStream> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let stream = TcpStream::connect_timeout(&address, PATIENCE)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    Ok(stream)
}
