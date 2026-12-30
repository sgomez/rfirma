//! Invocación de sede por esquema de URL: la negociación de arranque, que elige canal y códec y decide si un rechazo sale por el socket o por la ventana; no dispara la entrega (ADR-0005, ADR-0017).

use std::sync::Arc;

use crate::site::domain::channel::{ChannelDuty, ChannelError, ChannelLocation, OpenChannel};
use crate::site::domain::protocol::{
    location_for_a_refusal, AfirmaUrl, CipherKey, LaunchRequest, NegotiatedCredential, Refusal,
    RefusalSituation, RelayChannelInfo, RelayRequest, SafCode, WireAnswer, THIRD_PROTOCOL_VERSION,
};

use super::errand::{Errand, LiveErrand, NegotiatedCodec};

pub use super::errand::ChannelTransport;

/// Construye el códec de `service` con la versión que declaró esta invocación.
pub type ServiceCodecFactory = Arc<dyn Fn(i64) -> NegotiatedCodec + Send + Sync>;

/// Construye el códec del servidor intermedio con la clave y la versión que trajo esta invocación.
pub type RelayCodecFactory = Arc<dyn Fn(Option<CipherKey>, i64) -> NegotiatedCodec + Send + Sync>;

/// La tabla de adaptadores que la raíz de composición entrega a la negociación: el códec que
/// habla cada forma de invocación de arranque. Un verbo o un transporte nuevos son una fila más.
#[derive(Clone)]
pub struct CodecTable {
    /// Códec de la versión 4: puertos sorteados por la sede.
    pub v4: NegotiatedCodec,
    /// Códec de la versión 3: puerto fijo, sin sorteo.
    pub v3: NegotiatedCodec,
    /// Códec del transporte `service`, sin WebSocket, construido con la versión de cada invocación.
    pub v1: ServiceCodecFactory,
    /// Códec del servidor intermedio, construido con la clave y la versión de cada invocación.
    pub relay: RelayCodecFactory,
}

impl CodecTable {
    /// El códec que habla la versión de protocolo que la sede declaró.
    fn codec_for(&self, version: i64) -> NegotiatedCodec {
        if version == THIRD_PROTOCOL_VERSION {
            return self.v3.clone();
        }

        self.v4.clone()
    }
}

/// Resultado de la negociación de protocolo y canal para una invocación.
pub struct Negotiated {
    /// Códec acordado para leer operaciones y escribir respuestas.
    pub codec: NegotiatedCodec,
    /// Dónde escuchará el canal.
    pub location: ChannelLocation,
    /// Credencial negociada para autenticar la sesión, si la sede la exige.
    pub credential: NegotiatedCredential,
}

/// Negocia el códec y los parámetros de canal a partir de la forma de la URL de invocación.
pub fn negotiate(url: &AfirmaUrl, codecs: &CodecTable) -> Result<Negotiated, Refusal> {
    let request = LaunchRequest::from_url(url)?;
    let codec = match request.location() {
        ChannelLocation::Relay(info) => (codecs.relay)(info.key.clone(), request.version()),
        ChannelLocation::Service(_) => (codecs.v1)(request.version()),
        _ => codecs.codec_for(request.version()),
    };
    Ok(Negotiated {
        codec,
        location: request.location().clone(),
        credential: request.credential().clone(),
    })
}

/// Desenlace del intento de atención a la invocación de la sede.
#[derive(Debug)]
pub enum Attendance {
    /// Canal abierto sirviendo la conversación con la sede.
    Serving {
        /// Canal abierto para la sesión, con la entrega o la escucha aún sin arrancar.
        channel: OpenChannel,
        /// Trámite activo registrado.
        errand: Errand,
    },
    /// Canal abierto exclusivamente para comunicar un rechazo.
    RefusingOverTheChannel {
        /// Canal abierto para responder.
        channel: OpenChannel,
        /// Respuesta de rechazo a enviar.
        answer: WireAnswer,
        /// El rechazo sin traducir, para la ventana oculta que lo sostiene.
        refusal: Refusal,
    },
    /// Rechazo notificado a través de la ventana por falta de canal.
    RefusingInTheWindow(Refusal),
    /// Error al intentar abrir el canal de comunicación.
    ChannelNotOpened(ChannelError),
}

/// Atiende la invocación de arranque recibida por el protocolo afirma://.
pub fn attend_launch(
    url: &str,
    codecs: &CodecTable,
    transport: ChannelTransport<'_>,
    live: &LiveErrand,
) -> Attendance {
    let url = match AfirmaUrl::parse(url) {
        Ok(url) => url,
        Err(refusal) => return Attendance::RefusingInTheWindow(refusal),
    };

    match negotiate(&url, codecs) {
        Ok(negotiated) => {
            let duty = ChannelDuty::Serve(negotiated.credential.clone());
            match transport(&negotiated.location, duty) {
                Ok(channel) => {
                    let errand = Errand::of(
                        negotiated.credential,
                        channel.arrival_mode(),
                        negotiated.codec,
                    )
                    .with_tenure(negotiated.location.tenure());
                    if live.begin(errand.clone()) {
                        return Attendance::Serving { channel, errand };
                    }

                    channel.close();
                    refuse(
                        &url,
                        Refusal::new(
                            SafCode::CannotOpenSocket,
                            "ya hay un tramite de sede vivo: no se atienden dos a la vez",
                        )
                        .because(RefusalSituation::ErrandInFlight),
                        transport,
                    )
                }
                Err(error) => refuse_after_resolution_failure(&url, error, transport),
            }
        }
        Err(refusal) => refuse(&url, refusal, transport),
    }
}

/// Convierte un fallo de resolución del servidor intermedio en un rechazo por el canal, igual que
/// un rechazo de negociación: si el fallo ya conocía su destino, se sube; si no, se queda en la
/// ventana.
fn refuse_after_resolution_failure(
    url: &AfirmaUrl,
    error: ChannelError,
    transport: ChannelTransport<'_>,
) -> Attendance {
    let destination = error
        .destination()
        .map(|(store_servlet, id)| (store_servlet.to_owned(), id.to_owned()));
    let refusal = error.refusal().cloned();

    match (destination, refusal) {
        (Some((store_servlet, id)), Some(refusal)) => refuse_at(
            relay_destination_location(url, store_servlet, id),
            refusal,
            transport,
        ),
        _ => Attendance::ChannelNotOpened(error),
    }
}

/// La ubicación de servidor intermedio de un destino de subida ya resuelto, sin nada más que
/// recuperar.
fn relay_destination_location(
    url: &AfirmaUrl,
    store_servlet: String,
    id: String,
) -> ChannelLocation {
    ChannelLocation::Relay(RelayChannelInfo {
        operation: url.clone(),
        request: RelayRequest::Inline { store_servlet, id },
        key: None,
        active_wait: false,
    })
}

fn refuse(url: &AfirmaUrl, refusal: Refusal, transport: ChannelTransport<'_>) -> Attendance {
    let Some(location) = location_for_a_refusal(url) else {
        return Attendance::RefusingInTheWindow(refusal);
    };

    refuse_at(location, refusal, transport)
}

fn refuse_at(
    location: ChannelLocation,
    refusal: Refusal,
    transport: ChannelTransport<'_>,
) -> Attendance {
    match transport(&location, ChannelDuty::Refuse(refusal.answer())) {
        Ok(channel) => Attendance::RefusingOverTheChannel {
            channel,
            answer: refusal.answer(),
            refusal,
        },
        Err(_) => Attendance::RefusingInTheWindow(refusal),
    }
}

#[cfg(test)]
mod tests;
