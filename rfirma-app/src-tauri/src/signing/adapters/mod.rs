//! Adaptadores de `signing`: todo lo que toca el mundo, incluidas las órdenes y las vistas de Tauri.

pub mod engines;
pub mod failures;
pub mod ffi;
pub mod files;
pub mod gtk_prompter;
pub mod isolate;
pub mod memory;
pub mod orders;
pub mod prompted_secret;
pub mod state;
pub mod store;
pub mod tauri;
pub mod tauri_mass_signing;
#[cfg(feature = "rades")]
pub mod tsa;
pub mod views;
pub mod views_mass_signing;
