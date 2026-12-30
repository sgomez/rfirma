//! El arranque: si se enseña la ventana principal o se atiende un trámite de sede, cuándo se abre la ventana de sede y cuándo se dispara la entrega (ADR-0005, ADR-0020).

pub mod channel;
pub mod repair;

use std::path::PathBuf;

use crate::site::domain::channel::{ArrivalMode, ChannelError, Situation as ChannelSituation};
use crate::site::domain::local_ca::ChannelMark;
use crate::site::domain::trust::{blocks_the_site, Moment as TrustMoment};
use crate::site::ports::{LocalCaSlots, TrustStores};

use crate::site::domain::protocol::{
    warns_of_an_old_web_client, AfirmaUrl, Refusal, RefusalSituation, SafCode,
};

use super::errand::{Acknowledgement, Errand, LiveErrand, Moment, NoChannel};
use super::site::{self, Attendance, ChannelTransport, CodecTable};
use super::trust;

pub use channel::{hold_the_channel, HeldChannel};
pub use repair::{repair_the_local_ca, LocalCaTrust};

use std::sync::Arc;
use std::time::Duration;

pub const WAITING_THRESHOLD: Duration = Duration::from_secs(30);

/// Puerto para gestionar la ventana de diálogo de sede (ADR-0005).
pub trait SiteWindow: Send + Sync + 'static {
    /// Abre la ventana con el contenido inicial (oculta si el trámite abre canal).
    fn open(&self, content: SiteWindowContent<'_>);
    /// Muestra y da foco a la ventana.
    fn show(&self);
    /// Trae la ventana delante y le da el foco, sin volver a publicar el momento (ADR-0020).
    fn raise(&self);
    /// Oculta la ventana sin cerrarla, a la espera de la siguiente operación.
    fn hide(&self);
    /// Cierra la ventana, y con ella el proceso.
    fn close(&self);
    /// Notifica que el trámite ha terminado, con el acuse de que la respuesta ya salió por el
    /// canal; cierra la ventana solo si sigue oculta.
    fn errand_ended(&self, delivered: Acknowledgement);
}

impl<T: SiteWindow + ?Sized> SiteWindow for Arc<T> {
    fn open(&self, content: SiteWindowContent<'_>) {
        (**self).open(content);
    }
    fn show(&self) {
        (**self).show();
    }
    fn raise(&self) {
        (**self).raise();
    }
    fn hide(&self) {
        (**self).hide();
    }
    fn close(&self) {
        (**self).close();
    }
    fn errand_ended(&self, delivered: Acknowledgement) {
        (**self).errand_ended(delivered);
    }
}

/// Contenido inicial que debe mostrar la ventana de sede.
#[derive(Debug)]
pub enum SiteWindowContent<'a> {
    /// Trámite activo en servicio.
    TheErrand(&'a Errand),
    /// Trámite bloqueado por una condición irrecuperable.
    ADeadEnd(DeadEnd),
    /// Aviso de un cliente web antiguo, que retiene el arranque hasta descartarlo.
    TheOldWebClientWarning,
}

/// Situaciones de bloqueo que impiden continuar el trámite con la sede.
#[derive(Debug)]
pub enum DeadEnd {
    /// No se pudo abrir el canal local en los puertos solicitados.
    ChannelNotOpened,
    /// La CA local no está registrada en ningún almacén NSS de confianza (ADR-0005).
    NoLocalCa,
    /// Rechazo de la invocación sin canal disponible para comunicarlo.
    RefusedWithoutChannel(Refusal),
}

/// Estado de disponibilidad de la CA local en los almacenes del sistema (ADR-0005).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCaReach {
    /// La CA local no está presente en ningún almacén revisado.
    Nowhere,
    /// La CA local está presente o no se ha verificado en esta fase.
    NotAnObstacle,
}

/// Parámetros de verificación y almacenes NSS disponibles al arrancar (ADR-0005).
#[derive(Clone, Copy)]
pub struct TrustAtStartup<'a> {
    /// Almacén de la CA local.
    pub store: &'a dyn LocalCaSlots,
    /// Rutas de perfiles NSS detectados.
    pub profiles: &'a [PathBuf],
    /// Interfaz de acceso a los almacenes de confianza.
    pub stores: &'a dyn TrustStores,
    /// La marca del canal de esta instalación.
    pub mark: ChannelMark,
}

/// Resultado del proceso de arranque de la aplicación.
#[derive(Debug)]
pub struct Startup {
    /// Mensajes informativos sobre el estado de la CA local.
    pub said: Vec<String>,
    /// Ventana seleccionada para abrir en el arranque.
    pub opening: Opening,
}

/// Tipo de ventana que debe abrirse tras evaluar la invocación.
#[derive(Debug)]
pub enum Opening {
    /// Abre la ventana principal para uso local o documento directo.
    TheMainWindow,
    /// Atiende el trámite de sede sin mostrar la ventana principal.
    TheSiteErrand(Attendance),
}

/// Atiende la invocación inicial gestionando la CA local y la ventana correspondiente.
pub fn attend_startup(
    site_launch: Option<&str>,
    trust: TrustAtStartup<'_>,
    codecs: &CodecTable,
    transport: ChannelTransport<'_>,
    window: Arc<dyn SiteWindow>,
    live: &LiveErrand,
) -> Startup {
    attend_startup_with_threshold(
        site_launch,
        trust,
        codecs,
        transport,
        window,
        live,
        WAITING_THRESHOLD,
    )
}

/// Atiende la invocación inicial permitiendo configurar el umbral de espera del navegador.
pub fn attend_startup_with_threshold(
    site_launch: Option<&str>,
    trust: TrustAtStartup<'_>,
    codecs: &CodecTable,
    transport: ChannelTransport<'_>,
    window: Arc<dyn SiteWindow>,
    live: &LiveErrand,
    threshold: Duration,
) -> Startup {
    let Some(url) = site_launch else {
        let (said, _local_ca) = refresh_the_local_ca(trust);
        return Startup {
            said,
            opening: Opening::TheMainWindow,
        };
    };

    let local_ca = local_ca_reach_for_the_site(trust.store);

    Startup {
        said: Vec::new(),
        opening: Opening::TheSiteErrand(attend_site_launch_with_threshold(
            url, codecs, transport, window, live, local_ca, threshold,
        )),
    }
}

/// Atiende una invocación de sede y gestiona la ventana asociada según el resultado.
pub fn attend_site_launch(
    url: &str,
    codecs: &CodecTable,
    transport: ChannelTransport<'_>,
    window: Arc<dyn SiteWindow>,
    live: &LiveErrand,
    local_ca: LocalCaReach,
) -> Attendance {
    attend_site_launch_with_threshold(
        url,
        codecs,
        transport,
        window,
        live,
        local_ca,
        WAITING_THRESHOLD,
    )
}

/// Atiende una invocación de sede permitiendo configurar el umbral de espera del navegador.
pub fn attend_site_launch_with_threshold(
    url: &str,
    codecs: &CodecTable,
    transport: ChannelTransport<'_>,
    window: Arc<dyn SiteWindow>,
    live: &LiveErrand,
    local_ca: LocalCaReach,
    threshold: Duration,
) -> Attendance {
    let mut attendance = site::attend_launch(url, codecs, transport, live);

    match &mut attendance {
        Attendance::Serving { channel, errand } => {
            live.keep_the_window(Arc::clone(&window));
            live.keep_the_backing_threshold(threshold);
            let the_browser_comes_through_the_local_channel =
                errand.arrival() == ArrivalMode::Awaited;
            match local_ca {
                LocalCaReach::Nowhere if the_browser_comes_through_the_local_channel => {
                    open(
                        live,
                        &*window,
                        SiteWindowContent::ADeadEnd(DeadEnd::NoLocalCa),
                    );
                    window.show();
                    channel.start();
                }
                LocalCaReach::Nowhere | LocalCaReach::NotAnObstacle => {
                    open(live, &*window, SiteWindowContent::TheErrand(&*errand));
                    if errand.arrival() == ArrivalMode::Awaited {
                        live.arm_backing_timeout(Arc::clone(&window), threshold);
                    }
                    channel.start();
                }
            }
        }
        Attendance::ChannelNotOpened(error) => {
            if live.current().is_none() {
                tell_the_channel_did_not_open(live, &*window, error);
            }
        }
        Attendance::RefusingInTheWindow(refusal) => {
            if live.current().is_none() {
                open(
                    live,
                    &*window,
                    SiteWindowContent::ADeadEnd(DeadEnd::RefusedWithoutChannel(refusal.clone())),
                );
                window.show();
            }
        }
        Attendance::RefusingOverTheChannel {
            channel, refusal, ..
        } => {
            let no_errand_in_flight = live.current().is_none();
            if no_errand_in_flight {
                open(
                    live,
                    &*window,
                    SiteWindowContent::ADeadEnd(DeadEnd::RefusedWithoutChannel(refusal.clone())),
                );
            }
            match channel.arrival_mode() {
                ArrivalMode::Awaited => {
                    if no_errand_in_flight {
                        live.arm_channel_refusal_wait(Arc::clone(&window), threshold);
                    }
                    channel.start();
                }
                ArrivalMode::Immediate => {
                    if no_errand_in_flight && refusal.untrusted_server().is_some() {
                        if let Some(delivery) = channel.take_delivery() {
                            live.hold_the_answer(delivery);
                        }
                    } else {
                        channel.start();
                    }
                    if no_errand_in_flight {
                        window.show();
                    }
                }
            }
        }
    }

    attendance
}

fn tell_the_channel_did_not_open(live: &LiveErrand, window: &dyn SiteWindow, error: &ChannelError) {
    open(
        live,
        window,
        SiteWindowContent::ADeadEnd(the_dead_end_of(error)),
    );
    if error.situation() == ChannelSituation::ServedByAnotherInstance {
        window.close();
    } else {
        window.show();
    }
}

fn the_dead_end_of(error: &ChannelError) -> DeadEnd {
    if let Some(refusal) = error.refusal() {
        return DeadEnd::RefusedWithoutChannel(refusal.clone());
    }
    match error.situation() {
        ChannelSituation::NoDrawnPortIsFree => DeadEnd::RefusedWithoutChannel(
            Refusal::new(SafCode::CannotOpenSocket, error.detail())
                .because(RefusalSituation::PortsTaken),
        ),
        _ => DeadEnd::ChannelNotOpened,
    }
}

/// Un arranque aplazado hasta que la persona descarta el aviso que lo precede.
pub type HeldLaunch = Box<dyn FnOnce() + Send>;

/// Enseña el aviso de un cliente web antiguo y retiene el arranque hasta descartarlo; sin aviso, arranca en el acto.
pub fn warn_before_launching(
    url: &str,
    window: Arc<dyn SiteWindow>,
    live: &LiveErrand,
    launch: HeldLaunch,
) {
    if !comes_from_an_old_web_client(url) {
        return launch();
    }
    open(live, &*window, SiteWindowContent::TheOldWebClientWarning);
    window.show();
    live.hold_back(Box::new(move || {
        window.hide();
        launch();
    }));
}

fn comes_from_an_old_web_client(url: &str) -> bool {
    AfirmaUrl::parse(url).is_ok_and(|url| warns_of_an_old_web_client(&url))
}

fn open(live: &LiveErrand, window: &dyn SiteWindow, content: SiteWindowContent<'_>) {
    live.note(content.moment());
    window.open(content);
}

impl SiteWindowContent<'_> {
    /// Devuelve el momento correspondiente para la ventana de sede.
    pub fn moment(&self) -> Moment {
        match self {
            Self::TheErrand(_) => Moment::Waiting,
            Self::ADeadEnd(DeadEnd::ChannelNotOpened) => {
                Moment::NoChannel(NoChannel::ChannelNotOpened)
            }
            Self::ADeadEnd(DeadEnd::NoLocalCa) => Moment::NoChannel(NoChannel::LocalCaMissing),
            Self::ADeadEnd(DeadEnd::RefusedWithoutChannel(refusal)) => {
                Moment::RefusedWithoutChannel(refusal.clone())
            }
            Self::TheOldWebClientWarning => Moment::OldWebClient,
        }
    }
}

/// Lee la CA local que sirve sin tocar ranuras ni almacenes: un trámite de sede no las refresca (ADR-0005).
fn local_ca_reach_for_the_site(store: &dyn LocalCaSlots) -> LocalCaReach {
    let days_left = store
        .serving()
        .ok()
        .flatten()
        .and_then(|ca| ca.days_left().ok());

    if blocks_the_site(days_left) {
        LocalCaReach::Nowhere
    } else {
        LocalCaReach::NotAnObstacle
    }
}

fn refresh_the_local_ca(trust: TrustAtStartup<'_>) -> (Vec<String>, LocalCaReach) {
    match trust::refresh_local_ca_trust(
        trust.store,
        trust.profiles,
        trust.stores,
        TrustMoment::Startup,
        trust.mark,
    ) {
        Ok(outcome) => {
            let reach = if outcome.nowhere() {
                LocalCaReach::Nowhere
            } else {
                LocalCaReach::NotAnObstacle
            };
            (
                trust::narrate_startup_outcome(outcome, trust.profiles),
                reach,
            )
        }
        Err(error) => (
            vec![format!(
                "rfirma: no se puede refrescar la CA local ({error}); el arranque sigue sin ella"
            )],
            LocalCaReach::NotAnObstacle,
        ),
    }
}

#[cfg(test)]
mod tests;
