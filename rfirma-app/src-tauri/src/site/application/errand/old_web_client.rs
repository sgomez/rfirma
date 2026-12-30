//! El aviso del cliente web antiguo: al descartarlo sigue el arranque que retenía; no decide cuándo se enseña.

use super::{LiveErrand, Moment};

/// La persona descarta el aviso del cliente web antiguo, y el arranque que retenía sigue; `true` si lo había.
pub fn dismiss_the_warning(live: &LiveErrand) -> bool {
    let Some(launch) = live.take_the_held_launch() else {
        return false;
    };
    live.note(Moment::Waiting);
    launch();
    true
}
