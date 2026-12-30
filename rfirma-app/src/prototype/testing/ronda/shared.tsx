//! PROTOTIPO desechable: un documento compartido en su pestaña, con quién firma a la izquierda, el documento en el centro y tu firma a la derecha, antes y después de firmar.

import { type ReactNode, useRef, useState } from "react";
import { fn } from "storybook/test";
import { Admonition } from "../../../design-system/Admonition";
import { Button } from "../../../design-system/Button";
import { Dialog } from "../../../design-system/Dialog";
import { Icon } from "../../../design-system/icons";
import type { PreviousSignature } from "../../../signing/previousSignatures";
import { SignatureCards } from "../../../signing/SignatureCards";
import "../../../signing/SignaturesPanel.css";
import { aSignature } from "../../../signing/testing/storyReports";
import {
  certificateOf,
  isComplete,
  type KnownRound,
  matchesOf,
  messageOf,
  now,
  type Person,
  publishSeconds,
  type Round,
  type Signer,
  type SignerState,
  signedAt,
  turnSeconds,
  useWait,
  withState,
} from "./model";
import { PeopleColumn, type Stage } from "./people";
import { muted, NativePin, useSigningParts } from "./pieces";

/** Lo que pasa la primera vez que se pulsa «Firmar». */
export type Scenario = "ok" | "busy" | "notCounted" | "offlineTurn" | "offlinePublishing";

export type Phase =
  | { kind: "deciding" }
  | { kind: "turn" | "signing" | "publishing"; seconds: number }
  | { kind: "pin" }
  | { kind: "busy"; seconds: number }
  | { kind: "free" }
  | { kind: "notCounted"; who: string }
  | { kind: "offlineTurn" }
  | { kind: "offlinePublishing" };

export interface SharedProps {
  doc: KnownRound;
  /** De quién es el equipo: pone el certificado. */
  owner: Person;
  phase?: Phase;
  scenario?: Scenario;
  saved?: boolean;
  copied?: boolean;
  /** Se acaba de crear el enlace. */
  created?: boolean;
  stopping?: boolean;
  onChange?: (doc: KnownRound) => void;
  onStopped?: () => void;
  onBack?: () => void;
  frame: (parts: { center: ReactNode; panel: ReactNode; children: ReactNode }) => ReactNode;
}

const DECIDING: Phase = { kind: "deciding" };

export function SharedDocument({
  doc,
  owner,
  phase: initialPhase = DECIDING,
  scenario = "ok",
  saved: initiallySaved = false,
  copied: initiallyCopied = false,
  created = false,
  stopping: initiallyStopping = false,
  onChange = fn(),
  onStopped = fn(),
  onBack,
  frame,
}: SharedProps) {
  const { viewer, panel, certificate } = useSigningParts(owner);
  const [phase, setPhase] = useState(initialPhase);
  const [asking, setAsking] = useState(false);
  const [saved, setSaved] = useState(initiallySaved);
  const [stopping, setStopping] = useState(initiallyStopping);
  const [announcing, setAnnouncing] = useState(created);
  const [copied, setCopied] = useState(initiallyCopied);
  const stumbled = useRef(false);
  const { round, organizes } = doc;

  const matches = matchesOf(round, certificate.holderName);
  const signedWithIt = round.signers.find(
    (each) =>
      each.state.kind === "signed" && certificateOf(each).holderName === certificate.holderName,
  );
  const only = matches.length === 1 ? matches[0] : undefined;
  const meId = asking ? null : (doc.me ?? signedWithIt?.id ?? only?.id ?? null);
  const me = round.signers.find((each) => each.id === meId) ?? null;
  const other = round.signers.find((each) => each.id !== meId && each.state.kind === "missing");
  const rival = round.signers.find((each) => each.state.kind === "signing");
  const complete = isComplete(round);

  const mark = (id: string, state: SignerState, mine = doc.me) =>
    onChange({ ...doc, me: mine, round: withState(round, id, state) });
  const stumblesWith = (expected: Scenario) => {
    if (stumbled.current || scenario !== expected) return false;
    stumbled.current = true;
    return true;
  };
  const publish = () => setPhase({ kind: "publishing", seconds: publishSeconds() });

  const elapsed = useWait("seconds" in phase ? phase.seconds : null, () => {
    switch (phase.kind) {
      case "turn":
        if (stumblesWith("offlineTurn")) return setPhase({ kind: "offlineTurn" });
        if (other && stumblesWith("busy")) {
          mark(other.id, { kind: "signing" });
          return setPhase({ kind: "busy", seconds: 15 });
        }
        return setPhase({ kind: "pin" });
      case "signing":
        return publish();
      case "publishing":
        if (other && stumblesWith("notCounted")) {
          mark(other.id, signedAt(now()));
          return setPhase({ kind: "notCounted", who: other.name });
        }
        if (stumblesWith("offlinePublishing")) return setPhase({ kind: "offlinePublishing" });
        if (me) mark(me.id, signedAt(now()), me.id);
        return setPhase(DECIDING);
      case "busy":
        if (rival) mark(rival.id, signedAt(now()));
        return setPhase({ kind: "free" });
    }
  });

  const copy = () => {
    void navigator.clipboard?.writeText(messageOf(round)).catch(() => {});
    setCopied(true);
  };

  const stage: Stage | null =
    phase.kind === "pin"
      ? "signing"
      : phase.kind === "turn" || phase.kind === "signing" || phase.kind === "publishing"
        ? phase.kind
        : null;
  const signed = me?.state.kind === "signed";
  const canSign = round.life === "open" && !complete && !signed && (!organizes || doc.me !== null);
  const canSay =
    canSign &&
    stage === null &&
    phase.kind !== "busy" &&
    phase.kind !== "offlinePublishing" &&
    !organizes;

  const right = (): ReactNode => {
    if (phase.kind === "offlinePublishing")
      return (
        <Column
          footer={
            <Button variant="primary" onClick={publish}>
              Comprobar
            </Button>
          }
        >
          <Admonition tone="warning" title="Sin conexión">
            No sabemos si tu firma ha llegado.
          </Admonition>
        </Column>
      );
    if (canSign)
      return panel({
        lead: <Lead phase={phase} />,
        signing: {
          running: stage !== null,
          disabled: me === null || phase.kind === "busy",
          sign: async () => {
            if (me) onChange({ ...doc, me: me.id });
            setPhase({ kind: "turn", seconds: turnSeconds() });
          },
        },
      });
    if (signed || complete)
      return (
        <SignedColumn
          round={round}
          me={me}
          saved={saved}
          onSave={() => setSaved(true)}
          complete={complete}
        />
      );
    if (round.life === "expired" && !organizes)
      return (
        <Column>
          <Admonition tone="error" title="Ya no se puede firmar">
            Pide un enlace nuevo.
          </Admonition>
        </Column>
      );
    return null;
  };

  return frame({
    center: (
      <div className="mass-signing mass-signing--split">
        <PeopleColumn
          round={round}
          me={me}
          creator={organizes}
          stage={stage}
          elapsed={elapsed}
          rival={phase.kind === "busy" ? (rival?.name ?? null) : null}
          copied={copied}
          onCopy={copy}
          onCancelTurn={() => setPhase(DECIDING)}
          onChoose={
            canSay && me === null
              ? (id) => {
                  setAsking(false);
                  onChange({ ...doc, me: id });
                }
              : undefined
          }
          onNotMe={canSay && me !== null ? () => setAsking(true) : undefined}
          onStopSharing={() => setStopping(true)}
          onBack={onBack}
        />
        <div className="mass-signing__viewer">{viewer}</div>
      </div>
    ),
    panel: right(),
    children: (
      <>
        {phase.kind === "pin" && (
          <NativePin
            onAccept={() => setPhase({ kind: "signing", seconds: 3 })}
            onCancel={() => setPhase(DECIDING)}
          />
        )}
        {announcing && (
          <Dialog
            label="Enlace creado"
            className="ronda-dialog"
            onClose={() => setAnnouncing(false)}
          >
            <span className="rf-row rf-gap-xs">
              <Icon name="success" size={20} />
              <span className="rf-title">Enlace creado</span>
            </span>
            <span className="rf-body">
              Envíaselo a quienes faltan por firmar. Tienen hasta el {round.expires}.
            </span>
            <div className="ronda-actions">
              <Button variant="ghost" onClick={() => setAnnouncing(false)}>
                Cerrar
              </Button>
              <Button variant="secondary">Enviar por correo</Button>
              <Button variant="primary" onClick={copy}>
                <Icon name={copied ? "done" : "copy"} />
                {copied ? "Copiado" : "Copiar mensaje"}
              </Button>
            </div>
          </Dialog>
        )}
        {stopping && (
          <Dialog
            label="¿Dejar de compartir?"
            role="alertdialog"
            className="ronda-dialog ronda-dialog--narrow"
            onClose={() => setStopping(false)}
          >
            <span className="rf-title">¿Dejar de compartir?</span>
            <span className="rf-body">
              {complete
                ? "Quien no haya guardado el PDF firmado se quedará sin él."
                : "El enlace dejará de funcionar y se perderán las firmas de los demás."}
            </span>
            <div className="ronda-actions">
              <Button variant="ghost" onClick={() => setStopping(false)}>
                Volver
              </Button>
              <Button variant="primary" onClick={onStopped}>
                Dejar de compartir
              </Button>
            </div>
          </Dialog>
        )}
      </>
    ),
  });
}

/** Lo que hay que saber justo antes de volver a pulsar «Firmar». */
function Lead({ phase }: { phase: Phase }) {
  switch (phase.kind) {
    case "free":
      return <Admonition tone="info" title="Ya puedes firmar" />;
    case "notCounted":
      return (
        <Admonition tone="warning" title="Tienes que volver a firmar">
          {`Has tardado más de 10 minutos y ${phase.who} ha firmado antes.`}
        </Admonition>
      );
    case "offlineTurn":
      return (
        <Admonition tone="error" title="Sin conexión">
          No se ha firmado.
        </Admonition>
      );
    default:
      return null;
  }
}

function Column({ children, footer }: { children: ReactNode; footer?: ReactNode }) {
  return (
    <div className="panel">
      <div className="panel__scroll">{children}</div>
      {footer && <footer className="ronda-footer">{footer}</footer>}
    </div>
  );
}

const signatureOf = (signer: Signer): PreviousSignature =>
  aSignature({
    name: certificateOf(signer).holderName,
    signingDate: {
      kind: "declared",
      at: `2026-12-29T${signer.state.kind === "signed" ? signer.state.at.padStart(5, "0") : "00:00"}:00`,
    },
  });

/** El panel de siempre tras firmar: «Firmado a las…» y las firmas que lleva el documento. */
export function SignedColumn({
  round,
  me,
  complete,
  saved,
  onSave,
}: {
  round: Round;
  me: Signer | null;
  complete: boolean;
  saved: boolean;
  onSave: () => void;
}) {
  const signatures = round.signers
    .filter((each) => each.state.kind === "signed")
    .map(signatureOf)
    .sort((one, two) => (one.signingDate?.at ?? "").localeCompare(two.signingDate?.at ?? ""));
  return (
    <Column
      footer={
        complete &&
        (saved ? (
          <>
            <span className={`rf-body ${muted}`} role="status">
              Guardado en Documentos
            </span>
            <Button variant="primary">Abrir el PDF</Button>
          </>
        ) : (
          <Button variant="primary" onClick={onSave}>
            Guardar PDF firmado…
          </Button>
        ))
      }
    >
      {me?.state.kind === "signed" && (
        <div className="rf-row rf-gap-xs signed-panel__signed-at">
          <Icon name="success" size={18} />
          <span className="rf-body">Firmado a las {me.state.at}</span>
        </div>
      )}
      <section className="panel__section" aria-label="Firmas del documento">
        <p className="rf-row rf-gap-xs signed-panel__title">
          <Icon name="document" size={16} />
          <span>Firmas del documento</span>
        </p>
        <SignatureCards signatures={signatures} findings={[]} justSigned={false} />
      </section>
    </Column>
  );
}
