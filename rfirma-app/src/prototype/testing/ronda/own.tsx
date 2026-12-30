//! PROTOTIPO desechable: un PDF propio desde que se firma hasta que se comparte, con «Iniciar firma conjunta…» en el pie del panel de después de firmar y al reabrirlo ya firmado.

import { type ReactNode, useState } from "react";
import { fn } from "storybook/test";
import { Button } from "../../../design-system/Button";
import { SignaturesPanel } from "../../../signing/SignaturesPanel";
import { aReport, aSignatureBy } from "../../../signing/testing/storyReports";
import { DraftColumn, type DraftProps } from "./draft";
import {
  certificateOf,
  DOCUMENT,
  now,
  type Person,
  type Round,
  roundOf,
  signedAt,
  useWait,
} from "./model";
import { NativePin, signedNameOf, useSigningParts } from "./pieces";
import { SignedColumn } from "./shared";

export interface Own {
  name: string;
  /** A qué hora se firmó; `null`, aún sin firmar. */
  signed: string | null;
}

const SIGNED_NAME = "Contrato de arrendamiento-firmado.pdf";
export const UNSIGNED: Own = { name: DOCUMENT, signed: null };
export const SIGNED: Own = { name: SIGNED_NAME, signed: "10:32" };

type Moment = "deciding" | "pin" | "signing" | "signed" | "drafting";

export interface OwnProps {
  own: Own;
  owner: Person;
  /** La columna de pedir más firmas, ya abierta. */
  draft?: DraftProps | null;
  /** Recién firmado, con el panel de después de firmar. */
  justSigned?: boolean;
  /** El PDF no admite más firmas. */
  closed?: boolean;
  onSigned: (own: Own) => void;
  onShared: (round: Round) => void;
  frame: (parts: { center: ReactNode; panel: ReactNode; children: ReactNode }) => ReactNode;
}

export function OwnDocument({
  own,
  owner,
  draft = null,
  justSigned = false,
  closed = false,
  onSigned,
  onShared,
  frame,
}: OwnProps) {
  const { viewer, panel } = useSigningParts(owner);
  const [moment, setMoment] = useState<Moment>(
    draft ? "drafting" : justSigned ? "signed" : "deciding",
  );
  const [before, setBefore] = useState<Moment>("deciding");
  useWait(moment === "signing" ? 2 : null, () => {
    onSigned({ name: signedNameOf(own.name), signed: now() });
    setMoment("signed");
  });

  const at = own.signed ?? "";
  const original = own.name.replace("-firmado", "");
  const mine = aSignatureBy(certificateOf(owner), {
    name: certificateOf(owner).holderName,
    signingDate: { kind: "declared", at: `2026-12-29T${at.padStart(5, "0")}:00` },
    closesDocument: closed,
  });
  const roundWith = (names: readonly string[]) =>
    roundOf(
      [owner, ...names.map((name, index) => ({ id: `guest-${index}`, name }))],
      { [owner.id]: signedAt(at) },
      { id: original, document: original },
    );
  const more = own.signed !== null && !closed && (
    <Button
      variant="secondary"
      onClick={() => {
        setBefore(moment);
        setMoment("drafting");
      }}
    >
      Iniciar firma conjunta…
    </Button>
  );

  const right = () => {
    switch (moment) {
      case "drafting": {
        const round = roundWith(["—"]);
        return (
          <SignedColumn
            round={round}
            me={round.signers[0] ?? null}
            complete={false}
            saved={false}
            onSave={fn()}
          />
        );
      }
      case "signed": {
        const [hours = 0, minutes = 0] = at.split(":").map(Number);
        return (
          <SignaturesPanel
            documentName={own.name}
            destination={{ folder: "Documentos", name: own.name, writable: true }}
            moment={{
              kind: "acknowledgement",
              signedAt: new Date(2026, 11, 29, hours, minutes),
              signatures: [mine],
              findings: [],
              onChangeDestination: fn(),
            }}
            onOpenDocument={fn()}
            onOpenFolder={fn()}
            onSign={() => setMoment("deciding")}
            failure={null}
            lastAction={more}
          />
        );
      }
      default:
        return panel({
          shared: false,
          name: own.name,
          previous: own.signed === null ? undefined : { ...aReport([mine]), closed },
          lastAction: more,
          signing: { running: moment !== "deciding", sign: () => setMoment("pin") },
        });
    }
  };

  return frame({
    center:
      moment === "drafting" ? (
        <div className="mass-signing mass-signing--split">
          <DraftColumn
            {...draft}
            me={owner.name}
            signedAt={at}
            onCancel={() => setMoment(before)}
            onCreated={(names) => onShared(roundWith(names))}
          />
          <div className="mass-signing__viewer">{viewer}</div>
        </div>
      ) : (
        viewer
      ),
    panel: right(),
    children: moment === "pin" && (
      <NativePin onAccept={() => setMoment("signing")} onCancel={() => setMoment("deciding")} />
    ),
  });
}
