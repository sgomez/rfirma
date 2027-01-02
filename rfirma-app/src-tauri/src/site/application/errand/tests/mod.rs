//! Pruebas del trámite de sede en grada A, repartidas por comportamiento.

mod support;
mod support_requests;
mod support_token;
mod support_window;

mod automatic_selection;
mod batch_local;
mod batch_local_hash;
mod batch_remote;
mod batch_untrusted;
mod certificate_selection;
mod check_signatures;
mod chosen_document;
mod countersignature_and_gzip;
mod dialog_folder;
mod document_and_save;
mod download;
mod headless;
mod invoice_view;
mod open_with;
mod panics;
mod pdf_awaiting_the_person;
mod pdf_password;
mod precalculated_hash;
mod readers;
mod relay_untrusted;
mod relay_window;
mod service;
mod sha1_batches;
mod sha1_preference;
mod shown_refusals;
mod signature_basics;
mod signature_consent;
mod signature_formats;
mod site_default;
mod site_origin;
mod sticky_selection;
mod token_and_launch;
mod triphase_server;
mod triphase_untrusted;
mod undisclosed_parameters;
mod visible_area;
mod websocket;
#[cfg(feature = "rades")]
mod with_rades;
