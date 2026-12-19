//! El `-config` de `sign`: las propiedades de la firma, leídas con las reglas de las `properties` de una sede, sin expandirlas.

use std::collections::BTreeMap;

use crate::signing::domain::PageSet;
use crate::site::domain::protocol::{
    pairs_of, visible_signature_of, without_the_launcher_keys, IfCancelled, SiteVisibleSignature,
};

const PAGES: &str = "signaturePages";
const PAGE: &str = "signaturePage";

/// Los parámetros de la firma que declara `-config`, o por qué no se aceptan.
pub fn parameters_of(config: Option<&str>) -> Result<BTreeMap<String, String>, String> {
    let Some(config) = config else {
        return Ok(BTreeMap::new());
    };
    let parameters: BTreeMap<String, String> =
        without_the_launcher_keys(pairs_of(&with_the_escaped_line_breaks_broken(config)))
            .into_iter()
            .collect();
    match visible_signature_of(&parameters) {
        Err(refusal) => Err(refusal.detail().to_owned()),
        Ok(SiteVisibleSignature::MarkedByThePerson(IfCancelled::Refuses)) => Err(
            "'visibleSignature=want' sin posición ni página pide marcar el área, \
             y la línea de órdenes no tiene ventana en la que marcarla"
                .to_owned(),
        ),
        Ok(_) => Ok(parameters),
    }
}

/// Las páginas del recuadro que escribió `-config`, o `None` si no declara ninguna.
pub fn pages_of(parameters: &BTreeMap<String, String>) -> Result<Option<PageSet>, String> {
    let Some(written) = parameters.get(PAGES).or_else(|| parameters.get(PAGE)) else {
        return Ok(None);
    };
    PageSet::written(written)
        .map(Some)
        .map_err(|unreadable| unreadable.to_string())
}

/// Los parámetros con las páginas del recuadro resueltas a positivas en el documento, que el puente ya no recorta.
pub fn with_the_pages_resolved(
    mut parameters: BTreeMap<String, String>,
    page_count: impl FnOnce() -> Result<u32, String>,
) -> Result<BTreeMap<String, String>, String> {
    let Some(written) = parameters
        .remove(PAGES)
        .or_else(|| parameters.get(PAGE).cloned())
    else {
        return Ok(parameters);
    };
    parameters.remove(PAGE);
    let pages = PageSet::written(&written).map_err(|unreadable| unreadable.to_string())?;
    let resolved = pages
        .resolved(page_count()?)
        .map_err(|out| out.to_string())?;
    parameters.insert(PAGES.to_owned(), resolved.literal());
    Ok(parameters)
}

/// El original parte `-config` por el `\n` literal que deja la consola, no por el salto de línea.
fn with_the_escaped_line_breaks_broken(config: &str) -> String {
    config.replace("\\n", "\n")
}

#[cfg(test)]
mod tests;
