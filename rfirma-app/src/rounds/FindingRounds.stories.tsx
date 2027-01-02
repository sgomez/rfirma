//! Las historias de encontrar las firmas conjuntas en marcha en la ventana entera: en el menú «Abrir», en el centro sin nada abierto y con los avisos de que alguien ha firmado y de que ya han firmado todos.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { fn } from "storybook/test";
import { WRITABLE_DESTINATION } from "../../.storybook/decorators/signingPanel";
import { DocumentTabs } from "../documents/DocumentTabs";
import type { DocumentInHand } from "../documents/document";
import { storyRecents } from "../documents/testing/fixtures";
import { Welcome } from "../documents/Welcome";
import { placementStateOf } from "../placement/testing/fixtures";
import { MainWindow } from "../shell/MainWindow";
import { NO_PREVIOUS_SIGNATURES } from "../signing/previousSignatures";
import { SigningPanel } from "../signing/SigningPanel";
import {
  aCertificateSection,
  aDestinationSection,
  aRubricSection,
  aSigningSection,
  aVisibleSignatureSection,
} from "../signing/testing/fixtures";
import { DEFAULT_VISIBLE_SIGNATURE } from "../signing/visibleSignature";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";
import { RoundFrame } from "./RoundFrame";
import { RoundsInMenu, RoundsSection } from "./RoundRows";
import { RoundToast } from "./RoundToast";
import type { RememberedRound } from "./round";
import { SharedRoundColumn } from "./SharedRoundColumn";
import { SharedRoundPanel } from "./SharedRoundPanel";
import { aRoundInHand, aStoryFreshness, STORY_CERTIFICATE, STORY_SHARED } from "./testing/fixtures";
import { STORY_REMEMBERED } from "./testing/remembered";

const PDF = storyPdf(4);
const OWN = "Solicitud de subvención.pdf";

interface FindProps {
  rounds?: readonly RememberedRound[];
  /** Las que han cambiado desde que se abrieron. */
  news?: readonly string[];
  /** Lo que hay abierto: un PDF suyo o el documento compartido. */
  open?: typeof OWN | "contrato" | null;
  /** Sin bienvenida ni recientes. */
  bare?: boolean;
  toast?: string | null;
}

function tabOf(open: string): DocumentInHand {
  const shared = open === STORY_SHARED.id;
  return {
    id: open,
    name: shared ? STORY_SHARED.documentName : open,
    badge: "Unsigned",
    modified: null,
    placement: null,
    remembered: !shared,
    shared,
  };
}

const STORY_AS_ORGANIZER = aRoundInHand({}, 0);

function Find({
  rounds: initial = STORY_REMEMBERED.slice(0, 3),
  news = [],
  open: initiallyOpen = null,
  bare = false,
  toast: initialToast = null,
}: FindProps) {
  const [open, setOpen] = useState<string | null>(initiallyOpen);
  const [toast, setToast] = useState(initialToast);
  const [known, setKnown] = useState(initial);
  const show = (id: string) => {
    if (id === STORY_SHARED.id) setOpen(id);
    setToast(null);
  };
  const list = {
    rounds: known.map((round) => ({ ...round, news: news.includes(round.id) })),
    onSelect: show,
    onRemove: (id: string) => setKnown(known.filter((round) => round.id !== id)),
  };
  const recents = bare ? [] : storyRecents;
  const shared = open === STORY_SHARED.id;
  const viewer = (
    <DocumentViewer
      pdf={open === null ? null : PDF}
      placement={null}
      onOpen={fn()}
      onOpenFolder={fn()}
      onOpenLink={fn()}
      underDropZone={<RoundsSection {...list} />}
    />
  );
  const welcome = (
    <Welcome
      recents={recents}
      beforeRecents={<RoundsSection {...list} />}
      rememberActivity
      showWelcome
      onShowWelcomeChange={fn()}
      onOpen={fn()}
      onOpenFolder={fn()}
      onOpenLink={fn()}
      onOpenStatus={fn()}
      onSelectRecent={fn()}
      onClearRecents={fn()}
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
            tabs={open === null ? [] : [tabOf(open)]}
            activeId={open}
            recents={recents}
            roundsInMenu={<RoundsInMenu {...list} />}
            onActivate={fn()}
            onClose={() => setOpen(null)}
            onOpen={fn()}
            onSelectRecent={fn()}
            onClearRecents={fn()}
          />
        }
        viewer={
          open === null && !bare ? (
            welcome
          ) : (
            <RoundFrame
              column={
                shared ? (
                  <SharedRoundColumn
                    inHand={STORY_AS_ORGANIZER}
                    onStopWaiting={fn()}
                    freshness={aStoryFreshness()}
                  />
                ) : null
              }
            >
              {viewer}
            </RoundFrame>
          )
        }
        panel={
          shared ? (
            <SharedRoundPanel inHand={STORY_AS_ORGANIZER} onCheck={fn()}>
              {null}
            </SharedRoundPanel>
          ) : open === OWN ? (
            <OwnPanel />
          ) : null
        }
      />
      {toast !== null && (
        <RoundToast
          action={{ label: "Ver", run: () => show(STORY_SHARED.id) }}
          onDismiss={() => setToast(null)}
        >
          {toast}
        </RoundToast>
      )}
    </>
  );
}

function OwnPanel() {
  return (
    <SigningPanel
      document={{ id: OWN, name: OWN, sizeBytes: 2_400_000 }}
      previousSignatures={NO_PREVIOUS_SIGNATURES}
      certificate={aCertificateSection({
        kind: "chosen",
        certificate: STORY_CERTIFICATE,
        certificates: [STORY_CERTIFICATE],
      })}
      signature={aVisibleSignatureSection(DEFAULT_VISIBLE_SIGNATURE)}
      placementState={placementStateOf({ viewedPage: 1, pageCount: 4 })}
      rubric={aRubricSection()}
      destination={aDestinationSection(WRITABLE_DESTINATION)}
      signing={aSigningSection()}
      failure={null}
      onOpenHelp={fn()}
    />
  );
}

const meta = {
  title: "Pantallas/Firma/Firma conjunta/5 · Encuentras las que tienes en marcha",
  component: Find,
  parameters: {
    docs: {
      description: {
        component: [
          "Dónde se encuentran las firmas conjuntas: en el menú «Abrir», entre las formas de abrir y los recientes, y en el centro sin nada abierto.",
          "Úsala en `MainWindow`: las filas son las mismas en los dos sitios, y en Linux las pinta la barra de título.",
          "No le pongas la × a las que la persona sigue compartiendo: esas salen con «Dejar de compartir…».",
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
} satisfies Meta<typeof Find>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Afternoon: Story = {
  name: "1 · Vuelves por la tarde",
  args: { news: ["contrato"] },
};

export const Listing: Story = {
  name: "2 · Miras cómo van",
  args: { news: ["contrato"], open: OWN },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Más formas de abrir" }));
  },
};

export const Closing: Story = {
  name: "3 · Con uno abierto: cierra la pestaña y búscalo",
  args: { open: "contrato" },
};

export const Meanwhile: Story = {
  name: "4 · Alguien firma mientras haces otra cosa",
  args: {
    open: OWN,
    news: ["contrato"],
    toast: "Luis Peña ha firmado Contrato de arrendamiento.pdf",
  },
};

export const Bare: Story = {
  name: "5 · Sin bienvenida ni recientes",
  args: { bare: true, news: ["contrato"] },
};

export const Every: Story = {
  name: "6 · Todos los estados",
  args: { rounds: STORY_REMEMBERED },
};

export const Unused: Story = {
  name: "7 · Si nunca usas la firma conjunta",
  args: { rounds: [] },
};

export const Completed: Story = {
  name: "8 · Ya han firmado todos",
  args: {
    open: OWN,
    news: ["contrato"],
    toast: "Ya han firmado todos Contrato de arrendamiento.pdf. Guarda tu copia.",
  },
};
