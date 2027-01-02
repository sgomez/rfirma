//! Los tipos de la ronda de firmas que cruzan a la ventana: cómo se organizaría, lo creado, el avance, cómo está la sesión de Google, cómo va una ronda abierta, quién es la persona, las recordadas y los pasos de su firma, sin ningún *token* (ADR-0011).

use serde::Serialize;

use crate::crossing::crossing;
use crate::rounds::application::following::{
    CheckOutcome, CompletedRound, RoundNews, RoundsCheck, SomeoneSigned,
};
use crate::rounds::domain::google::SessionState;
use crate::rounds::domain::remembered::{RememberedRound, RoundStatus};
use crate::rounds::domain::round::{CreatedRound, Progress};
use crate::rounds::{OpenRound, Organizer, Outcome, Participant, Sharing, Step};
use crate::signing::adapters::views::PreviousSignaturesReportView;

crossing! {
    /// Cómo organizaría la persona la ronda de un documento que se puede compartir.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(tag = "kind", rename_all = "camelCase")]
    pub enum RoundOrganizerView {
        /// Firmando, con ese nombre.
        Signing { name: String },
        /// Sin firmar.
        WithoutSigning,
    }
}

crossing! {
    /// Lo que se compartiría de un documento que admite una firma conjunta, quepa o no.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundSharingView {
        /// Cómo la organizaría la persona.
        pub organizer: RoundOrganizerView,
        /// Lo que ocupa el PDF, en bytes.
        pub bytes: usize,
        /// Lo que puede ocupar, en bytes.
        pub largest: usize,
    }
}

impl From<Sharing> for RoundSharingView {
    fn from(sharing: Sharing) -> Self {
        Self {
            organizer: sharing.organizer.into(),
            bytes: sharing.bytes,
            largest: sharing.largest,
        }
    }
}

impl From<Organizer> for RoundOrganizerView {
    fn from(organizer: Organizer) -> Self {
        match organizer {
            Organizer::Signing(name) => Self::Signing { name },
            Organizer::WithoutSigning => Self::WithoutSigning,
        }
    }
}

crossing! {
    /// Lo que lleva el mensaje de una ronda, recién creada o no.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct CreatedRoundView {
        /// El enlace que va en el mensaje, el mismo para todos.
        pub link: String,
        /// Hasta cuándo sirve, en segundos desde 1970.
        pub expires_at: u64,
    }
}

impl From<CreatedRound> for CreatedRoundView {
    fn from(round: CreatedRound) -> Self {
        Self {
            link: round.link.to_string(),
            expires_at: round.expires_at,
        }
    }
}

crossing! {
    /// Cuánto va hecho de la creación de una ronda.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundProgressView {
        /// Los pasos ya hechos.
        pub done: usize,
        /// Los que son en total.
        pub total: usize,
    }
}

impl From<Progress> for RoundProgressView {
    fn from(progress: Progress) -> Self {
        Self {
            done: progress.done,
            total: progress.total,
        }
    }
}

crossing! {
    /// Cómo está la sesión de Google de quien organiza.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum GoogleSessionView {
        /// Sin cliente de Google: no se pueden crear rondas.
        NoClient,
        /// Sin sesión.
        SignedOut,
        /// Iniciada y guardada.
        SignedIn,
        /// Iniciada, y se cierra al salir de rFirma.
        SignedInUntilExit,
    }
}

impl From<SessionState> for GoogleSessionView {
    fn from(state: SessionState) -> Self {
        match state {
            SessionState::NoClient => Self::NoClient,
            SessionState::SignedOut => Self::SignedOut,
            SessionState::SignedIn => Self::SignedIn,
            SessionState::SignedInUntilExit => Self::SignedInUntilExit,
        }
    }
}

crossing! {
    /// Cómo va una ronda abierta con su enlace.
    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundView {
        /// El asa de la ronda, la misma para el mismo enlace y la misma con la que sale en la lista.
        pub id: String,
        /// El nombre del documento.
        pub document_name: String,
        /// Todas las personas que firman; las demás órdenes las nombran por su posición.
        pub signers: Vec<RoundSignerView>,
        /// Hasta cuándo sirve, en segundos desde 1970.
        pub expires_at: u64,
        /// Si ya no se puede firmar, según el reloj de Google.
        pub expired: bool,
        /// Hasta cuándo tiene el turno quien está firmando, en segundos desde 1970.
        pub turn_ends_at: Option<u64>,
        /// Las firmas del documento.
        pub signatures: PreviousSignaturesReportView,
    }
}

crossing! {
    /// Una persona de la ronda.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundSignerView {
        /// Su nombre, tal como lo escribió quien organiza.
        pub name: String,
        /// Si es quien organiza.
        pub organizer: bool,
        /// Cómo va su firma.
        pub state: RoundSignerStateView,
        /// La posición de su firma entre las del documento, si la hay.
        pub signature: Option<usize>,
    }
}

crossing! {
    /// Cómo va la firma de una persona de la ronda.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum RoundSignerStateView {
        Pending,
        Signing,
        Signed,
    }
}

impl RoundView {
    /// La ronda que hay tras esa asa.
    pub fn of(id: String, round: &OpenRound) -> Self {
        let signing = round.standing.signing.as_ref();
        let signers = round.invitation.signers.iter().enumerate();
        Self {
            id,
            document_name: round.invitation.document_name.clone(),
            signers: signers
                .map(|(signer, name)| RoundSignerView {
                    name: name.clone(),
                    organizer: Some(signer) == round.invitation.organizer,
                    state: if round.has_signed(signer) {
                        RoundSignerStateView::Signed
                    } else if signing.is_some_and(|signing| signing.signer == signer) {
                        RoundSignerStateView::Signing
                    } else {
                        RoundSignerStateView::Pending
                    },
                    signature: round.signed_at[signer],
                })
                .collect(),
            expires_at: round.invitation.expires_at(),
            expired: round.has_expired(),
            turn_ends_at: round.turn_ends_at(),
            signatures: round.signatures.clone().into(),
        }
    }
}

crossing! {
    /// Quién es la persona en una ronda.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundParticipantView {
        /// Su posición entre los firmantes, o nada si no firma o hay que preguntarle.
        pub signer: Option<usize>,
        /// Si es de las que firman; quien la organiza sin firmar, no.
        pub signs: bool,
        /// Si ese certificado ya ha firmado en la ronda.
        pub signed: bool,
    }
}

impl From<Participant> for RoundParticipantView {
    fn from(participant: Participant) -> Self {
        let (signer, signed) = match participant {
            Participant::AlreadySigned(signer) => (Some(signer), true),
            Participant::ToSign(signer) => (Some(signer), false),
            Participant::Unknown | Participant::NotASigner => (None, false),
        };
        Self {
            signer,
            signs: participant != Participant::NotASigner,
            signed,
        }
    }
}

crossing! {
    /// Por dónde va la firma en una ronda.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum RoundSigningStepView {
        WaitingForTurn,
        Signing,
        Sending,
    }
}

impl From<Step> for RoundSigningStepView {
    fn from(step: Step) -> Self {
        match step {
            Step::WaitingForTurn => Self::WaitingForTurn,
            Step::Signing => Self::Signing,
            Step::Sending => Self::Sending,
        }
    }
}

crossing! {
    /// Un paso de la firma en una ronda, según se da.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundSigningProgressView {
        /// El asa de la ronda.
        pub id: String,
        /// El paso que empieza.
        pub step: RoundSigningStepView,
    }
}

crossing! {
    /// En qué ha quedado la firma en una ronda.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum RoundOutcomeView {
        Signed,
        NotCounted,
        Unknown,
        SomeoneElseIsSigning,
        Cancelled,
    }
}

impl From<Outcome> for RoundOutcomeView {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Signed => Self::Signed,
            Outcome::NotCounted => Self::NotCounted,
            Outcome::Unknown => Self::Unknown,
            Outcome::SomeoneElseIsSigning => Self::SomeoneElseIsSigning,
            Outcome::Cancelled => Self::Cancelled,
        }
    }
}

crossing! {
    /// El resultado de una firma en una ronda y cómo va la ronda tras ella.
    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundSigningView {
        /// En qué ha quedado.
        pub outcome: RoundOutcomeView,
        /// La ronda tal como estaba la última vez que se leyó, con quién está firmando y hasta cuándo.
        pub round: RoundView,
    }
}

crossing! {
    /// Una firma conjunta de la lista.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RememberedRoundView {
        /// Su asa, la misma que tiene al abrirla.
        pub id: String,
        /// El nombre del documento.
        pub document_name: String,
        /// Cómo iba la última vez que se supo.
        pub status: RememberedRoundStatusView,
        /// Cuántas firmas faltan.
        pub missing: usize,
        /// Si ha cambiado desde la última vez que se abrió.
        pub news: bool,
        /// Si la organiza la persona.
        pub yours: bool,
        /// La posición de la persona entre los firmantes, si se sabe.
        pub person: Option<usize>,
    }
}

crossing! {
    /// Cómo se cuenta una firma conjunta en la lista.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum RememberedRoundStatusView {
        AwaitsYou,
        AwaitsOthers,
        SignedByAll,
        Expired,
        NoLongerShared,
    }
}

impl From<RememberedRound> for RememberedRoundView {
    fn from(round: RememberedRound) -> Self {
        Self {
            status: match round.status() {
                RoundStatus::AwaitsThePerson => RememberedRoundStatusView::AwaitsYou,
                RoundStatus::AwaitsOthers => RememberedRoundStatusView::AwaitsOthers,
                RoundStatus::SignedByAll => RememberedRoundStatusView::SignedByAll,
                RoundStatus::Expired => RememberedRoundStatusView::Expired,
                RoundStatus::NoLongerShared => RememberedRoundStatusView::NoLongerShared,
            },
            missing: round.missing(),
            yours: round.is_organized_here(),
            person: round.person,
            news: round.news,
            id: round.id,
            document_name: round.document_name,
        }
    }
}

crossing! {
    /// Lo que ha cambiado en las firmas conjuntas de la lista.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundNewsView {
        /// La lista entera, tal como queda.
        pub rounds: Vec<RememberedRoundView>,
        /// Las firmas nuevas en las que organiza la persona y a las que aún les faltan.
        pub signed: Vec<RoundSignedView>,
        /// Las recién completadas, las organice quien las organice.
        pub completed: Vec<CompletedRoundView>,
    }
}

crossing! {
    /// Alguien ha firmado en una firma conjunta que organiza la persona.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RoundSignedView {
        /// El asa de la firma conjunta.
        pub id: String,
        /// El nombre del documento.
        pub document_name: String,
        /// Quién ha firmado.
        pub name: String,
    }
}

crossing! {
    /// Una firma conjunta a la que ya no le falta ninguna firma.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct CompletedRoundView {
        /// El asa de la firma conjunta.
        pub id: String,
        /// El nombre del documento.
        pub document_name: String,
    }
}

impl From<CompletedRound> for CompletedRoundView {
    fn from(round: CompletedRound) -> Self {
        Self {
            id: round.id,
            document_name: round.document_name,
        }
    }
}

impl From<SomeoneSigned> for RoundSignedView {
    fn from(signed: SomeoneSigned) -> Self {
        Self {
            id: signed.id,
            document_name: signed.document_name,
            name: signed.name,
        }
    }
}

impl From<RoundNews> for RoundNewsView {
    fn from(news: RoundNews) -> Self {
        Self {
            rounds: news.rounds.into_iter().map(Into::into).collect(),
            signed: news.signed.into_iter().map(Into::into).collect(),
            completed: news.completed.into_iter().map(Into::into).collect(),
        }
    }
}

crossing! {
    /// Una firma conjunta consultada.
    #[derive(Clone, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct CheckedRoundView {
        /// El asa de la firma conjunta.
        pub id: String,
        /// Cómo ha ido.
        pub outcome: CheckOutcomeView,
    }
}

crossing! {
    /// Cómo ha ido la consulta de una firma conjunta.
    #[derive(Clone, Copy, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub enum CheckOutcomeView {
        /// Se sabe cómo va, con novedades o sin ellas.
        Checked,
        /// Sin conexión.
        Offline,
        /// No se ha podido por otra causa.
        Failed,
    }
}

/// Cómo ha ido con cada una.
pub fn checked_rounds(check: &RoundsCheck) -> Vec<CheckedRoundView> {
    let rounds = check.rounds.iter();
    rounds
        .map(|round| CheckedRoundView {
            id: round.id.clone(),
            outcome: match round.outcome {
                CheckOutcome::Checked => CheckOutcomeView::Checked,
                CheckOutcome::Offline => CheckOutcomeView::Offline,
                CheckOutcome::Failed => CheckOutcomeView::Failed,
            },
        })
        .collect()
}

#[cfg(test)]
mod tests;
