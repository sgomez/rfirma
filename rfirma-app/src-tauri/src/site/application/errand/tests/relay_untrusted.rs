//! Pruebas del servidor intermedio cuyos servlets presentan un certificado TLS que el sistema no reconoce.

use std::sync::Arc;
use std::time::Duration;

use super::support_window::AWindow;
use crate::site::application::errand::*;
use crate::site::application::site::{Attendance, CodecTable};
use crate::site::application::startup::{
    attend_site_launch_with_threshold, LocalCaReach, SiteWindow,
};
use crate::site::domain::channel::{
    ChannelDuty, ChannelError, ChannelLocation, Delivery, OpenChannel, Shutdown,
};
use crate::site::domain::protocol::{Refusal, SafCode, WireAnswer};

const A_RELAY_LAUNCH: &str = "afirma://sign?id=TX1&fileid=FID1&rtservlet=https://relay.example/retrieve&key=12345678&stservlet=https://relay.example/store";

fn a_codec_table() -> CodecTable {
    CodecTable {
        v4: Arc::new(crate::site::adapters::codec::V4Codec),
        v3: Arc::new(crate::site::adapters::codec_v3::V3Codec),
        v1: Arc::new(|version| {
            Arc::new(crate::site::adapters::codec_v1::V1Codec::new(version)) as NegotiatedCodec
        }),
        relay: Arc::new(|key, version| {
            Arc::new(crate::site::adapters::codec_relay::RelayCodec::new(
                key, version,
            )) as NegotiatedCodec
        }),
    }
}

/// Un servidor intermedio cuyo `rtservlet` no se reconoce y cuyo `stservlet` apunta en la ventana lo que sube.
fn an_untrusted_relay(
    window: &Arc<AWindow>,
) -> impl Fn(&ChannelLocation, ChannelDuty) -> Result<OpenChannel, ChannelError> {
    let window = Arc::clone(window);
    move |_: &ChannelLocation, duty: ChannelDuty| match duty {
        ChannelDuty::Serve(_) => Err(ChannelError::refused_at(
            Refusal::untrusted_service(
                SafCode::RecoveringData,
                "relay.example",
                "el certificado del servidor relay.example no es de confianza",
            ),
            "https://relay.example/store",
            "TX1",
        )),
        ChannelDuty::Refuse(answer) => {
            assert_eq!(answer, WireAnswer::refused(SafCode::RecoveringData));
            let window = Arc::clone(&window);
            Ok(OpenChannel::with_delivery(
                0,
                Shutdown::of(|| {}),
                Delivery::of(move || window.note("subida")),
            ))
        }
    }
}

#[test]
fn a_relay_whose_servlet_is_untrusted_is_shown_and_uploads_saf_16_only_once_its_window_closes() {
    let window = Arc::new(AWindow::default());
    let live = LiveErrand::default();

    let attendance = attend_site_launch_with_threshold(
        A_RELAY_LAUNCH,
        &a_codec_table(),
        &an_untrusted_relay(&window),
        Arc::clone(&window) as Arc<dyn SiteWindow>,
        &live,
        LocalCaReach::NotAnObstacle,
        Duration::from_millis(200),
    );

    assert!(
        matches!(attendance, Attendance::RefusingOverTheChannel { .. }),
        "{attendance:?}"
    );
    assert_eq!(window.asked(), ["abierta", "enseñada"]);
    assert!(live.holds_an_answer());

    assert_eq!(answer_before_closing(&live), WindowAfterClosing::Closes);
    assert_eq!(window.asked(), ["abierta", "enseñada", "subida"]);
    assert!(!live.holds_an_answer());
}
