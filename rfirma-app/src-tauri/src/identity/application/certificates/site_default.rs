//! El certificado por defecto en las sedes, leído para la ventana principal: si hay uno guardado y si ahora mismo se encuentra (ADR-0010).

use super::{holders_only, listed_as};
use crate::identity::application::readers::{last_listing_or_a_new_one, CardListing};
use crate::identity::domain::certificate::{CertificateRef, ListedCertificate, TokenCertificate};
use crate::identity::domain::copies::{copies_of_each_certificate, ChosenCopy};

/// Lo que hay guardado como certificado por defecto en las sedes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SiteDefault {
    /// Nadie ha puesto ninguno.
    Unset,
    /// El guardado, tal y como está en un almacén, con el asa de su fila si la tiene.
    Found(Box<ListedCertificate>),
    /// Hay uno guardado y no está en ningún almacén: puede ser una tarjeta fuera del lector.
    NotFound,
}

/// El certificado por defecto en las sedes, buscado en el último listado o, si no hubo ninguno, en los almacenes.
pub fn site_default_in(listing: &CardListing<'_>) -> SiteDefault {
    let Some(saved) = listing.memory.site_default_certificate() else {
        return SiteDefault::Unset;
    };
    let found =
        last_listing_or_a_new_one(listing.token, &listing.stores, listing.last).unwrap_or_default();
    copies_of_each_certificate(holders_only(found))
        .into_iter()
        .find(|copies| {
            copies
                .iter()
                .any(|copy| saved.is_the_same_as(copy.reference()))
        })
        .map_or(SiteDefault::NotFound, |copies| {
            SiteDefault::Found(Box::new(row_behind(copies, listing)))
        })
}

/// La fila de esas copias, con el asa que ya tuviera una de ellas en el listado.
fn row_behind(copies: Vec<TokenCertificate>, listing: &CardListing<'_>) -> ListedCertificate {
    let references: Vec<CertificateRef> =
        copies.iter().map(|copy| copy.reference().clone()).collect();
    let chosen = ChosenCopy::among(
        copies,
        |reference| reference.class_under(listing.installed_dir),
        listing.memory.remembered_certificate().as_ref(),
    );
    let reference = chosen.certificate.reference().clone();
    let id = listing
        .listed
        .last_where(|listed| references.contains(listed))
        .unwrap_or_else(|| listing.listed.mint(reference.clone()));
    let mut row = listed_as(chosen, id);
    row.installed = row.installed
        || listing
            .token
            .installed_in_the_system(listing.installed_dir, &reference);
    row
}
