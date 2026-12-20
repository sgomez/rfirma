//! El cierre del trámite cuando una orden de su ventana entra en pánico.

use super::outcome::SiteOutcome;
use super::replies;
use super::state::LiveErrand;
use crate::site::application::session::{ErrandPhase, SiteRefusal};
use crate::site::domain::protocol::{
    asks_for_a_local_batch, verb_asked_in, AfirmaUrl, BATCH, LOAD, SAVE, SELECT_CERTIFICATE,
};

/// Una orden entró en pánico: el trámite vivo se cierra con el código de su fase, o con el rechazo que ya enseñaba.
pub fn broke_down(live: &LiveErrand) -> Option<SiteOutcome> {
    let phase = match live.the_phase() {
        Some(phase) => phase,
        None => {
            live.current()?;
            Ok(the_phase_asked_in(&live.the_request()?))
        }
    };
    let outcome = match phase {
        Ok(phase) => SiteOutcome::Refused(SiteRefusal::BrokeDown(phase)),
        Err(shown) => SiteOutcome::RefusedByTheProtocol(shown),
    };
    Some(replies::over(live, outcome))
}

fn the_phase_asked_in(url: &AfirmaUrl) -> ErrandPhase {
    match verb_asked_in(url).as_str() {
        SELECT_CERTIFICATE => ErrandPhase::Identification,
        BATCH if asks_for_a_local_batch(url) => ErrandPhase::LocalBatch,
        BATCH => ErrandPhase::Batch,
        SAVE => ErrandPhase::Saving,
        LOAD => ErrandPhase::Loading,
        _ => ErrandPhase::Signature,
    }
}
