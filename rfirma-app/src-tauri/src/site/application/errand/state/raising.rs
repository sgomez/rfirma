//! Traer delante la ventana que espera a la persona porque la sede vuelve a llamar, sin volver a enseñarla (ADR-0020).

use std::time::{Duration, Instant};

use super::LiveErrand;

/// Lo mínimo que pasa entre dos veces que se trae la ventana delante.
const RAISE_INTERVAL: Duration = Duration::from_secs(30);

pub(super) struct Raising {
    interval: Duration,
    last: Option<Instant>,
    consented: bool,
    dialogs_in_front: usize,
}

impl Default for Raising {
    fn default() -> Self {
        Self {
            interval: RAISE_INTERVAL,
            last: None,
            consented: false,
            dialogs_in_front: 0,
        }
    }
}

impl Raising {
    fn is_allowed(&self) -> bool {
        !self.consented
            && self.dialogs_in_front == 0
            && self.last.is_none_or(|last| last.elapsed() >= self.interval)
    }
}

/// Un diálogo de guardar o de abrir delante de la ventana, hasta que se suelta.
pub(in crate::site::application::errand) struct DialogInFront<'a>(&'a LiveErrand);

impl Drop for DialogInFront<'_> {
    fn drop(&mut self) {
        crate::lock(&self.0.raising).dialogs_in_front -= 1;
    }
}

impl LiveErrand {
    /// Un trámite con otro plazo entre dos veces que se trae la ventana delante.
    pub fn raising_at_most_every(interval: Duration) -> Self {
        let live = Self::default();
        crate::lock(&live.raising).interval = interval;
        live
    }

    /// La sede ha vuelto a llamar con la operación en vuelo: trae la ventana delante si espera a la persona.
    pub fn the_site_calls_again(&self) {
        // El candado sigue tomado al traerla: consentir espera a que acabe, y el PIN sale después.
        let mut raising = crate::lock(&self.raising);
        if !raising.is_allowed() || !self.asks_the_person() {
            return;
        }
        if let Some(window) = self.the_window() {
            window.raise();
            raising.last = Some(Instant::now());
        }
    }

    /// El paso que acaba de registrarse vuelve a esperar a la persona.
    pub(in crate::site::application::errand) fn wait_for_the_person(&self) {
        crate::lock(&self.raising).consented = false;
    }

    /// La persona ha consentido: desde aquí nada le quita el foco al PIN.
    pub(in crate::site::application::errand) fn the_person_consents(&self) {
        let mut raising = crate::lock(&self.raising);
        if self.the_area_to_mark().is_none() {
            raising.consented = true;
        }
    }

    /// Se abre un diálogo de guardar o de abrir, que la ventana no debe tapar.
    pub(in crate::site::application::errand) fn a_dialog_opens(&self) -> DialogInFront<'_> {
        crate::lock(&self.raising).dialogs_in_front += 1;
        DialogInFront(self)
    }
}
