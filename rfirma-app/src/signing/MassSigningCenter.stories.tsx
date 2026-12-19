//! Las historias de la Firma masiva en la ventana entera: revisar en la vista única, ficheros sueltos, firmando, el resultado, la lista detenida y cerrar firmando.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { fn } from "storybook/test";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import { NO_PAGE_SETS, type PageSets } from "../placement/pageSets";
import { placementStateOf } from "../placement/testing/fixtures";
import { MainWindow } from "../shell/MainWindow";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";
import { MassSigningCenter } from "./MassSigningCenter";
import { MassSigningCloseDialog } from "./MassSigningCloseDialog";
import { MassSigningResult } from "./MassSigningResult";
import { batchDestinationOf, type MassSigningList } from "./massSigning";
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
const ON_PAGE_TWO: PageSets = { ...NO_PAGE_SETS, these: { only: [2] } };
const ON_THE_LAST: PageSets = { ...NO_PAGE_SETS, these: { relative: "-1" } };

interface BatchProps {
  example?: string;
  last?: boolean;
  loose?: boolean;
  moment?: StoryMassSigningMoment;
  closing?: boolean;
  /** La subcarpeta que arranca desmarcada. */
  leftOut?: string;
}

function listFor(last: boolean, loose: boolean): MassSigningList {
  const list = aStoryMassSigningList(last);
  if (!loose) return list;
  return {
    ...list,
    documents: list.documents.slice(0, 4).map((row) => ({ ...row, folder: null })),
  };
}

function Batch({
  example = "Contrato-001.pdf",
  last = false,
  loose = false,
  moment = "review",
  closing = false,
  leftOut,
}: BatchProps) {
  const { t } = useTranslation();
  const [marks, setMarks] = useState<Readonly<Record<string, boolean>>>({});
  const base = listFor(last, loose);
  const list = {
    ...base,
    documents: base.documents.map((row) => ({
      ...row,
      included:
        row.id in marks
          ? (marks[row.id] ?? false)
          : row.included && !(leftOut !== undefined && row.folder?.endsWith(`/${leftOut}`)),
    })),
  };
  const marked = list.documents.filter((row) => row.included).length;
  const [chosen, setChosen] = useState(
    () => list.documents.find((row) => row.name === example)?.id ?? null,
  );
  const chosenRow = list.documents.find((row) => row.id === chosen) ?? null;
  const pageCount = chosenRow?.pages ?? 4;
  const longest = Math.max(...list.documents.map((row) => row.pages ?? 0));
  const tab = t("massSigning.tab", { count: list.documents.length });
  const run = aStoryMassSigningRun(moment);
  const sets = last ? ON_THE_LAST : ON_PAGE_TWO;
  const pages = last ? { only: [pageCount] } : { only: [2] };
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
            chosen={chosenRow}
            onChoose={setChosen}
            onAdd={fn()}
            onMark={(ids, included) =>
              setMarks((was) => ({
                ...was,
                ...Object.fromEntries(ids.map((id) => [id, included])),
              }))
            }
            run={run}
            onStop={fn()}
            viewer={
              <DocumentViewer
                key={chosen}
                pdf={storyPdf(pageCount)}
                placement={chosenRow?.pagesUnresolved ? null : { rect: RECT, pages }}
                onMove={fn()}
                onTrace={fn()}
                onOpen={fn()}
              />
            }
          />
        }
        panel={
          run.kind === "finished" ? (
            <MassSigningResult
              report={run.report}
              onOpenFolder={fn()}
              onSignOthers={fn()}
              onRetry={fn()}
            />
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
              placementState={placementStateOf({
                rect: RECT,
                sets,
                mode: "these",
                pageCount: longest,
              })}
              rubric={aRubricSection()}
              destination={{
                value: batchDestinationOf(list, {
                  besideEach: t("massSigning.besideEach"),
                  signedName: t("massSigning.signedName"),
                  signedNameInFolder: t("massSigning.signedNameInFolder"),
                }),
              }}
              signing={aSigningSection({
                running: run.kind === "signing",
                label: t("massSigning.signCount", { count: marked }),
                disabled: marked === 0,
              })}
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
          "La pestaña de la Firma masiva en una sola vista: la lista agrupada por subcarpeta, con el estado de cada fila en una palabra, y a su derecha el documento de la fila elegida, donde se coloca el recuadro para todos. Firmando y en el resultado, la lista ocupa todo el centro.",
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
} satisfies Meta<typeof Batch>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Review: Story = { name: "Revisar" };

export const ReviewOnAnAnnex: Story = {
  name: "Revisar, con un anexo que no tiene la página",
  args: { example: "Anexo-002.pdf" },
};

export const LastPageOnAnAnnex: Story = {
  name: "Revisar, en la última página",
  args: { example: "Anexo-002.pdf", last: true },
};

export const SubfolderLeftOut: Story = {
  name: "Revisar, con una subcarpeta fuera",
  args: { leftOut: "febrero" },
};

export const LooseFiles: Story = { name: "Ficheros sueltos", args: { loose: true } };

export const Signing: Story = { name: "Firmando", args: { moment: "signing" } };

export const Result: Story = { name: "Resultado", args: { moment: "result" } };

export const Stopped: Story = { name: "Detenida", args: { moment: "stopped" } };

export const CloseWhileSigning: Story = {
  name: "Cerrar firmando",
  args: { moment: "signing", closing: true },
};
