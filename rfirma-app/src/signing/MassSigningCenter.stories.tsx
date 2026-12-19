//! Las historias de la Firma masiva en la ventana entera: revisar, la plantilla, firmando, el resultado, la lista detenida y cerrar firmando.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { fn } from "storybook/test";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import type { PlacementBlockState } from "../placement/PlacementBlock";
import { NO_PAGE_SETS, type PageSets } from "../placement/pageSets";
import { placementStateOf } from "../placement/testing/fixtures";
import { MainWindow } from "../shell/MainWindow";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";
import { MassSigningCenter, type MassSigningView } from "./MassSigningCenter";
import { MassSigningCloseDialog } from "./MassSigningCloseDialog";
import { MassSigningResult } from "./MassSigningResult";
import { batchDestinationOf } from "./massSigning";
import { NO_PREVIOUS_SIGNATURES } from "./previousSignatures";
import { SigningPanel } from "./SigningPanel";
import {
  aCertificateSection,
  aRubricSection,
  aSigningSection,
  aStoryMassSigningList,
  aStoryMassSigningRun,
  aVisibleSignatureSection,
  type StoryMassSigningMoment,
} from "./testing/fixtures";
import { PERSONAL_CERTIFICATE } from "./testing/storyReports";
import { DEFAULT_VISIBLE_SIGNATURE } from "./visibleSignature";

const RECT = { x0: 340, y0: 60, x1: 540, y1: 140 };
const ON_PAGE_TWO: PageSets = { ...NO_PAGE_SETS, single: 2 };
const ON_THE_LAST: PageSets = { ...NO_PAGE_SETS, these: { relative: "-1" } };

interface BatchProps {
  view: MassSigningView;
  example?: string;
  last?: boolean;
  moment?: StoryMassSigningMoment;
  closing?: boolean;
}

function placementFor(last: boolean, pageCount: number): PlacementBlockState {
  if (!last) return placementStateOf({ rect: RECT, sets: ON_PAGE_TWO, viewedPage: 2, pageCount });
  const state = placementStateOf({ rect: RECT, sets: ON_THE_LAST, mode: "these", pageCount });
  return state.pagesEcho
    ? { ...state, pagesEcho: { ...state.pagesEcho, inTemplate: true } }
    : state;
}

function Batch({
  view: initial,
  example = "Contrato-001.pdf",
  last = false,
  moment = "review",
  closing = false,
}: BatchProps) {
  const { t } = useTranslation();
  const [view, setView] = useState(initial);
  const list = aStoryMassSigningList(last);
  const [chosen, setChosen] = useState(
    () => list.documents.find((row) => row.name === example)?.id ?? null,
  );
  const templateRow = list.documents.find((row) => row.id === chosen) ?? null;
  const pageCount = templateRow?.pages ?? 4;
  const tab = t("massSigning.tab", { total: list.documents.length });
  const run = aStoryMassSigningRun(moment);
  return (
    <>
      <MainWindow
        menuAnchor="header"
        onOpenPreferences={fn()}
        onOpenAbout={fn()}
        onOpenStatus={fn()}
        onOpenHelp={fn()}
        tabs={
          <DocumentTabs
            tabs={[]}
            activeId={null}
            recents={storyRecents}
            onActivate={fn()}
            onClose={fn()}
            onOpen={fn()}
            onSelectRecent={fn()}
            onClearRecents={fn()}
            massSigning={{
              total: list.documents.length,
              active: true,
              onActivate: fn(),
              onClose: fn(),
            }}
          />
        }
        viewer={
          <MassSigningCenter
            list={list}
            view={view}
            onViewChange={setView}
            templateRow={templateRow}
            onChooseTemplate={setChosen}
            onAdd={fn()}
            run={run}
            onStop={fn()}
            template={
              <DocumentViewer
                key={chosen}
                pdf={storyPdf(pageCount)}
                placement={{ rect: RECT, pages: last ? { only: [pageCount] } : { only: [2] } }}
                onMove={fn()}
                onTrace={fn()}
                onOpen={fn()}
              />
            }
          />
        }
        panel={
          run.kind === "finished" ? (
            <MassSigningResult report={run.report} onOpenFolder={fn()} onSignOthers={fn()} />
          ) : (
            <SigningPanel
              document={{ id: "mass-signing", name: tab, sizeBytes: null }}
              previousSignatures={NO_PREVIOUS_SIGNATURES}
              certificate={aCertificateSection({
                kind: "chosen",
                certificate: PERSONAL_CERTIFICATE,
                certificates: [PERSONAL_CERTIFICATE],
              })}
              signature={aVisibleSignatureSection({ ...DEFAULT_VISIBLE_SIGNATURE, enabled: true })}
              placementState={placementFor(last, pageCount)}
              rubric={aRubricSection()}
              destination={{
                value: batchDestinationOf(list, {
                  besideEach: t("massSigning.besideEach"),
                  signedName: t("massSigning.signedName"),
                }),
              }}
              signing={aSigningSection({ running: run.kind === "signing" })}
              failure={null}
            />
          )
        }
      />
      {closing && <MassSigningCloseDialog onStopAndClose={fn()} onKeepSigning={fn()} />}
    </>
  );
}

const meta = {
  title: "Pantallas/Firma/Firma masiva",
  component: Batch,
  parameters: {
    docs: {
      description: {
        component: [
          "La pestaña de la Firma masiva antes del PIN: «Documentos (N)», con el estado de cada fila en una palabra, y «Plantilla», el visor de un documento del lote donde se coloca el recuadro para todos.",
          "Úsala en la región del visor de `MainWindow` cuando la pestaña de la Firma masiva está delante; el panel es el de firma de siempre.",
          "No pongas cajas de aviso en la lista: el estado va en la fila.",
        ].join("\n\n"),
      },
    },
    layout: "centered",
    // La pestaña de la Firma masiva va en `DocumentTabs`, con el mismo hermano dentro del `tablist`.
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
  args: { view: "documents" },
} satisfies Meta<typeof Batch>;

export default meta;

type Story = StoryObj<typeof meta>;

export const ReviewList: Story = {};

export const Template: Story = { args: { view: "template" } };

export const TemplateOnAnAnnex: Story = { args: { view: "template", example: "Anexo-002.pdf" } };

export const LastPageList: Story = { args: { last: true } };

export const LastPageTemplateOnAnAnnex: Story = {
  args: { view: "template", example: "Anexo-002.pdf", last: true },
};

export const Signing: Story = { args: { moment: "signing" } };

export const Result: Story = { args: { moment: "result" } };

export const Stopped: Story = { args: { moment: "stopped" } };

export const CloseWhileSigning: Story = { args: { moment: "signing", closing: true } };
