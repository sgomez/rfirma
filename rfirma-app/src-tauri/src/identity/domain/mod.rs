//! Dominio de `identity`: reglas puras, sin nada del crate fuera de esta carpeta.

pub mod algorithm;
pub mod browsers;
pub mod certificate;
pub mod chain;
pub mod copies;
pub mod digest;
pub mod ecdsa;
pub mod error;
pub mod holder;
pub mod keyring;
pub mod listed;
pub mod protected_secret;
pub mod readers;
pub mod rsa;
pub mod secret;
pub mod seen_dnie;
pub mod site_default;
pub mod store;
