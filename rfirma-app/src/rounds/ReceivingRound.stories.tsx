//! Las historias de recibir un enlace en la ventana entera: pegar el mensaje, el documento compartido en su pestaña y sus tropiezos.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import { Welcome } from "../documents/Welcome";
import { placementStateOf } from "../placement/testing/fixtures";
import { MainWindow } from "../shell/MainWindow";
import type { Certificate } from "../signing/certificate";
import { SigningPanel } from "../signing/SigningPanel";
import {
  aCertificateSection,
  aRubricSection,
  aSigningSection,
  aVisibleSignatureSection,
} from "../signing/testing/fixtures";
import { DEFAULT_VISIBLE_SIGNATURE } from "../signing/visibleSignature";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";
import { OpenLinkDialog } from "./OpenLinkDialog";
import { RoundFrame } from "./RoundFrame";
import type { RoundFreshnessProps } from "./RoundFreshness";
import { RoundsInMenu, RoundsSection } from "./RoundRows";
import { RoundSaveFoot } from "./RoundSaveFoot";
import { RoundSigningLead } from "./RoundSigningLead";
import { RoundWho } from "./RoundWho";
import type { RememberedRound } from "./round";
import { isWhoSettled, type RoundInHand, rivalIn } from "./roundInHand";
import { SharedRoundColumn } from "./SharedRoundColumn";
import { SharedRoundPanel } from "./SharedRoundPanel";
import {
  aPastedLink,
  aRoundInHand,
  aStoryFreshness,
  STORY_BUSY,
  STORY_COMPLETE,
  STORY_GUEST_CERTIFICATE,
  STORY_LINK,
  STORY_NICKNAMED,
  STORY_NICKNAMED_CERTIFICATE,
  STORY_ONLY_ONE_LEFT,
  STORY_SHARED,
  STORY_SIGNED_BY_GUEST,
} from "./testing/fixtures";
import { aRememberedRound } from "./testing/remembered";
import type { PastedLink } from "./usePastedLink";

const PDF = storyPdf(4);

interface ReceiveProps {
  /** Lo pegado, con el diálogo delante. */
  link?: PastedLink;
  /** El documento compartido que hay abierto. */
  inHand?: RoundInHand;
  /** De cuándo es lo que se ve de él. */
  freshness?: RoundFreshnessProps;
  certificate?: Certificate;
  /** Las que hay en la lista. */
  known?: readonly RememberedRound[];
}

function Receive({
  link,
  inHand,
  freshness = aStoryFreshness(),
  certificate = STORY_GUEST_CERTIFICATE,
  known = [],
}: ReceiveProps) {
  const round = inHand?.round;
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
          inHand ? (
            <RoundFrame
              column={
                <SharedRoundColumn inHand={inHand} onStopWaiting={fn()} freshness={freshness} />
              }
            >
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
        panel={
          inHand ? (
            <SharedRoundPanel
              inHand={inHand}
              onCheck={fn()}
              whenComplete={
                <RoundSaveFoot
                  saved={null}
                  saving={false}
                  failure={null}
                  onSave={fn()}
                  onOpen={fn()}
                />
              }
            >
              <SigningPanel
                document={{ id: inHand.round.id, name: inHand.round.documentName, sizeBytes: null }}
                previousSignatures={inHand.round.signatures}
                certificate={aCertificateSection({
                  kind: "chosen",
                  certificate,
                  certificates: [certificate],
                })}
                signature={aVisibleSignatureSection(DEFAULT_VISIBLE_SIGNATURE)}
                placementState={placementStateOf({ pageCount: 4 })}
                rubric={aRubricSection()}
                destination={null}
                lead={
                  <>
                    <RoundSigningLead notice={inHand.notice} />
                    <RoundWho inHand={inHand} onChoose={fn()} />
                  </>
                }
                onlyLead={!isWhoSettled(inHand)}
                failure={null}
                signing={aSigningSection({
                  running: inHand.step !== null,
                  disabled: rivalIn(inHand) !== null,
                })}
              />
            </SharedRoundPanel>
          ) : null
        }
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
          "Recibir un enlace: el diálogo donde se pega el mensaje entero y el documento compartido en su pestaña, con cómo va y lo que se espera a la izquierda y tu firma a la derecha.",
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

export const Asking: Story = {
  name: "3 · Ves el documento y te pregunta quién eres",
  args: {
    inHand: aRoundInHand({ round: STORY_NICKNAMED }, null),
    certificate: STORY_NICKNAMED_CERTIFICATE,
  },
};

export const Chosen: Story = {
  name: "3 · Has dicho quién eres",
  args: {
    inHand: aRoundInHand({ round: STORY_NICKNAMED }),
    certificate: STORY_NICKNAMED_CERTIFICATE,
  },
};

export const OnlyOneLeft: Story = {
  name: "3 · Solo faltas tú: no pregunta",
  args: { inHand: aRoundInHand({ round: STORY_ONLY_ONE_LEFT }) },
};

export const Turn: Story = {
  name: "4 · Esperas turno",
  args: { inHand: aRoundInHand({ step: "waitingForTurn" }) },
};

export const Pin: Story = {
  name: "5 · Pones el PIN",
  args: { inHand: aRoundInHand({ step: "signing" }) },
};

export const Sending: Story = {
  name: "6 · Se envía la firma",
  args: { inHand: aRoundInHand({ step: "sending" }) },
};

export const Signed: Story = {
  name: "7 · Has firmado, faltan otros",
  args: { inHand: aRoundInHand({ round: STORY_SIGNED_BY_GUEST }) },
};

const GUEST_HAS_SIGNED = aRoundInHand({ round: STORY_SIGNED_BY_GUEST });

export const Updating: Story = {
  name: "7 · Pulsas «Actualizar»",
  args: { inHand: GUEST_HAS_SIGNED, freshness: aStoryFreshness("updating") },
};

export const Yesterday: Story = {
  name: "7 · Lo que ves no es de hoy",
  args: { inHand: GUEST_HAS_SIGNED, freshness: aStoryFreshness(null, 1) },
};

export const UpdatedOffline: Story = {
  name: "Problema · sin conexión al actualizar",
  args: { inHand: GUEST_HAS_SIGNED, freshness: aStoryFreshness("offline") },
};

export const NotUpdated: Story = {
  name: "Problema · no se ha podido actualizar",
  args: { inHand: GUEST_HAS_SIGNED, freshness: aStoryFreshness("failed") },
};

export const Complete: Story = {
  name: "9 · Han firmado todos",
  args: { inHand: aRoundInHand({ round: STORY_COMPLETE }) },
};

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

export const Outdated: Story = {
  name: "Problema · hace falta un rFirma más nuevo",
  args: { link: aPastedLink(STORY_LINK, "roundNeedsNewerApp") },
};

export const Offline: Story = {
  name: "Problema · sin conexión al abrir",
  args: { link: aPastedLink(STORY_LINK, "driveUnreachable") },
};

export const Busy: Story = {
  name: "Problema · otra persona está firmando",
  args: { inHand: aRoundInHand({ round: STORY_BUSY }) },
};

export const Free: Story = {
  name: "Problema · otra persona estaba firmando y ha terminado",
  args: { inHand: aRoundInHand({ notice: { kind: "canSign" } }) },
};

export const NotCounted: Story = {
  name: "Problema · hay que volver a firmar",
  args: {
    inHand: aRoundInHand({
      notice: { kind: "notCounted", why: "late", overtakenBy: "Luis Peña" },
    }),
  },
};

export const OfflineTurn: Story = {
  name: "Problema · sin conexión al firmar",
  args: { inHand: aRoundInHand({ notice: { kind: "offline" } }) },
};

export const OfflineSending: Story = {
  name: "Problema · sin conexión al enviar la firma",
  args: { inHand: aRoundInHand({ notice: { kind: "inDoubt" } }) },
};

export const Stopped: Story = {
  name: "Problema · han dejado de compartirlo",
  args: { inHand: aRoundInHand({ life: "noLongerShared" }) },
};

export const Expired: Story = {
  name: "Problema · ha caducado",
  args: { inHand: aRoundInHand({ round: { ...STORY_SHARED, expired: true } }) },
};
