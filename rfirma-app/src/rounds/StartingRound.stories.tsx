//! Las historias de iniciar una firma conjunta en la ventana entera: el botón tras firmar y al reabrir, los nombres, Google, el enlace creado y sus tropiezos.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { fn } from "storybook/test";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import { placementStateOf } from "../placement/testing/fixtures";
import { MainWindow } from "../shell/MainWindow";
import { NO_PREVIOUS_SIGNATURES } from "../signing/previousSignatures";
import { SignaturesPanel, SignedDocumentPanel } from "../signing/SignaturesPanel";
import { SigningPanel } from "../signing/SigningPanel";
import {
  aCertificateSection,
  aDestinationSection,
  aRubricSection,
  aSigningSection,
  aVisibleSignatureSection,
} from "../signing/testing/fixtures";
import { aReport } from "../signing/testing/storyReports";
import { DEFAULT_VISIBLE_SIGNATURE } from "../signing/visibleSignature";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";
import { RoundCreatedDialog } from "./RoundCreatedDialog";
import { RoundFrame } from "./RoundFrame";
import { StartingRoundColumn } from "./StartingRoundColumn";
import { StartRoundButton } from "./StartRoundButton";
import {
  aFailedStage,
  aStartedRound,
  aStartedUnsignedRound,
  STORY_CERTIFICATE,
  STORY_CREATED,
  STORY_DOCUMENT,
  STORY_GUESTS,
  STORY_LARGEST,
  STORY_OWN_SIGNATURE,
  STORY_SIGNED_AT,
  STORY_SIGNED_DOCUMENT,
} from "./testing/fixtures";
import type { StartedRound, StartingRound } from "./useStartingRound";

const PDF = storyPdf(4);

interface StartProps {
  /** Antes de iniciarla: sin firmar, recién firmado, reabierto o cerrado a más firmas. */
  moment?: "unsigned" | "justSigned" | "reopened" | "closed";
  /** Ya iniciada, lo que hay a la izquierda. */
  started?: StartedRound;
  /** Lo que ocupa el PDF, en bytes. */
  bytes?: number;
  /** En un equipo sin ningún certificado. */
  withoutCertificate?: boolean;
}

function Start({
  moment = "reopened",
  started,
  bytes = 2_400_000,
  withoutCertificate = false,
}: StartProps) {
  const [round, setRound] = useState(started ?? null);
  const change = (next: Partial<StartedRound>) => setRound((was) => was && { ...was, ...next });
  const actions: StartingRound = {
    shown: round,
    creating: round?.stage.kind === "creating",
    start: () => setRound(aStartedRound()),
    leave: () => setRound(null),
    write: (fields) => change({ fields }),
    create: () => change({ stage: { kind: "google" } }),
    backToNames: () => change({ stage: { kind: "writing" } }),
    updateCreated: fn(async () => {}),
    closeAnnouncement: () => change({ announcing: false }),
    copyMessage: async () => change({ copied: true }),
    mailMessage: fn(async () => {}),
  };
  const name = moment === "unsigned" ? STORY_DOCUMENT : STORY_SIGNED_DOCUMENT;
  const startRound = moment !== "closed" && (
    <StartRoundButton
      bytes={bytes}
      largest={STORY_LARGEST}
      disabled={false}
      onClick={actions.start}
    />
  );

  const panel = round ? (
    <SignedDocumentPanel
      signedAt={round.source.signedAt}
      signatures={round.source.signatures}
      findings={[]}
    />
  ) : moment === "justSigned" ? (
    <SignaturesPanel
      documentName={name}
      destination={{ folder: "Documentos", name, writable: true }}
      moment={{
        kind: "acknowledgement",
        signedAt: STORY_SIGNED_AT,
        signatures: [STORY_OWN_SIGNATURE],
        findings: [],
        onChangeDestination: fn(),
      }}
      onOpenDocument={fn()}
      onOpenFolder={fn()}
      onSign={fn()}
      failure={null}
      lastAction={startRound}
    />
  ) : (
    <SigningPanel
      document={{ id: name, name, sizeBytes: bytes }}
      previousSignatures={
        moment === "unsigned"
          ? NO_PREVIOUS_SIGNATURES
          : { ...aReport([STORY_OWN_SIGNATURE]), closed: moment === "closed" }
      }
      certificate={aCertificateSection(
        withoutCertificate
          ? { kind: "empty" }
          : { kind: "chosen", certificate: STORY_CERTIFICATE, certificates: [STORY_CERTIFICATE] },
      )}
      signature={aVisibleSignatureSection(DEFAULT_VISIBLE_SIGNATURE)}
      placementState={placementStateOf({ pageCount: 4 })}
      rubric={aRubricSection()}
      destination={aDestinationSection({ folder: "Documentos", name, writable: true })}
      signing={aSigningSection()}
      failure={null}
      lastAction={startRound}
    />
  );

  return (
    <>
      <MainWindow
        menuAnchor="header"
        onOpenPreferences={fn()}
        onOpenAbout={fn()}
        tabs={
          <DocumentTabs
            tabs={[
              {
                id: name,
                name,
                badge: "Unsigned",
                modified: null,
                placement: null,
                remembered: false,
              },
            ]}
            activeId={name}
            recents={storyRecents}
            onActivate={fn()}
            onClose={fn()}
            onOpen={fn()}
            onSelectRecent={fn()}
            onClearRecents={fn()}
          />
        }
        viewer={
          <RoundFrame
            column={
              round && (
                <StartingRoundColumn
                  round={round}
                  actions={actions}
                  now={STORY_SIGNED_AT}
                  onOpenPreferences={fn()}
                  onOpenHelp={fn()}
                />
              )
            }
          >
            <DocumentViewer pdf={PDF} placement={null} onMove={fn()} onTrace={fn()} onOpen={fn()} />
          </RoundFrame>
        }
        panel={panel}
      />
      {round?.announcing && round.stage.kind === "created" && (
        <RoundCreatedDialog
          expiresAt={round.stage.round.expiresAt}
          copied={round.copied}
          mailNotOpened={round.mailNotOpened}
          onCopy={() => void actions.copyMessage()}
          onMail={() => void actions.mailMessage()}
          onClose={actions.closeAnnouncement}
        />
      )}
    </>
  );
}

const meta = {
  title: "Pantallas/Firma/Firma conjunta/1 · Iniciar una firma conjunta",
  component: Start,
  parameters: {
    docs: {
      description: {
        component: [
          "Iniciar una firma conjunta, se haya firmado el PDF o no: el botón al pie del panel derecho, los nombres a la izquierda y el enlace creado.",
          "Úsala en `MainWindow`, con la columna a la izquierda del visor de siempre y las firmas del documento a la derecha.",
          "No la ofrezcas si el PDF no se puede compartir, y no digas «ronda» en pantalla.",
        ].join("\n\n"),
      },
    },
    layout: "centered",
    a11y: { config: { rules: [{ id: "aria-required-children", enabled: false }] } },
  },
  decorators: [
    (Story) => (
      <div
        style={{
          width: 1280,
          height: 720,
          position: "relative",
          transform: "translateZ(0)",
          overflow: "hidden",
          border: "1px solid var(--rf-border-subtle)",
        }}
      >
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof Start>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Unsigned: Story = {
  name: "1 · Abres tu PDF (empieza aquí)",
  args: { moment: "unsigned" },
};

export const JustSigned: Story = {
  name: "2 · Ya has firmado: sale «Iniciar firma conjunta…»",
  args: { moment: "justSigned" },
};

export const Names: Story = {
  name: "3 · Dices quién más firma",
  args: { started: aStartedRound() },
};

export const Filled: Story = {
  name: "4 · Con los nombres puestos",
  args: { started: aStartedRound(STORY_GUESTS) },
};

export const Google: Story = {
  name: "5 · La primera vez, entras en Google",
  args: { started: aStartedRound(STORY_GUESTS, { kind: "google" }) },
};

export const Creating: Story = {
  name: "6 · Se crea el enlace",
  args: {
    started: aStartedRound(STORY_GUESTS, {
      kind: "creating",
      progress: { done: 9, total: 28 },
    }),
  },
};

export const Created: Story = {
  name: "7 · Enlace creado",
  args: { started: aStartedRound(STORY_GUESTS, STORY_CREATED) },
};

export const Shared: Story = {
  name: "8 · Cerrado el diálogo, el mensaje sigue a la izquierda",
  args: { started: { ...aStartedRound(STORY_GUESTS, STORY_CREATED), announcing: false } },
};

export const WithoutCertificate: Story = {
  name: "Sin ningún certificado",
  args: { moment: "unsigned", withoutCertificate: true },
};

export const UnsignedNames: Story = {
  name: "Sin firmar · 1 · Dices quién firma",
  args: { moment: "unsigned", started: aStartedUnsignedRound() },
};

export const UnsignedFilled: Story = {
  name: "Sin firmar · 2 · Con los nombres puestos",
  args: { moment: "unsigned", started: aStartedUnsignedRound(STORY_GUESTS) },
};

export const UnsignedCreated: Story = {
  name: "Sin firmar · 3 · Enlace creado",
  args: { moment: "unsigned", started: aStartedUnsignedRound(STORY_GUESTS, STORY_CREATED) },
};

export const UnsignedShared: Story = {
  name: "Sin firmar · 4 · Cerrado el diálogo",
  args: {
    moment: "unsigned",
    started: { ...aStartedUnsignedRound(STORY_GUESTS, STORY_CREATED), announcing: false },
  },
};

export const Reopened: Story = { name: "Otro día: abres el PDF que ya firmaste" };

export const Closed: Story = {
  name: "El PDF no admite más firmas",
  args: { moment: "closed" },
};

export const DoesNotFit: Story = {
  name: "El PDF no cabe: el botón, desactivado",
  args: { bytes: 32 * 1024 * 1024 },
};

export const Offline: Story = {
  name: "Problema · sin conexión",
  args: { started: aStartedRound(STORY_GUESTS, aFailedStage("driveUnreachable")) },
};

export const NotShareable: Story = {
  name: "Problema · la cuenta no deja compartir",
  args: { started: aStartedRound(STORY_GUESTS, aFailedStage("driveLinkSharingForbidden")) },
};

export const WithoutClient: Story = {
  name: "Problema · una compilación sin cliente de Google",
  args: { started: aStartedRound(STORY_GUESTS, aFailedStage("googleClientMissing")) },
};

export const TooLarge: Story = {
  name: "Problema · un PDF demasiado grande",
  args: { started: aStartedRound(STORY_GUESTS, aFailedStage("roundDocumentTooLarge")) },
};
