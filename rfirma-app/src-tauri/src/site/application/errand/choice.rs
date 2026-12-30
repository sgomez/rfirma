//! Lo que la persona elige al consentir: el certificado y la casilla de usarlo por defecto en las sedes; no decide si la sede lo admite.

use crate::identity::domain::certificate::TokenCertificate;
use crate::site::application::filtering::{usable_certificate_for_the_site, within_the_scope};
use crate::site::domain::protocol::SiteFilter;
use crate::site::ports::{FilterEngine, Neighbours, PolicyEngine};

use super::state::PendingSignature;
use super::{ErrandDesk, LiveErrand};

/// El certificado elegido y la casilla de la ventana, o ninguna si la ventana no la manda.
#[derive(Clone, Copy, Debug)]
pub struct Choice<'a> {
    pub(super) certificate: &'a str,
    pub(super) use_by_default: Option<bool>,
}

impl<'a> Choice<'a> {
    /// La elección del certificado tras el asa, sin casilla.
    pub fn of(certificate: &'a str) -> Self {
        Self {
            certificate,
            use_by_default: None,
        }
    }

    /// La misma elección, con la casilla tal como la manda la ventana.
    pub fn with_the_box(self, use_by_default: Option<bool>) -> Self {
        Self {
            use_by_default,
            ..self
        }
    }

    /// Guarda la casilla: marcada pone el elegido por defecto, y sin marcar lo quita solo si ya lo era.
    pub(super) fn save_the_box(
        self,
        filter: &SiteFilter,
        found: &[TokenCertificate],
        chosen: &TokenCertificate,
        certificates: &dyn Neighbours,
    ) {
        match self.use_by_default {
            Some(true) => certificates.save_site_default(Some(chosen.reference())),
            Some(false) if arrived_as_the_default(filter, found, chosen, certificates) => {
                certificates.save_site_default(None);
            }
            _ => {}
        }
    }

    fn has_a_box_to_save(self, certificates: &dyn Neighbours) -> bool {
        match self.use_by_default {
            Some(true) => true,
            Some(false) => certificates.site_default().is_some(),
            None => false,
        }
    }
}

/// Si la fila del elegido llegó señalada: alguna de sus copias en los almacenes que admite la sede es la guardada.
fn arrived_as_the_default(
    filter: &SiteFilter,
    found: &[TokenCertificate],
    chosen: &TokenCertificate,
    certificates: &dyn Neighbours,
) -> bool {
    certificates.site_default().is_some_and(|saved| {
        within_the_scope(filter, found.to_vec(), certificates)
            .unwrap_or_default()
            .iter()
            .any(|copy| copy.is_a_copy_of(chosen) && saved.is_the_same_as(copy.reference()))
    })
}

/// Lo que deja la elección de una firma ya empezada: la casilla guardada y, con `sticky`, el certificado fijado en la sesión.
pub(super) fn chosen_for_the_signature<E: FilterEngine, P: PolicyEngine>(
    desk: &ErrandDesk<'_, E, P>,
    pending: &PendingSignature,
    choice: Choice<'_>,
    live: &LiveErrand,
) {
    if !pending.sticky && !choice.has_a_box_to_save(desk.neighbours) {
        return;
    }
    let Ok(found) = desk.neighbours.listed() else {
        return;
    };
    if let Ok(chosen) = usable_certificate_for_the_site(
        desk.engine,
        &pending.filter,
        &found,
        choice.certificate,
        desk.neighbours,
    ) {
        choice.save_the_box(&pending.filter, &found, chosen, desk.neighbours);
        if pending.sticky {
            live.stick(chosen.reference());
        }
    }
}
