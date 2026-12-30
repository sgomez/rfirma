//! El binario único de las pruebas de integración: un módulo por fichero y los andamios compartidos, en `support`.

mod support;

mod channel_client;
mod channel_operations;
mod channel_retry;
mod conformance_file_transfer;
mod conformance_handshake;
mod conformance_local_batch;
mod conformance_protected_pdf;
mod conformance_relay;
mod conformance_remote_batch;
mod conformance_sign;
mod conformance_signature_validity;
mod conformance_sticky;
mod conformance_triphase_server;
mod contract_discovers_adapters;
mod coverage_outputs;
mod flatpak_manifest_matches_browser_table;
mod fnmt_kit;
mod invoice_scheme_lives_in_the_site_process;
mod local_ca_trust;
#[cfg(feature = "rades")]
mod native_cycle_rades;
#[cfg(target_os = "linux")]
mod native_leak;
mod native_xades_signature_validity;
mod nss_store;
mod reference_signatures_kit;
mod rounds_cancelling;
mod rounds_checking;
mod rounds_creation;
mod rounds_opening;
mod rounds_own_client;
mod rounds_remembered;
mod rounds_saving;
mod rounds_session;
mod rounds_signing;
mod rounds_stay_out_of_the_logs;
mod service_acknowledgement;
mod service_idle_timeout;
mod site_frontier_guards;
