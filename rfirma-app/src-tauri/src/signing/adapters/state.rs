//! `State`, el estado acumulado por la aplicación tal como se guarda entre sesiones (ADR-0010).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::desktop::domain::version_check::VersionCheck;
use crate::documents::domain::recents::Recents;
use crate::identity::domain::certificate::CertificateRef;
use crate::identity::domain::site_default::SiteDefaultCertificate;
use crate::signing::domain::{BoxSize, Spot, VisibleContent};

/// Estado acumulado por la aplicación entre ejecuciones (ADR-0010).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Bandeja de documentos recientes.
    pub recents: Recents<Spot>,
    /// Configuración global de firma visible recordada.
    pub visible_signature: Option<VisibleSignatureMemory>,
    /// Referencia al último certificado utilizado.
    pub certificate: Option<CertificateRef>,
    /// Certificado por defecto en las sedes, elegido por la persona.
    pub site_default_certificate: Option<SiteDefaultCertificate>,
    /// Última carpeta abierta fuera del sandbox (ADR-0011).
    pub last_open_folder: Option<PathBuf>,
    /// Última comprobación de versión realizada.
    pub version_check: Option<VersionCheck>,
}

/// Configuración global recordada para firma visible.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisibleSignatureMemory {
    /// El interruptor: si se estampa recuadro.
    pub enabled: bool,
    /// Si la rúbrica va dentro del recuadro.
    pub rubric: bool,
    /// El modelo y la frase de la última firma visible configurada.
    pub content: Option<VisibleContent>,
    /// El tamaño del recuadro, en espacio de usuario PDF.
    pub size: BoxSize,
}

impl State {
    /// Olvida la actividad acumulada conservando los datos exentos (ADR-0010).
    pub fn forget_everything(&mut self) {
        *self = Self {
            version_check: self.version_check.take(),
            site_default_certificate: self.site_default_certificate.take(),
            ..Self::default()
        };
    }

    /// Si no hay nada que recordar.
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

#[cfg(test)]
mod tests;
