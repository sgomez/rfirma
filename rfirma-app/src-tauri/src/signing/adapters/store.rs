//! Soporte en disco de las dos memorias con escritura atómica y versión de formato (ADR-0010).

use std::fs;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::desktop::adapters::owner_file::OwnerFile;
use crate::memory_error::{MemoryError, Situation};

/// Versión del formato de los ficheros de memoria.
pub const FORMAT_VERSION: u64 = 1;

const VERSION_KEY: &str = "version";

/// Causa por la que se apartó lo que había guardado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Damage {
    /// El fichero no es JSON o no coincide con la estructura esperada.
    Unparsable(String),
    /// Versión declarada desconocida o ausente.
    UnknownVersion(Option<u64>),
}

/// Registro de contenido corrupto o desconocido que hubo que apartar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovery {
    backup: Option<PathBuf>,
    damage: Damage,
}

impl Recovery {
    /// Ruta del fichero de respaldo si pudo apartarse (ADR-0010).
    pub fn backup(&self) -> Option<&Path> {
        self.backup.as_deref()
    }

    /// Causa del descarte.
    pub fn damage(&self) -> &Damage {
        &self.damage
    }
}

/// Contenido leído junto con el eventual aviso de recuperación.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded<T> {
    value: T,
    recovery: Option<Recovery>,
}

impl<T> Loaded<T> {
    /// Referencia al valor cargado o por omisión.
    pub fn value(&self) -> &T {
        &self.value
    }

    /// Consume el envoltorio y devuelve el valor.
    pub fn into_value(self) -> T {
        self.value
    }

    /// Aviso de recuperación si el contenido previo tuvo que apartarse.
    pub fn recovery(&self) -> Option<&Recovery> {
        self.recovery.as_ref()
    }
}

/// Fichero JSON versionado con escritura atómica para un tipo `T` (ADR-0010).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonFile<T> {
    file: OwnerFile,
    kind: PhantomData<fn() -> T>,
}

impl<T> JsonFile<T> {
    /// Crea una referencia al fichero en la ruta indicada.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            file: OwnerFile::at(path),
            kind: PhantomData,
        }
    }

    /// Ruta al fichero en disco.
    pub fn path(&self) -> &Path {
        self.file.path()
    }

    /// Elimina el fichero en disco si existe (ADR-0010).
    pub fn erase(&self) -> Result<(), MemoryError> {
        self.file.erase().map_err(|error| self.unwritable(&error))
    }

    fn unwritable(&self, error: &std::io::Error) -> MemoryError {
        MemoryError::about(Situation::Unwritable, self.path(), error)
    }
}

impl<T: DeserializeOwned + Default> JsonFile<T> {
    /// Carga el valor guardado o devuelve el valor por omisión si no existe o fue descartado.
    pub fn load(&self) -> Result<Loaded<T>, MemoryError> {
        self.load_or_else(T::default)
    }
}

impl<T: DeserializeOwned> JsonFile<T> {
    /// Carga el valor guardado o devuelve el de `fallback` si no existe o fue descartado.
    pub fn load_or_else(&self, fallback: impl FnOnce() -> T) -> Result<Loaded<T>, MemoryError> {
        let read = self
            .file
            .read()
            .map_err(|error| MemoryError::about(Situation::Unreadable, self.path(), &error))?;
        let Some(bytes) = read else {
            return Ok(Loaded {
                value: fallback(),
                recovery: None,
            });
        };

        match self.interpret(&bytes) {
            Ok(value) => Ok(Loaded {
                value,
                recovery: None,
            }),
            Err(damage) => Ok(Loaded {
                value: fallback(),
                recovery: Some(self.set_aside(damage)),
            }),
        }
    }

    fn interpret(&self, bytes: &[u8]) -> Result<T, Damage> {
        let document: Value =
            serde_json::from_slice(bytes).map_err(|error| Damage::Unparsable(error.to_string()))?;
        let declared = document.get(VERSION_KEY).and_then(Value::as_u64);
        if declared != Some(FORMAT_VERSION) {
            return Err(Damage::UnknownVersion(declared));
        }
        serde_json::from_value(document).map_err(|error| Damage::Unparsable(error.to_string()))
    }

    fn set_aside(&self, damage: Damage) -> Recovery {
        let candidate = self.file.beside(".bak");
        let backup = fs::rename(self.path(), &candidate).ok().map(|()| candidate);
        Recovery { backup, damage }
    }
}

impl<T: Serialize> JsonFile<T> {
    /// Escribe atómicamente el valor serializado en disco (ADR-0010).
    pub fn save(&self, value: &T) -> Result<(), MemoryError> {
        let document = self.versioned(value)?;
        self.file
            .replace(&document)
            .map_err(|error| self.unwritable(&error))
    }

    fn versioned(&self, value: &T) -> Result<Vec<u8>, MemoryError> {
        let unwritable = |detail: String| {
            MemoryError::new(
                Situation::Unwritable,
                format!("{}: {detail}", self.path().display()),
            )
        };
        let serialized =
            serde_json::to_value(value).map_err(|error| unwritable(error.to_string()))?;
        let Value::Object(mut fields) = serialized else {
            return Err(unwritable("lo guardado no es un objeto JSON".to_owned()));
        };
        fields.insert(VERSION_KEY.to_owned(), Value::from(FORMAT_VERSION));
        let mut bytes = serde_json::to_vec_pretty(&Value::Object(fields))
            .map_err(|error| unwritable(error.to_string()))?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

impl<T: DeserializeOwned + Default + Serialize> JsonFile<T> {
    fn turn_to_write(&self) -> Result<Option<fs::File>, MemoryError> {
        self.file
            .turn_to_write()
            .map_err(|error| self.unwritable(&error))
    }

    /// Relee de disco, aplica `touch` a lo leído y guarda el resultado (ADR-0010).
    pub fn update(&self, touch: impl FnOnce(&mut T)) -> Result<(), MemoryError> {
        let _turn = self.turn_to_write()?;
        let mut value = self.load()?.into_value();
        touch(&mut value);
        self.save(&value)
    }

    /// Deja solo lo que `keep` conserva de lo leído, y borra el fichero si no queda nada.
    pub fn reduce(&self, keep: impl FnOnce(&mut T)) -> Result<(), MemoryError>
    where
        T: PartialEq,
    {
        let _turn = self.turn_to_write()?;
        let mut value = self.load().map(Loaded::into_value).unwrap_or_default();
        keep(&mut value);
        if value == T::default() {
            return self.erase();
        }
        self.save(&value)
    }
}

#[cfg(test)]
mod tests;
