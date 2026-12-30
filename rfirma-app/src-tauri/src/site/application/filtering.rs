//! Filtrado de certificados según los criterios solicitados por la sede.

use base64::Engine as _;

use crate::identity::domain::certificate::TokenCertificate;
use crate::identity::domain::error::TokenError;
use crate::identity::domain::store::StoreClass;
use crate::signing::domain::bridge::BridgeError;
use crate::site::domain::protocol::{SiteFilter, StoreScope};
use crate::site::ports::{FilterEngine, Neighbours};

/// Por qué el filtro de la sede no ha dejado un certificado.
#[derive(Debug)]
pub enum FilteringError {
    /// El token no ha dejado listar, o el certificado elegido ya no está.
    Token(TokenError),
    /// El motor de filtros no ha contestado.
    Engine(BridgeError),
    /// El motor de filtros ha devuelto un índice que no existe.
    EngineOutOfRange(usize),
    /// La sede excluye el certificado elegido.
    ExcludedByTheSite(String),
    /// La sede acota a una biblioteca PKCS#11 que no es ningún módulo que rFirma haya descubierto.
    ModuleNotDiscovered(String),
}

impl From<TokenError> for FilteringError {
    fn from(error: TokenError) -> Self {
        Self::Token(error)
    }
}

impl From<BridgeError> for FilteringError {
    fn from(error: BridgeError) -> Self {
        Self::Engine(error)
    }
}

/// Caso de uso: obtiene los certificados de los almacenes aceptados por la sede.
pub fn listing_the_site_accepts<E: FilterEngine>(
    engine: &E,
    certificates: &dyn Neighbours,
    filter: &SiteFilter,
) -> Result<Vec<TokenCertificate>, FilteringError> {
    let ours = certificates.listed()?;
    keep_what_the_site_accepts(engine, filter, ours, certificates)
}

/// Aplica el filtro de la sede a una lista de certificados ya filtrada localmente.
pub fn keep_what_the_site_accepts<E: FilterEngine>(
    engine: &E,
    filter: &SiteFilter,
    certificates: Vec<TokenCertificate>,
    directory: &dyn Neighbours,
) -> Result<Vec<TokenCertificate>, FilteringError> {
    let certificates = within_the_scope(filter, certificates, directory)?;
    let accepted = accepted_indexes(engine, filter, &certificates)?;

    Ok(certificates
        .into_iter()
        .enumerate()
        .filter(|(index, _)| accepted.contains(index))
        .map(|(_, certificate)| certificate)
        .collect())
}

/// Caso de uso: comprueba que el certificado seleccionado sigue siendo aceptado por la sede.
pub fn usable_certificate_for_the_site<'a, E: FilterEngine>(
    engine: &E,
    filter: &SiteFilter,
    certificates: &'a [TokenCertificate],
    handle: &str,
    directory: &dyn Neighbours,
) -> Result<&'a TokenCertificate, FilteringError> {
    let chosen = directory.usable(certificates, handle)?;

    let only_this_one = within_the_scope(filter, vec![chosen.clone()], directory)?;
    if only_this_one.is_empty() || accepted_indexes(engine, filter, &only_this_one)?.is_empty() {
        return Err(FilteringError::ExcludedByTheSite(
            chosen.reference().label().to_owned(),
        ));
    }

    Ok(chosen)
}

/// Los certificados de los almacenes a los que acota la sede; el módulo tiene que ser uno ya descubierto (ADR-0022).
pub(super) fn within_the_scope(
    filter: &SiteFilter,
    certificates: Vec<TokenCertificate>,
    directory: &dyn Neighbours,
) -> Result<Vec<TokenCertificate>, FilteringError> {
    match filter.scope() {
        StoreScope::Everywhere => Ok(certificates),
        StoreScope::Nss => Ok(certificates
            .into_iter()
            .filter(|certificate| certificate.reference().store().class() != StoreClass::Card)
            .collect()),
        StoreScope::Macos => Ok(certificates
            .into_iter()
            .filter(|certificate| certificate.reference().store().class() == StoreClass::Macos)
            .collect()),
        StoreScope::Module(named) => {
            let module = directory
                .discovered_module(named)
                .ok_or_else(|| FilteringError::ModuleNotDiscovered(named.clone()))?;
            Ok(certificates
                .into_iter()
                .filter(|certificate| certificate.is_served_by(&module))
                .collect())
        }
    }
}

fn accepted_indexes<E: FilterEngine>(
    engine: &E,
    filter: &SiteFilter,
    certificates: &[TokenCertificate],
) -> Result<Vec<usize>, FilteringError> {
    let accepted = engine.select(&filter.as_java_properties(), &to_der_payload(certificates))?;

    if let Some(out_of_range) = accepted.iter().find(|index| **index >= certificates.len()) {
        return Err(FilteringError::EngineOutOfRange(*out_of_range));
    }
    Ok(accepted)
}

fn to_der_payload(certificates: &[TokenCertificate]) -> String {
    certificates
        .iter()
        .map(|certificate| base64::engine::general_purpose::STANDARD.encode(certificate.der()))
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests;
