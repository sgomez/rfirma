//! Adaptadores de la ronda de firmas: Drive y la autorización de Google por HTTP, la vuelta del navegador, el llavero, la consulta periódica, el puente que juzga las versiones, las órdenes de la ventana y sus vistas.

pub mod drive;
pub mod failures;
pub mod following;
pub mod google;
pub mod kept_secret;
pub mod links;
mod patience;
mod refusals;
pub mod tauri;
pub mod versions;
pub mod views;
pub mod way_back;
