//! Las historias de seguir un documento que se comparte, en la ventana entera: el mensaje, las firmas que van llegando, guardar el PDF y dejar de compartirlo.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { fn } from "storybook/test";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import type { NamedFailure } from "../errors/classify";
import { MainWindow } from "../shell/MainWindow";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";
import { RoundCreatedDialog } from "./RoundCreatedDialog";
import { RoundFrame } from "./RoundFrame";
import type { RoundFreshnessProps } from "./RoundFreshness";
import { RoundOwnerMenu } from "./RoundOwnerMenu";
import { RoundSaveFoot } from "./RoundSaveFoot";
import { RoundShareFoot } from "./RoundShareFoot";
import { RoundStopDialog } from "./RoundStopDialog";
import type { SharedRound } from "./round";
import { asOrganizer, isComplete, isNobodyElseSigned } from "./roundInHand";
import { SharedRoundColumn } from "./SharedRoundColumn";
import { SharedRoundPanel } from "./SharedRoundPanel";
import {
  aRoundInHand,
  aStoryFreshness,
  STORY_COMPLETE,
  STORY_CROWDED,
  STORY_JUST_SHARED,
  STORY_SHARED,
  STORY_UNSIGNED,
  STORY_UNSIGNED_COMPLETE,
  STORY_UNSIGNED_HALF,
} from "./testing/fixtures";

const PDF = storyPdf(4);
const SAVED = {
  id: "guardado",
  name: STORY_SHARED.documentName,
  path: `/home/marta/Documentos/${STORY_SHARED.documentName}`,
};

interface ShareProps {
  round?: SharedRound;
  /** Con «Enlace creado» delante. */
  created?: boolean;
  saved?: boolean;
  /** Con la pregunta de dejar de compartir delante. */
  stopping?: boolean;
  /** Por qué no se ha podido dejar de compartir. */
  stopFailure?: NamedFailure | null;
  /** De cuándo es lo que se ve. */
  freshness?: RoundFreshnessProps;
  /** Otra pestaña abierta, de un documento que te mandan. */
  another?: boolean;
}

function Share({
  round = STORY_SHARED,
  created = false,
  saved = false,
  stopping = false,
  stopFailure = null,
  freshness = aStoryFreshness(),
  another = false,
}: ShareProps) {
  const [announcing, setAnnouncing] = useState(created);
  const [asking, setAsking] = useState(stopping);
  const [copied, setCopied] = useState(false);
  const [kept, setKept] = useState(saved ? SAVED : null);
  const inHand = asOrganizer(aRoundInHand({ round, life: round.expired ? "expired" : "open" }, 0));
  const open = !round.expired && !isComplete(round);
  const tabs = [
    { id: round.id, name: round.documentName },
    ...(another ? [{ id: "acta", name: "Acta de la junta.pdf" }] : []),
  ].map((tab) => ({
    ...tab,
    badge: "Unsigned" as const,
    modified: null,
    placement: null,
    remembered: false,
    shared: true,
  }));
  return (
    <>
      <MainWindow
        menuAnchor="header"
        onOpenPreferences={fn()}
        onOpenAbout={fn()}
        tabs={
          <DocumentTabs
            tabs={tabs}
            activeId={round.id}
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
              <SharedRoundColumn
                inHand={inHand}
                onStopWaiting={fn()}
                freshness={freshness}
                owner={{
                  action: <RoundOwnerMenu onStopSharing={() => setAsking(true)} />,
                  foot: open && (
                    <RoundShareFoot
                      leads={isNobodyElseSigned(round)}
                      copied={copied}
                      mailNotOpened={false}
                      onCopy={() => setCopied(true)}
                      onMail={fn()}
                    />
                  ),
                }}
              />
            }
          >
            <DocumentViewer pdf={PDF} placement={null} onOpen={fn()} />
          </RoundFrame>
        }
        panel={
          <SharedRoundPanel
            inHand={inHand}
            onCheck={fn()}
            whenComplete={
              <RoundSaveFoot
                saved={kept}
                saving={false}
                failure={null}
                onSave={() => setKept(SAVED)}
                onOpen={fn()}
              />
            }
          >
            {null}
          </SharedRoundPanel>
        }
      />
      {announcing && (
        <RoundCreatedDialog
          expiresAt={round.expiresAt}
          copied={copied}
          mailNotOpened={false}
          onCopy={() => setCopied(true)}
          onMail={fn()}
          onClose={() => setAnnouncing(false)}
        />
      )}
      {asking && (
        <RoundStopDialog
          complete={isComplete(round)}
          stage="asking"
          failure={stopFailure}
          onConfirm={fn()}
          onBack={() => setAsking(false)}
        />
      )}
    </>
  );
}

const meta = {
  title: "Pantallas/Firma/Firma conjunta/3 · Lo compartes tú",
  component: Share,
  parameters: {
    docs: {
      description: {
        component: [
          "Seguir un documento que compartes: quién ha firmado, volver a mandar el mensaje, dejar de compartirlo y, al final, guardar el PDF firmado.",
          "Úsala en `MainWindow`, en la pestaña del documento compartido, con la columna de quien organiza a la izquierda.",
          "No enseñes el mensaje ni «Dejar de compartir…» a quien no lo organiza.",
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
} satisfies Meta<typeof Share>;

export default meta;

type Story = StoryObj<typeof meta>;

export const JustShared: Story = {
  name: "1 · Has firmado y mandas el enlace",
  args: { round: STORY_JUST_SHARED, created: true },
};
export const Waiting: Story = { name: "2 · Van firmando" };
export const Updating: Story = {
  name: "2 · Pulsas «Actualizar»",
  args: { freshness: aStoryFreshness("updating") },
};
export const Yesterday: Story = {
  name: "2 · Lo que ves no es de hoy",
  args: { freshness: aStoryFreshness(null, 1) },
};
export const UpdatedOffline: Story = {
  name: "Problema · sin conexión al actualizar",
  args: { freshness: aStoryFreshness("offline") },
};
export const NotUpdated: Story = {
  name: "Problema · no se ha podido actualizar",
  args: { freshness: aStoryFreshness("failed") },
};
export const Complete: Story = {
  name: "3 · Han firmado todos",
  args: { round: STORY_COMPLETE },
};
export const Saved: Story = {
  name: "4 · Guardado",
  args: { round: STORY_COMPLETE, saved: true },
};
export const Stopping: Story = { name: "Dejar de compartir", args: { stopping: true } };
export const StoppingComplete: Story = {
  name: "Dejar de compartir, firmado por todos",
  args: { round: STORY_COMPLETE, stopping: true },
};
export const StoppingOutOfReach: Story = {
  name: "Dejar de compartir, con otra cuenta u otro cliente de Google",
  args: {
    stopping: true,
    stopFailure: {
      situation: "driveFolderOutOfReach",
      detail: "404 Not Found",
      attemptsLeft: null,
    },
  },
};
export const Expired: Story = {
  name: "Ha caducado",
  args: { round: { ...STORY_SHARED, expired: true } },
};
export const Unsigned: Story = {
  name: "Sin firmar tú · 1 · Nadie ha firmado",
  args: { round: STORY_UNSIGNED },
};
export const UnsignedWaiting: Story = {
  name: "Sin firmar tú · 2 · Van firmando",
  args: { round: STORY_UNSIGNED_HALF },
};
export const UnsignedComplete: Story = {
  name: "Sin firmar tú · 3 · Han firmado todos",
  args: { round: STORY_UNSIGNED_COMPLETE },
};
export const UnsignedSaved: Story = {
  name: "Sin firmar tú · 4 · Guardado",
  args: { round: STORY_UNSIGNED_COMPLETE, saved: true },
};
export const UnsignedExpired: Story = {
  name: "Sin firmar tú · Ha caducado",
  args: { round: { ...STORY_UNSIGNED, expired: true } },
};
export const Crowded: Story = { name: "Con diez personas", args: { round: STORY_CROWDED } };
export const TwoTabs: Story = {
  name: "Dos documentos: el tuyo y uno que te mandan",
  args: { another: true },
};
