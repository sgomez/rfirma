//! Las historias de recibir un enlace en la ventana entera: pegar el mensaje, el documento compartido en su pestaña y sus tropiezos.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import { Welcome } from "../documents/Welcome";
import { MainWindow } from "../shell/MainWindow";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";
import { OpenLinkDialog } from "./OpenLinkDialog";
import type { RoundLife } from "./RoundColumn";
import { RoundFrame } from "./RoundFrame";
import { RoundsInMenu, RoundsSection } from "./RoundRows";
import type { RememberedRound, SharedRound } from "./round";
import { SharedRoundColumn } from "./SharedRoundColumn";
import { SharedRoundPanel } from "./SharedRoundPanel";
import { aPastedLink, STORY_LINK, STORY_SHARED } from "./testing/fixtures";
import { aRememberedRound } from "./testing/remembered";
import type { PastedLink } from "./usePastedLink";

const PDF = storyPdf(4);

interface ReceiveProps {
  /** Lo pegado, con el diálogo delante. */
  link?: PastedLink;
  /** El documento compartido que hay abierto. */
  round?: SharedRound;
  life?: RoundLife;
  /** Las que hay en la lista. */
  known?: readonly RememberedRound[];
}

function Receive({ link, round, life = "open", known = [] }: ReceiveProps) {
  const list = { rounds: known, onSelect: fn(), onRemove: fn() };
  return (
    <>
      <MainWindow
        menuAnchor="header"
        onOpenPreferences={fn()}
        onOpenAbout={fn()}
        tabs={
          <DocumentTabs
            tabs={
              round
                ? [
                    {
                      id: round.id,
                      name: round.documentName,
                      badge: "Unsigned",
                      modified: null,
                      placement: null,
                      remembered: false,
                      shared: true,
                    },
                  ]
                : []
            }
            activeId={round?.id ?? null}
            recents={storyRecents}
            roundsInMenu={<RoundsInMenu {...list} />}
            onActivate={fn()}
            onClose={fn()}
            onOpen={fn()}
            onSelectRecent={fn()}
            onClearRecents={fn()}
          />
        }
        viewer={
          round ? (
            <RoundFrame column={<SharedRoundColumn round={round} life={life} />}>
              <DocumentViewer pdf={PDF} placement={null} onOpen={fn()} />
            </RoundFrame>
          ) : (
            <Welcome
              recents={storyRecents}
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
          )
        }
        panel={round ? <SharedRoundPanel round={round} life={life} /> : null}
      />
      {link && <OpenLinkDialog link={link} onClose={fn()} />}
    </>
  );
}

const meta = {
  title: "Pantallas/Firma/Firma conjunta/2 · Te llega un enlace",
  component: Receive,
  parameters: {
    docs: {
      description: {
        component: [
          "Recibir un enlace: el diálogo donde se pega el mensaje entero y el documento compartido en su pestaña, con cómo va a la izquierda.",
          "Úsala en `MainWindow`: el diálogo se abre desde «Enlace…» en el menú «Abrir» o desde la zona de soltar.",
          "No le pongas al diálogo un botón de aceptar: el documento se abre en cuanto se reconoce el enlace.",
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
} satisfies Meta<typeof Receive>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Start: Story = { name: "1 · Abres rFirma (empieza aquí)" };

export const Link: Story = { name: "2 · Pegas el mensaje", args: { link: aPastedLink() } };

export const Opening: Story = {
  name: "2 · Se abre",
  args: { link: { ...aPastedLink(STORY_LINK), stage: { kind: "opening" } } },
};

export const Document: Story = { name: "3 · Ves el documento", args: { round: STORY_SHARED } };

export const Later: Story = {
  name: "8 · Vuelves otro día: está en «Firmas conjuntas»",
  args: {
    known: [aRememberedRound(STORY_SHARED.documentName, { status: "signedByAll", missing: 0 })],
  },
};

export const Cut: Story = {
  name: "Problema · el enlace está cortado",
  args: { link: aPastedLink(STORY_LINK.slice(0, 52), "roundLinkCut") },
};

export const NoLink: Story = {
  name: "Problema · lo pegado no lleva enlace",
  args: { link: aPastedLink("¿Has podido firmar ya?", "roundLinkMissing") },
};

export const Gone: Story = {
  name: "Problema · el enlace ya no funciona",
  args: { link: aPastedLink(STORY_LINK, "roundLinkGone") },
};

export const Offline: Story = {
  name: "Problema · sin conexión al abrir",
  args: { link: aPastedLink(STORY_LINK, "driveUnreachable") },
};

export const Stopped: Story = {
  name: "Problema · han dejado de compartirlo",
  args: { round: STORY_SHARED, life: "noLongerShared" },
};

export const Expired: Story = {
  name: "Problema · ha caducado",
  args: { round: { ...STORY_SHARED, expired: true }, life: "expired" },
};
