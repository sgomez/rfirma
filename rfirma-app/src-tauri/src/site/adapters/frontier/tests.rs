use super::*;
use crate::documents::adapters::failures::{code_of_destination, code_of_rubric};
use crate::documents::domain::destination::Situation as DestinationSituation;
use crate::documents::domain::error::DocumentError;
use crate::documents::domain::rubric::Situation as RubricSituation;
use crate::identity::domain::error::{Situation as TokenSituation, TokenError};
use crate::memory_error::Situation as MemorySituation;
use crate::signing::adapters::failures::told_of_cycle;
use crate::signing::adapters::failures::{code_of_broken_seal, code_of_memory};
use crate::signing::application::cycle::CycleError;
use crate::signing::application::session::CycleFailure;
use crate::signing::domain::bridge::BridgeError;
use crate::signing::domain::Refusal as Inadmissible;
use crate::site::application::filtering::FilteringError;
use crate::site::domain::batch_error::{BatchError, Situation as BatchSituation};
use crate::site::domain::relay_error::Situation as RelaySituation;
use crate::site::domain::triphase_server::{Situation as TriphaseSituation, TriphaseServerError};
use crate::site::ports::signing_refusal_of;

fn every_refusal_of_the_errand() -> Vec<SiteRefusal> {
    vec![
        SiteRefusal::Token(TokenError::new(
            TokenSituation::TokenAbsent,
            "no hay tarjeta",
        )),
        SiteRefusal::Inadmissible(Inadmissible::Encrypted),
        SiteRefusal::Policies(BridgeError::IncompatiblePolicy("la politica".to_owned())),
        SiteRefusal::CouldNotFilter(FilteringError::EngineOutOfRange(9)),
        SiteRefusal::CouldNotFilter(FilteringError::ModuleNotDiscovered(
            "/tmp/modulo.so".to_owned(),
        )),
        SiteRefusal::NoCertificateTheSiteAccepts,
        SiteRefusal::NotUsableForTheSite(FilteringError::ExcludedByTheSite("X".to_owned())),
        SiteRefusal::ScratchFolderMissing("no such directory".to_owned()),
        SiteRefusal::ScratchUnwritable("read-only".to_owned()),
        SiteRefusal::CannotLoadData("no such file".to_owned()),
        SiteRefusal::Signing(signing_refusal_of(told_of_cycle(&CycleFailure::Document(
            DocumentError::Unreadable("ya no esta".to_owned()),
        )))),
        SiteRefusal::Signing(signing_refusal_of(told_of_cycle(&CycleFailure::Cycle(
            CycleError::Seal(crate::signing::domain::SealMismatch),
        )))),
        SiteRefusal::Signing(signing_refusal_of(told_of_cycle(
            &CycleFailure::NoOpenCycle,
        ))),
        SiteRefusal::Batch(BatchError::new(
            BatchSituation::PresignerUnreachable,
            "connection refused",
        )),
        SiteRefusal::Batch(BatchError::new(
            BatchSituation::PostsignerUnreachable,
            "connection refused",
        )),
        SiteRefusal::Batch(BatchError::new(
            BatchSituation::InvalidPresignResponse,
            "no es JSON",
        )),
        SiteRefusal::Batch(BatchError::new(
            BatchSituation::InvalidPostsignResponse,
            "no es JSON",
        )),
        SiteRefusal::Batch(BatchError::untrusted(
            "presigner.example",
            "certificate verify failed",
        )),
        SiteRefusal::BatchSigningFailed(signing_refusal_of(told_of_cycle(
            &CycleFailure::NoOpenCycle,
        ))),
        SiteRefusal::LocalBatch("el lote local no declara ninguna firma".to_owned()),
        SiteRefusal::Triphase(TriphaseServerError::new(
            TriphaseSituation::ServerUrlMissing,
            "no hay serverUrl",
        )),
        SiteRefusal::Triphase(TriphaseServerError::new(
            TriphaseSituation::ServerException,
            "java.io.IOException: la sede no entrega el documento",
        )),
        SiteRefusal::Triphase(TriphaseServerError::new(
            TriphaseSituation::ServerUnreachable,
            "connection refused",
        )),
        SiteRefusal::Triphase(TriphaseServerError::new(
            TriphaseSituation::UnexpectedAnswer,
            "no es Base64",
        )),
    ]
}

fn every_code_of_ours() -> Vec<SafCode> {
    let mut codes: Vec<SafCode> = every_refusal_of_the_errand().iter().map(code_of).collect();
    codes.extend(
        [
            TokenSituation::IncorrectPin,
            TokenSituation::PinLocked,
            TokenSituation::TokenAbsent,
            TokenSituation::ExpiredSession,
            TokenSituation::ModuleNotFound,
            TokenSituation::CertificateNotFound,
            TokenSituation::Pkcs12Unreadable,
            TokenSituation::KeyKindUnsupported,
            TokenSituation::Unknown,
        ]
        .map(code_of_token),
    );
    codes.extend([MemorySituation::Unreadable, MemorySituation::Unwritable].map(code_of_memory));
    codes.extend(
        [
            DestinationSituation::FolderMissing,
            DestinationSituation::NotAFolder,
            DestinationSituation::FolderUnreadable,
            DestinationSituation::NoFreeName,
        ]
        .map(code_of_destination),
    );
    codes.extend(
        [
            RubricSituation::NotAnAcceptedImage,
            RubricSituation::DamagedImage,
            RubricSituation::ImageTooLarge,
            RubricSituation::SourceUnreadable,
            RubricSituation::StoreUnwritable,
            RubricSituation::StoreUnreadable,
        ]
        .map(code_of_rubric),
    );
    codes.extend(
        [
            ChannelSituation::NoDrawnPortIsFree,
            ChannelSituation::ServedByAnotherInstance,
            ChannelSituation::MaterialNotUsable,
            ChannelSituation::NotListening,
            ChannelSituation::Relay,
        ]
        .map(code_of_channel),
    );
    codes.extend(
        [
            RelaySituation::ServletUnreachable,
            RelaySituation::DecryptionFailed,
            RelaySituation::UploadRejected,
        ]
        .map(code_of_relay),
    );
    codes.extend(
        [
            Inadmissible::NotAPdf,
            Inadmissible::Encrypted,
            Inadmissible::Certified,
        ]
        .map(code_of_inadmissible),
    );
    codes.extend(
        [
            BridgeError::Failed("lo que dijera Java".to_owned()),
            BridgeError::PdfHasUnregisteredSignatures("lo que dijera Java".to_owned()),
            BridgeError::IncompatiblePolicy("lo que dijera Java".to_owned()),
        ]
        .iter()
        .map(code_of_bridge),
    );
    codes.push(code_of_broken_seal());
    codes
}

#[test]
fn every_refusal_describes_itself_without_its_code() {
    for refusal in every_refusal_of_the_errand() {
        assert!(
            !refusal.description().is_empty(),
            "{refusal:?} no deberia describirse vacio"
        );
    }
}

#[test]
fn every_situation_of_ours_lands_inside_the_published_catalogue() {
    for code in every_code_of_ours() {
        assert!(
            SafCode::ALL.contains(&code),
            "{code:?} no esta en el catalogo publicado"
        );
        let line = WireAnswer::refused(code).on_the_wire();
        assert!(
            line.starts_with("SAF_") && line.len() > 4,
            "«{line}» no la lee el cliente publicado como un error"
        );
    }
}

#[test]
fn a_module_the_site_names_and_rfirma_has_not_discovered_is_answered_with_saf_08() {
    for refusal in [
        SiteRefusal::CouldNotFilter(FilteringError::ModuleNotDiscovered("/tmp/m.so".to_owned())),
        SiteRefusal::NotUsableForTheSite(FilteringError::ModuleNotDiscovered(
            "/tmp/m.so".to_owned(),
        )),
    ] {
        let (failure, code) = told(&refusal);

        assert_eq!(code, SafCode::CannotAccessKeystore);
        assert_eq!(failure.situation, "unsupportedKeyStore");
    }
}

#[test]
fn the_shadow_attack_code_is_never_produced() {
    assert!(
        !every_code_of_ours().contains(&SafCode::PdfShadowAttack),
        "SAF_48 no existe en la 1.9.2 y no puede salir de aqui"
    );
}

#[test]
fn no_refusal_of_ours_is_a_cancellation() {
    for code in every_code_of_ours() {
        let answer = WireAnswer::refused(code);
        assert_ne!(answer, WireAnswer::Cancelled);
        assert_ne!(answer.on_the_wire(), "CANCEL");
    }
    assert_eq!(cancelled().on_the_wire(), "CANCEL");
}

#[test]
fn the_window_and_the_site_hear_about_each_refusal_from_the_same_match() {
    for (refusal, name, code) in [
        (
            SiteRefusal::NoCertificateTheSiteAccepts,
            "certificateNotFound",
            SafCode::NoCertificatesInKeystore,
        ),
        (
            SiteRefusal::NotUsableForTheSite(FilteringError::EngineOutOfRange(3)),
            "bridgeFailed",
            SafCode::NoCertificatesInKeystore,
        ),
        (
            SiteRefusal::CouldNotFilter(FilteringError::ExcludedByTheSite("X".to_owned())),
            "certificateNotFound",
            SafCode::CannotAccessKeystore,
        ),
        (
            SiteRefusal::ScratchFolderMissing("x".to_owned()),
            "folderMissing",
            SafCode::CannotSaveData,
        ),
        (
            SiteRefusal::Signing(signing_refusal_of(told_of_cycle(&CycleFailure::Document(
                DocumentError::no_longer_open(),
            )))),
            "documentUnreadable",
            SafCode::CannotReadData,
        ),
        (
            SiteRefusal::Signing(signing_refusal_of(told_of_cycle(
                &CycleFailure::NoOpenCycle,
            ))),
            "unknown",
            SafCode::SignatureFailed,
        ),
    ] {
        assert_told(&refusal, name, code);
    }
}

#[test]
fn the_window_and_the_site_hear_about_each_batch_refusal_from_the_same_match() {
    for (refusal, name, code) in [
        (
            SiteRefusal::Batch(BatchError::new(
                BatchSituation::PresignerUnreachable,
                "connection refused",
            )),
            "presignerUnreachable",
            SafCode::ContactBatchService,
        ),
        (
            SiteRefusal::Batch(BatchError::new(
                BatchSituation::PostsignerUnreachable,
                "connection refused",
            )),
            "postsignerUnreachable",
            SafCode::ContactBatchService,
        ),
        (
            SiteRefusal::Batch(BatchError::new(
                BatchSituation::InvalidPresignResponse,
                "no es JSON",
            )),
            "invalidPresignResponse",
            SafCode::BatchSignature,
        ),
        (
            SiteRefusal::Batch(BatchError::new(
                BatchSituation::InvalidPostsignResponse,
                "no es JSON",
            )),
            "invalidPostsignResponse",
            SafCode::BatchSignature,
        ),
        (
            SiteRefusal::Batch(BatchError::untrusted(
                "presigner.example",
                "certificate verify failed",
            )),
            "untrustedServerCertificate",
            SafCode::ContactBatchService,
        ),
        (
            SiteRefusal::BatchSigningFailed(signing_refusal_of(told_of_cycle(
                &CycleFailure::NoOpenCycle,
            ))),
            "unknown",
            SafCode::BatchSignature,
        ),
    ] {
        assert_told(&refusal, name, code);
    }
}

fn assert_told(refusal: &SiteRefusal, name: &str, code: SafCode) {
    let (failure, told_code) = told(refusal);
    assert_eq!(failure.situation, name, "{refusal:?}");
    assert_eq!(told_code, code, "{refusal:?}");
}

#[test]
fn nothing_pending_is_a_situation_of_the_window_alone() {
    assert_eq!(
        Failure::from(ConsentError::NothingPending).situation,
        "siteErrandNotLive"
    );
}

#[test]
fn the_relay_codes_match_the_original_catalogue() {
    assert_eq!(
        code_of_relay(RelaySituation::ServletUnreachable),
        SafCode::RecoveringData
    );
    assert_eq!(
        code_of_relay(RelaySituation::DecryptionFailed),
        SafCode::DecryptingData
    );
    assert_eq!(
        code_of_relay(RelaySituation::UploadRejected),
        SafCode::SendingResult
    );
}

#[test]
fn the_batch_codes_match_the_original_catalogue() {
    for (situation, code) in [
        (
            BatchSituation::PresignerUnreachable,
            SafCode::ContactBatchService,
        ),
        (
            BatchSituation::PostsignerUnreachable,
            SafCode::ContactBatchService,
        ),
        (
            BatchSituation::InvalidPresignResponse,
            SafCode::BatchSignature,
        ),
        (
            BatchSituation::InvalidPostsignResponse,
            SafCode::BatchSignature,
        ),
    ] {
        assert_eq!(code_of_batch(&BatchError::new(situation, "")), code);
    }
}

#[test]
fn a_batch_servlet_http_rejection_is_told_by_its_status() {
    for situation in [
        BatchSituation::InvalidPresignResponse,
        BatchSituation::InvalidPostsignResponse,
    ] {
        for (status, code) in [
            (400, SafCode::Params),
            (403, SafCode::ContactBatchService),
            (404, SafCode::ContactBatchService),
            (500, SafCode::BatchSignature),
            (503, SafCode::BatchSignature),
        ] {
            let error = BatchError::answered(situation, status, "");
            assert_eq!(code_of_batch(&error), code, "{situation:?} {status}");
        }
    }
}

#[test]
fn the_triphase_codes_match_the_original_catalogue() {
    assert_eq!(
        code_of_triphase(TriphaseSituation::ServerUrlMissing),
        SafCode::Params
    );
    assert_eq!(
        code_of_triphase(TriphaseSituation::ServerException),
        SafCode::RecoverServerDocument
    );
    assert_eq!(
        code_of_triphase(TriphaseSituation::ServerUnreachable),
        SafCode::SignatureFailed
    );
    assert_eq!(
        code_of_triphase(TriphaseSituation::UnexpectedAnswer),
        SafCode::SignatureFailed
    );
}
