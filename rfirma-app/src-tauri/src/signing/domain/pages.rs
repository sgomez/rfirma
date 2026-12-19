//! Las páginas del recuadro: `PageSet` como lo pide la persona, con la sintaxis de AutoFirma, y `ResolvedPages`, resueltas contra un documento sin recortar nada.

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// En qué páginas se estampa el recuadro, tal como las pidió la persona.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PageSet {
    /// Todas las páginas del documento, sean cuantas sean.
    All,
    /// Estas y ninguna más, 1-based, ordenadas y sin repetir.
    Only(BTreeSet<u32>),
    /// La sintaxis de páginas de AutoFirma tal como se escribió, con las negativas contadas desde el final.
    Relative(String),
}

impl PageSet {
    /// El conjunto de una sola página.
    pub fn only_page(page: u32) -> Self {
        Self::Only(BTreeSet::from([page]))
    }

    /// Un conjunto explícito, o `None` si venía vacío.
    pub fn only(pages: impl IntoIterator<Item = u32>) -> Option<Self> {
        let pages: BTreeSet<u32> = pages.into_iter().collect();
        (!pages.is_empty()).then_some(Self::Only(pages))
    }

    /// Lee la sintaxis de páginas de AutoFirma (`all`, `3`, `1-3`, `-1`, `-3--1`, `2--1`, separadas por comas).
    pub fn written(text: &str) -> Result<Self, UnreadablePages> {
        let text = text.trim();
        if text.eq_ignore_ascii_case(ALL_PAGES) {
            return Ok(Self::All);
        }
        spans_of(text).ok_or_else(|| UnreadablePages(text.to_owned()))?;
        Ok(Self::Relative(text.to_owned()))
    }

    /// Las páginas que nombra en un documento de `page_count`, o las que no tiene: nada se recorta.
    pub fn resolved(&self, page_count: u32) -> Result<ResolvedPages, OutOfDocument> {
        let out_of_document = |missing: Vec<String>| OutOfDocument {
            missing,
            page_count,
        };
        match self {
            Self::All if page_count == 0 => Err(out_of_document(Vec::new())),
            Self::All => Ok(ResolvedPages::All),
            Self::Only(pages) => {
                let missing: Vec<String> = pages
                    .iter()
                    .filter(|page| **page < 1 || **page > page_count)
                    .map(u32::to_string)
                    .collect();
                if !missing.is_empty() || pages.is_empty() {
                    return Err(out_of_document(missing));
                }
                Ok(ResolvedPages::Only(pages.clone()))
            }
            Self::Relative(text) => {
                let spans = spans_of(text).ok_or_else(|| out_of_document(vec![text.clone()]))?;
                let mut pages = BTreeSet::new();
                let mut missing = Vec::new();
                for (written, span) in spans {
                    match span.in_document(page_count) {
                        Some(range) => pages.extend(range),
                        None => missing.push(written.to_owned()),
                    }
                }
                if !missing.is_empty() {
                    return Err(out_of_document(missing));
                }
                Ok(ResolvedPages::Only(pages))
            }
        }
    }
}

impl<'de> Deserialize<'de> for PageSet {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        enum Stored {
            All,
            Only(BTreeSet<u32>),
            Relative(String),
        }

        Ok(match Stored::deserialize(deserializer)? {
            Stored::All => Self::All,
            Stored::Only(pages) => Self::Only(pages),
            Stored::Relative(text) => {
                spans_of(&text).ok_or_else(|| {
                    serde::de::Error::custom(UnreadablePages(text.clone()).to_string())
                })?;
                Self::Relative(text)
            }
        })
    }
}

/// Las páginas ya resueltas contra un documento, todas positivas: lo único que recibe el puente.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResolvedPages {
    /// Todas las páginas del documento.
    All,
    /// Estas y ninguna más, 1-based, ordenadas y sin repetir.
    Only(BTreeSet<u32>),
}

impl ResolvedPages {
    /// El conjunto de una sola página.
    pub fn only_page(page: u32) -> Self {
        Self::Only(BTreeSet::from([page]))
    }

    /// Cuántas páginas estampa en un documento de `page_count`.
    pub fn count_in(&self, page_count: u32) -> usize {
        match self {
            Self::All => page_count as usize,
            Self::Only(pages) => pages.len(),
        }
    }

    /// El literal de `signaturePages`.
    pub fn literal(&self) -> String {
        match self {
            Self::All => ALL_PAGES.to_owned(),
            Self::Only(pages) => pages
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(","),
        }
    }
}

/// El texto no está escrito en la sintaxis de páginas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadablePages(pub String);

impl fmt::Display for UnreadablePages {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "«{}» no es una lista de paginas como «1-3,-1»", self.0)
    }
}

impl std::error::Error for UnreadablePages {}

/// Una página contada desde el principio o, negativa, desde el final.
#[derive(Clone, Copy, Debug)]
enum PageNumber {
    FromStart(u32),
    FromEnd(u32),
}

impl PageNumber {
    fn in_document(self, page_count: u32) -> Option<u32> {
        match self {
            Self::FromStart(page) => (page <= page_count).then_some(page),
            Self::FromEnd(back) => (back <= page_count).then(|| page_count + 1 - back),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct PageSpan {
    first: PageNumber,
    last: PageNumber,
}

impl PageSpan {
    fn in_document(self, page_count: u32) -> Option<std::ops::RangeInclusive<u32>> {
        let first = self.first.in_document(page_count)?;
        let last = self.last.in_document(page_count)?;
        (first <= last).then_some(first..=last)
    }
}

fn spans_of(text: &str) -> Option<Vec<(&str, PageSpan)>> {
    text.split(',')
        .map(|item| {
            let item = item.trim();
            span_of(item).map(|span| (item, span))
        })
        .collect()
}

fn span_of(item: &str) -> Option<PageSpan> {
    let (first, rest) = number_at(item)?;
    if rest.is_empty() {
        return Some(PageSpan { first, last: first });
    }
    let (last, rest) = number_at(rest.strip_prefix('-')?)?;
    rest.is_empty().then_some(PageSpan { first, last })
}

fn number_at(text: &str) -> Option<(PageNumber, &str)> {
    let (from_end, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text),
    };
    let length = digits
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(digits.len());
    let page: u32 = digits[..length].parse().ok().filter(|page| *page > 0)?;
    let number = if from_end {
        PageNumber::FromEnd(page)
    } else {
        PageNumber::FromStart(page)
    };
    Some((number, &digits[length..]))
}

/// Literal con el que el puente nombra todas las páginas.
const ALL_PAGES: &str = "all";

/// El destino no existe en el documento.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutOfDocument {
    /// Las páginas o los rangos pedidos, tal como se escribieron, que el documento no tiene.
    pub missing: Vec<String>,
    /// Cuántas páginas tiene el documento de verdad.
    pub page_count: u32,
}

impl fmt::Display for OutOfDocument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.missing.is_empty() {
            return write!(
                f,
                "el conjunto de paginas no nombra ninguna pagina de un documento de {}",
                self.page_count
            );
        }
        write!(
            f,
            "el documento tiene {} paginas y el recuadro se colocaria en la {}",
            self.page_count,
            self.missing.join(", ")
        )
    }
}

impl std::error::Error for OutOfDocument {}

#[cfg(test)]
mod tests;
