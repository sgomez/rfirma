//! El binario único de las pruebas de integración: un módulo por fichero y los andamios compartidos, en `support`.

mod support;

#[cfg(not(windows))]
mod card_readers;
mod channel_client;
mod channel_diagnosis;
mod channel_operations;
mod channel_retry;
mod command_line;
mod command_line_certgui;
mod command_line_certtui;
mod command_line_pin;
#[cfg(unix)]
mod command_line_pin_fd;
mod command_line_verify;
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
#[cfg(not(windows))]
mod fake_card;
mod flatpak_manifest_matches_browser_table;
mod fnmt_kit;
mod installed_p12;
mod installed_p12_keyring;
mod installed_p12_password;
mod installed_p12_removal;
mod installed_signing;
mod invoice_scheme_lives_in_the_site_process;
mod local_ca_repair;
mod local_ca_trust;
#[cfg(unix)]
mod masssign_cut;
#[cfg(feature = "rades")]
mod native_chains_rades;
mod native_cycle;
mod native_cycle_2027;
mod native_cycle_cades;
#[cfg(feature = "rades")]
mod native_cycle_rades;
mod native_cycle_rsa_4096;
mod native_cycle_seal;
mod native_cycle_timestamp;
mod native_cycle_visual;
mod native_cycle_xades;
#[cfg(not(windows))]
mod native_fake_card;
mod native_first_xades;
#[cfg(target_os = "linux")]
mod native_leak;
mod native_main_window;
mod native_previous_signatures;
mod native_rounds_opening;
#[cfg(not(windows))]
mod native_rounds_signing;
mod native_signature_validity;
mod native_signature_validity_cades;
#[cfg(feature = "rades")]
mod native_timestamp_rades;
mod native_version_extension;
mod native_xades_signature_validity;
mod nss_store;
mod pkcs11_token;
mod pkcs11_token_2027;
mod pkcs11_token_large_rsa;
mod reference_signatures_kit;
mod remembered_certificate;
mod rounds_cancelling;
mod rounds_checking;
mod rounds_creation;
mod rounds_keyring_refusal;
mod rounds_on_a_slow_connection;
mod rounds_opening;
mod rounds_own_client;
mod rounds_remembered;
mod rounds_saving;
mod rounds_sealed_secrets;
mod rounds_session;
mod rounds_signing;
mod rounds_size_limit;
mod rounds_stay_out_of_the_logs;
mod rounds_without_the_organizer;
mod service_acknowledgement;
mod service_idle_timeout;
mod site_frontier_guards;
mod site_token_signing;
