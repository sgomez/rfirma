//! Quién es el titular de un certificado, leído de su nombre distinguido (RFC 4514): `StampedHolder`, lo que estampa el recuadro, y `PromptedHolder`, el que nombra el diálogo del secreto.

use x509_cert::der::Decode;
use x509_cert::Certificate;

use crate::identity::domain::certificate::TokenCertificate;

/// Pares atributo=valor de un nombre distinguido respetando comas escapadas (RFC 4514).
fn attribute_pairs(distinguished_name: &str) -> Vec<String> {
    let mut pairs = Vec::new();
    let mut start = 0;
    let bytes = distinguished_name.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b',' && !comma_is_escaped(bytes, index) {
            pairs.push(unescape(&distinguished_name[start..index]));
            start = index + 1;
        }
    }
    pairs.push(unescape(&distinguished_name[start..]));
    pairs
}

/// Comprueba si la coma en `index` está precedida por un número impar de barras invertidas.
fn comma_is_escaped(bytes: &[u8], index: usize) -> bool {
    let mut backslashes = 0;
    while index > backslashes && bytes[index - 1 - backslashes] == b'\\' {
        backslashes += 1;
    }
    backslashes % 2 == 1
}

/// Desescapa caracteres según RFC 4514.
fn unescape(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            if let Some(escaped) = chars.next() {
                result.push(escaped);
                continue;
            }
        }
        result.push(character);
    }
    result
}

/// Extrae el valor de un atributo de un nombre distinguido.
pub fn attribute(name: &str, distinguished_name: &str) -> String {
    attribute_pairs(distinguished_name)
        .into_iter()
        .find_map(|part| part.trim().strip_prefix(name).map(str::to_owned))
        .unwrap_or_default()
}

/// Extrae el nombre común (CN) y número de serie del subject del certificado.
pub fn holder_of(subject: Option<&str>) -> (String, String) {
    let subject = subject.unwrap_or_default();
    (
        attribute("CN=", subject),
        attribute("SERIALNUMBER=", subject),
    )
}

/// Nombre de pila y primer apellido del titular, de los RDN `GN` (2.5.4.42) y
/// `SN` (2.5.4.4) de los certificados de persona física. Vacíos si el
/// certificado no los lleva —sello, representante o seudónimo—, y entonces
/// quien pinta el botón cae al `CN` entero.
pub fn given_name_and_surname(subject: Option<&str>) -> (String, String) {
    let subject = subject.unwrap_or_default();
    (
        first_non_empty(subject, &["GN=", "givenName="]),
        first_non_empty(subject, &["SN=", "surname="]),
    )
}

/// El primer valor no vacío de `prefixes`, probados en orden.
fn first_non_empty(subject: &str, prefixes: &[&str]) -> String {
    prefixes
        .iter()
        .map(|prefix| attribute(prefix, subject))
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

/// Datos del titular a estampar en la firma visible.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StampedHolder {
    /// El `CN` del subject, entero.
    pub common_name: String,
    /// La autoridad emisora, la misma que enseña el desplegable.
    pub issuer: String,
    /// Si el certificado es de seudónimo.
    pub pseudonym: bool,
}

/// Lo que el recuadro estampa de un certificado, leído del DER.
pub fn stamped_holder_of(certificate: &TokenCertificate) -> StampedHolder {
    let subject = certificate.subject();
    StampedHolder {
        common_name: attribute("CN=", subject.as_deref().unwrap_or_default()),
        issuer: common_name_of(certificate.issuer().as_deref()),
        pseudonym: is_pseudonym(subject.as_deref()),
    }
}

/// Comprueba si el certificado es de seudónimo según el RDN 2.5.4.65.
pub fn is_pseudonym(subject: Option<&str>) -> bool {
    const PSEUDONYM: [&str; 3] = ["2.5.4.65=", "OID.2.5.4.65=", "PSEUDONYM="];
    attribute_pairs(subject.unwrap_or_default())
        .iter()
        .any(|pair| {
            let pair = pair.trim().to_ascii_uppercase();
            PSEUDONYM.iter().any(|name| pair.starts_with(name))
        })
}

/// El `organizationIdentifier` (RDN 2.5.4.97) del subject, o nada si el certificado no lo lleva.
pub fn organization_identifier_of(subject: Option<&str>) -> Option<String> {
    const ORGANIZATION_IDENTIFIER: [&str; 3] =
        ["2.5.4.97=", "OID.2.5.4.97=", "organizationIdentifier="];
    let value = first_non_empty(subject.unwrap_or_default(), &ORGANIZATION_IDENTIFIER);
    (!value.is_empty()).then_some(value)
}

/// En calidad de qué firma el titular de un certificado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capacity {
    /// A título personal, también con seudónimo.
    Personal,
    /// En nombre de la entidad que representa.
    Representative,
    /// Como la propia entidad, sin persona física detrás.
    EntitySeal,
}

/// La capacidad del certificado, la única que leen la ventana y `-certtui`.
pub fn capacity_of(certificate: &TokenCertificate) -> Capacity {
    let subject = certificate.subject();
    let (_, id_number) = holder_of(subject.as_deref());
    let (given_name, surname) = given_name_and_surname(subject.as_deref());
    let organization_identifier = certificate.organization_identifier();
    let organization_identifier = organization_identifier.as_deref();
    if is_representative(organization_identifier, &given_name, &surname)
        && certificate.organization_name().is_some()
    {
        Capacity::Representative
    } else if is_entity_seal(organization_identifier, &given_name, &surname, &id_number) {
        Capacity::EntitySeal
    } else {
        Capacity::Personal
    }
}

fn is_representative(
    organization_identifier: Option<&str>,
    given_name: &str,
    surname: &str,
) -> bool {
    organization_identifier.is_some() && (!given_name.is_empty() || !surname.is_empty())
}

fn is_entity_seal(
    organization_identifier: Option<&str>,
    given_name: &str,
    surname: &str,
    id_number: &str,
) -> bool {
    organization_identifier.is_some()
        && given_name.is_empty()
        && surname.is_empty()
        && !id_number.is_empty()
}

/// El identificador sin su prefijo semántico de ETSI EN 319 412-1 (`IDCES-`, `VATES-`).
pub fn without_semantics_prefix(identifier: &str) -> &str {
    let prefix = identifier.as_bytes().get(..6);
    match prefix {
        Some([a, b, c, d, e, b'-']) if [a, b, c, d, e].iter().all(|x| x.is_ascii_uppercase()) => {
            &identifier[6..]
        }
        _ => identifier,
    }
}

/// El titular tal y como lo nombra el diálogo del secreto: quién es y con qué número.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptedHolder {
    /// El `CN` del subject, entero.
    pub name: String,
    /// El `SERIALNUMBER` del subject sin su prefijo semántico, vacío si el certificado no lo lleva.
    pub id_number: String,
}

/// El titular leído del DER del firmante, o nada si el DER no se deja leer o no da nombre.
pub fn prompted_holder_of(der: &[u8]) -> Option<PromptedHolder> {
    let subject = Certificate::from_der(der)
        .ok()?
        .tbs_certificate()
        .subject()
        .to_string();
    let (name, id_number) = holder_of(Some(&subject));
    if name.is_empty() {
        return None;
    }
    let id_number = without_semantics_prefix(&id_number).to_owned();
    Some(PromptedHolder { name, id_number })
}

/// Extrae el nombre común de un nombre distinguido, sea de emisor o de titular.
pub fn common_name_of(name: Option<&str>) -> String {
    let name = name.unwrap_or_default().trim();
    let common_name = attribute("CN=", name);
    if !common_name.is_empty() {
        return common_name;
    }
    let organisation = attribute("O=", name);
    if !organisation.is_empty() {
        return organisation;
    }
    name.to_owned()
}

#[cfg(test)]
mod tests;
