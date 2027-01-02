//! Reglas de firma puras sin efectos secundarios.

pub mod admissibility;
pub mod bridge;
pub mod catalog;
pub mod config;
pub mod document_signatures;
pub mod isolate_gone;
pub mod language;
pub mod layer2_text;
pub mod pages;
pub mod placement;
pub mod properties;
pub mod session_seal;
#[cfg(feature = "rades")]
pub mod tsa;
pub mod version_extension;

pub use admissibility::{
    unlocked_with, AdmissibleDocument, Refusal, Waivers, ALLOW_SIGNING_CERTIFIED_KEY,
};
pub use bridge::{
    CompletedCycle, Format, SealedPreSignature, SignatureOperation, TokenSignature, TokenSignatures,
};
pub use config::{
    PadesRect, Placement, Setting, SignatureConfig, SigningChoice, ALLOW_UNREGISTERED_KEY,
    SUB_FILTER,
};
pub use document_signatures::{
    DocumentFinding, DocumentSignature, DocumentSignatures, PreviousSignaturesWithProblems,
    SignatureStandard, SigningDate, Tone, Validity, ValidityReason,
};
pub use language::Language;
pub use layer2_text::{
    compose_visible_content, mask_id_number, Datum, PhrasePart, VisibleContent, VisibleData,
};
pub use pages::{OutOfDocument, PageSet, ResolvedPages, UnreadablePages};
pub use placement::{
    BoxSize, MediaBox, OutOfPage, Page, PlacementError, Rotation, Spot, UserSpaceRect, ViewerRect,
    VisibleBox,
};
pub use properties::{merged_with, to_java_properties};
pub use session_seal::{SealMismatch, SessionSeal};
pub use version_extension::VersionExtension;
