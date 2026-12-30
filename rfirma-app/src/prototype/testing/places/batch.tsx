//! PROTOTIPO desechable: la firma en lote real, con su lista, su visor y su panel, y un avance simulado al firmar.

import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { fn } from "storybook/test";
import { NO_PAGE_SETS } from "../../../placement/pageSets";
import { placementStateOf } from "../../../placement/testing/fixtures";
import { MassSigningCenter } from "../../../signing/MassSigningCenter";
import { MassSigningResult } from "../../../signing/MassSigningResult";
import { batchDestinationOf } from "../../../signing/massSigning";
import { NO_PREVIOUS_SIGNATURES } from "../../../signing/previousSignatures";
import { SigningPanel } from "../../../signing/SigningPanel";
import {
  aCertificateSection,
  aRubricSection,
  aSigningSection,
  aStoryMassSigningList,
  aStoryMassSigningRun,
  aVisibleSignatureSection,
  type StoryMassSigningMoment,
} from "../../../signing/testing/fixtures";
import { DEFAULT_VISIBLE_SIGNATURE } from "../../../signing/visibleSignature";
import { DocumentViewer } from "../../../viewer/DocumentViewer";
import { storyPdf } from "../../../viewer/testing/storyPdf";
import { certificateOf, MARTA, useWait } from "../ronda/model";
import { NativePin } from "../ronda/pieces";

const RECT = { x0: 340, y0: 60, x1: 540, y1: 140 };
const SETS = { ...NO_PAGE_SETS, these: { only: [2] } };
const LIST = aStoryMassSigningList();
export const BATCH_TOTAL = LIST.documents.length;

export function BatchDocument({
  moment,
  onMoment,
  frame,
}: {
  moment: StoryMassSigningMoment;
  onMoment: (moment: StoryMassSigningMoment) => void;
  frame: (parts: { center: ReactNode; panel: ReactNode; children: ReactNode }) => ReactNode;
}) {
  const { t } = useTranslation();
  const [marks, setMarks] = useState<Readonly<Record<string, boolean>>>({});
  const [chosen, setChosen] = useState(LIST.documents[0]?.id ?? null);
  const [pin, setPin] = useState(false);
  useWait(moment === "signing" ? 5 : null, () => onMoment("result"));
  const list = {
    ...LIST,
    documents: LIST.documents.map((row) => ({ ...row, included: marks[row.id] ?? row.included })),
  };
  const marked = list.documents.filter((row) => row.included).length;
  const row = list.documents.find(({ id }) => id === chosen) ?? null;
  const run = aStoryMassSigningRun(moment);
  const certificate = certificateOf(MARTA);
  return frame({
    center: (
      <MassSigningCenter
        list={list}
        chosen={row}
        onChoose={setChosen}
        onAdd={fn()}
        onMark={(ids, included) =>
          setMarks((was) => ({ ...was, ...Object.fromEntries(ids.map((id) => [id, included])) }))
        }
        run={run}
        onStop={() => onMoment("stopped")}
        viewer={
          <DocumentViewer
            key={chosen}
            pdf={storyPdf(row?.pages ?? 4)}
            placement={row?.pagesUnresolved ? null : { rect: RECT, pages: { only: [2] } }}
            onMove={fn()}
            onTrace={fn()}
            onOpen={fn()}
          />
        }
      />
    ),
    panel:
      run.kind === "finished" ? (
        <MassSigningResult
          report={run.report}
          onOpenFolder={fn()}
          onSignOthers={() => onMoment("review")}
          onRetry={fn()}
        />
      ) : (
        <SigningPanel
          document={{
            id: "mass-signing",
            name: t("massSigning.tab", { count: BATCH_TOTAL }),
            sizeBytes: null,
          }}
          previousSignatures={NO_PREVIOUS_SIGNATURES}
          certificate={aCertificateSection({
            kind: "chosen",
            certificate,
            certificates: [certificate],
          })}
          signature={aVisibleSignatureSection({ ...DEFAULT_VISIBLE_SIGNATURE, enabled: true })}
          placementState={placementStateOf({ rect: RECT, sets: SETS, mode: "these", pageCount: 5 })}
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
            sign: () => setPin(true),
          })}
          failure={null}
        />
      ),
    children: pin && (
      <NativePin
        onAccept={() => {
          setPin(false);
          onMoment("signing");
        }}
        onCancel={() => setPin(false)}
      />
    ),
  });
}
