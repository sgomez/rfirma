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
mod invoice_scheme_lives_in_the_site_process;
mod local_ca_trust;
mod service_acknowledgement;
mod service_idle_timeout;
mod site_frontier_guards;
