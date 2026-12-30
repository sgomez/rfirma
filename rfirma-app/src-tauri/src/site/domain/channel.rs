//! El canal local visto desde dentro y sin socket: su cometido, dónde escucha, cuántas operaciones atiende, sus situaciones de error y el asa del abierto (ADR-0005, ADR-0009, ADR-0024).

use std::fmt;

use super::protocol::{NegotiatedCredential, Refusal, RelayChannelInfo, WireAnswer};

/// Cometido con el que se abrió el canal local.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChannelDuty {
    /// Servir la conversación con la credencial negociada, si la hay.
    Serve(NegotiatedCredential),
    /// Contestar un rechazo al primer mensaje y cerrar.
    Refuse(WireAnswer),
}

/// Dónde escucha el canal: los puertos que sorteó la sede, probados en el orden en que los
/// mandó, o un puerto fijo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChannelLocation {
    /// Puertos sorteados por la sede.
    Drawn(Vec<u16>),
    /// Puerto fijo, atado tal cual.
    Fixed(u16),
    /// Puertos sorteados por la sede para el transporte `service`: no caben en `Drawn`, que ya
    /// significa wss.
    Service(Vec<u16>),
    /// Servidor intermedio: sin puerto que escuchar, la operación viaja con sus servlets.
    Relay(RelayChannelInfo),
}

/// Cuántas operaciones atiende el trámite abierto sobre un canal (ADR-0024).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelTenure {
    /// Una sola: con su respuesta acaban el trámite y el proceso.
    OneOperation,
    /// Todas las que lleguen mientras siga conectado el primer cliente del WebSocket.
    WhileTheFirstClientStays,
    /// Todas las que lleguen hasta que el canal `service` pase noventa segundos sin una orden válida.
    UntilTheChannelIdles,
}

impl ChannelLocation {
    /// Cuántas operaciones atiende el trámite que escucha aquí.
    pub fn tenure(&self) -> ChannelTenure {
        match self {
            Self::Drawn(_) | Self::Fixed(_) => ChannelTenure::WhileTheFirstClientStays,
            Self::Service(_) => ChannelTenure::UntilTheChannelIdles,
            Self::Relay(_) => ChannelTenure::OneOperation,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situation {
    /// Ninguno de los puertos sorteados por la sede estaba libre.
    NoDrawnPortIsFree,
    /// Otra rFirma escucha ya en el puerto fijo y atiende al navegador (ADR-0024).
    ServedByAnotherInstance,
    /// El material criptográfico no puede utilizarse para la conexión TLS.
    MaterialNotUsable,
    /// Error del sistema al intentar iniciar la escucha en el socket.
    NotListening,
    /// El servidor intermedio no pudo completar la operación; el detalle va en `refusal()`.
    Relay,
}

/// Fallo del canal compuesto por situación clasificada y detalle técnico.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelError {
    situation: Situation,
    detail: String,
    refusal: Option<Box<Refusal>>,
    destination: Option<(String, String)>,
}

impl ChannelError {
    /// Crea un nuevo fallo con situación y detalle técnico.
    pub fn new(situation: Situation, detail: impl Into<String>) -> Self {
        Self {
            situation,
            detail: detail.into(),
            refusal: None,
            destination: None,
        }
    }

    /// Un fallo del servidor intermedio, ya clasificado con su `SAF_NN` y su detalle (ADR-0009).
    pub fn refused(refusal: Refusal) -> Self {
        Self {
            situation: Situation::Relay,
            detail: refusal.detail().to_owned(),
            refusal: Some(Box::new(refusal)),
            destination: None,
        }
    }

    /// Un fallo del servidor intermedio cuyo destino de subida ya se conocía al fallar.
    pub fn refused_at(
        refusal: Refusal,
        store_servlet: impl Into<String>,
        id: impl Into<String>,
    ) -> Self {
        Self {
            situation: Situation::Relay,
            detail: refusal.detail().to_owned(),
            refusal: Some(Box::new(refusal)),
            destination: Some((store_servlet.into(), id.into())),
        }
    }

    /// Situación clasificada del error.
    pub fn situation(&self) -> Situation {
        self.situation
    }

    /// Detalle técnico del error.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// El rechazo ya clasificado, cuando este error lo trae (servidor intermedio).
    pub fn refusal(&self) -> Option<&Refusal> {
        self.refusal.as_deref()
    }

    /// El destino de subida ya conocido cuando este fallo ocurrió (servidor intermedio).
    pub fn destination(&self) -> Option<(&str, &str)> {
        self.destination
            .as_ref()
            .map(|(store_servlet, id)| (store_servlet.as_str(), id.as_str()))
    }
}

impl fmt::Display for ChannelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.situation, self.detail)
    }
}

impl std::error::Error for ChannelError {}

/// Modo de llegada de la operación con la que se abrió el canal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrivalMode {
    /// El canal espera a que llegue un mensaje futuro.
    Awaited,
    /// La operación ya llegó resuelta al abrir el canal.
    Immediate,
}

/// Canal abierto con su puerto de escucha, asa de cierre, llegada y arranque diferido.
pub struct OpenChannel {
    port: u16,
    shutdown: Shutdown,
    arrival: ArrivalMode,
    delivery: Option<Delivery>,
}

impl OpenChannel {
    /// Crea un canal abierto con su puerto y asa de cierre, con llegada esperada.
    pub fn new(port: u16, shutdown: Shutdown) -> Self {
        Self {
            port,
            shutdown,
            arrival: ArrivalMode::Awaited,
            delivery: None,
        }
    }

    /// Un canal con llegada esperada que no acepta conexiones hasta que se dispara `start` (ADR-0020).
    pub fn awaiting(port: u16, shutdown: Shutdown, start: Delivery) -> Self {
        Self {
            port,
            shutdown,
            arrival: ArrivalMode::Awaited,
            delivery: Some(start),
        }
    }

    /// Un canal con la operación ya resuelta, cuya entrega no corre hasta registrarse el trámite (ADR-0016, ADR-0020).
    pub fn with_delivery(port: u16, shutdown: Shutdown, delivery: Delivery) -> Self {
        Self {
            port,
            shutdown,
            arrival: ArrivalMode::Immediate,
            delivery: Some(delivery),
        }
    }

    /// Puerto en el que escucha el canal.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// El modo de la llegada, sin retirar la entrega que pueda traer.
    pub fn arrival_mode(&self) -> ArrivalMode {
        self.arrival
    }

    /// Retira la entrega o el arranque diferido pendientes, para que quien llama decida cuándo dispararlo.
    pub fn take_delivery(&mut self) -> Option<Delivery> {
        self.delivery.take()
    }

    /// Dispara el arranque o la entrega diferidos del canal, si siguen pendientes.
    pub fn start(&mut self) {
        if let Some(delivery) = self.delivery.take() {
            delivery.now();
        }
    }

    /// Cierra el canal y deja de escuchar conexiones.
    pub fn close(self) {
        self.shutdown.now();
    }
}

impl std::fmt::Debug for OpenChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenChannel")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

/// Asa para apagar el servidor del canal.
pub struct Shutdown(Box<dyn FnOnce() + Send>);

impl Shutdown {
    /// Construye un asa de apagado a partir de una clausura.
    pub fn of(closing: impl FnOnce() + Send + 'static) -> Self {
        Self(Box::new(closing))
    }

    /// Ejecuta el apagado del servidor.
    pub fn now(self) {
        (self.0)();
    }
}

/// Entrega diferida de una operación o rechazo ya resuelto al abrir el canal.
pub struct Delivery(Box<dyn FnOnce() -> bool + Send>);

impl Delivery {
    /// Construye una entrega que no puede fallar a partir de una clausura.
    pub fn of(delivering: impl FnOnce() + Send + 'static) -> Self {
        Self::fallible(move || {
            delivering();
            true
        })
    }

    /// Construye una entrega cuya clausura dice si lo entregado salió.
    pub fn fallible(delivering: impl FnOnce() -> bool + Send + 'static) -> Self {
        Self(Box::new(delivering))
    }

    /// Dispara la entrega; `true` si lo entregado salió.
    pub fn now(self) -> bool {
        (self.0)()
    }
}

#[cfg(test)]
mod tests;
