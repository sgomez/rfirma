//! El `target` con el que una contrafirma cruza al firmador: resuelto para el puente y, para rades, el que declaró la sede.

use crate::signing::domain::bridge::Format;
use crate::site::domain::protocol::CounterTarget;

/// El declarado si firma rades, que rechaza el que no conoce; si no, el resuelto.
pub fn crossing_target(format: Format, resolved: CounterTarget, declared: Option<&str>) -> String {
    declared
        .filter(|_| format.signed_with_rades())
        .unwrap_or_else(|| resolved.name())
        .to_owned()
}
