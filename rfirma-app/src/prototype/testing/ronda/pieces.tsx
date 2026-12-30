//! PROTOTIPO desechable de la ronda de firmas: el marco de la ventana, el panel de firma con estado y las piezas que comparten las variantes.

import { type ReactNode, useMemo, useState } from "react";
import { fn } from "storybook/test";
import { Badge } from "../../../design-system/Badge";
import { Button } from "../../../design-system/Button";
import { Dialog } from "../../../design-system/Dialog";
import { Icon } from "../../../design-system/icons";
import { DocumentTabs } from "../../../documents/DocumentTabs";
import type { RecentDocument } from "../../../documents/recents";
import { storyRecents } from "../../../documents/testing/fixtures";
import { usePlacement } from "../../../placement/usePlacement";
import { MainWindow } from "../../../shell/MainWindow";
import type { Certificate } from "../../../signing/certificate";
import type { SigningSection } from "../../../signing/flow";
import type { PreviousSignaturesReport } from "../../../signing/previousSignatures";
import { SigningPanel } from "../../../signing/SigningPanel";
import {
  aCertificateSection,
  aDestinationSection,
  aRubricSection,
  aSigningSection,
} from "../../../signing/testing/fixtures";
import { aReport } from "../../../signing/testing/storyReports";
import { DEFAULT_VISIBLE_SIGNATURE } from "../../../signing/visibleSignature";
import { DocumentViewer } from "../../../viewer/DocumentViewer";
import { pageBoundsOnPageOf, standardRectOnPageOf } from "../../../viewer/signatureBox";
import { storyPdf } from "../../../viewer/testing/storyPdf";
import { certificateOf, DOCUMENT, type Person, type SignerState } from "./model";
import "../../../placement/PlacementBlock.css";
import "../../../signing/SigningPanel.css";
import "./ronda.css";

export const signedNameOf = (name: string) => name.replace(/(-firmado)?\.pdf$/, "-firmado.pdf");

export const muted = "rf-text-muted";

export interface RoundTab {
  id: string;
  name: string;
}

export function RoundWindow({
  tabs = [{ id: "doc", name: DOCUMENT }],
  activeTab = tabs[0]?.id ?? null,
  onActivateTab = fn(),
  onOpenLink,
  onCloseTab = fn(),
  onOpen = fn(),
  recents = storyRecents,
  onClearRecents = fn(),
  jointRows,
  onSelectRecent = fn(),
  center,
  panel,
  view = null,
  children,
}: {
  tabs?: readonly RoundTab[];
  activeTab?: string | null;
  onActivateTab?: (id: string) => void;
  onOpenLink?: () => void;
  onCloseTab?: (id: string) => void;
  onOpen?: () => void;
  recents?: readonly RecentDocument[];
  onClearRecents?: () => void;
  /** Las firmas conjuntas, en el menú «Abrir». */
  jointRows?: ReactNode;
  onSelectRecent?: (row: RecentDocument) => void;
  center?: ReactNode;
  panel?: ReactNode;
  view?: ReactNode;
  /** Los diálogos, encima de la ventana. */
  children?: ReactNode;
}) {
  return (
    <div className="ronda-frame">
      <MainWindow
        menuAnchor="header"
        onOpenPreferences={fn()}
        onOpenAbout={fn()}
        view={view}
        tabs={
          <DocumentTabs
            tabs={tabs.map((tab) => ({
              ...tab,
              badge: "Unsigned",
              modified: null,
              placement: null,
              remembered: false,
            }))}
            activeId={activeTab}
            recents={recents}
            onActivate={onActivateTab}
            onClose={onCloseTab}
            onOpen={onOpen}
            onSelectRecent={onSelectRecent}
            onClearRecents={onClearRecents}
            onOpenLink={onOpenLink}
            jointRows={jointRows}
          />
        }
        viewer={center}
        panel={panel ?? null}
      />
      {children}
    </div>
  );
}

const pdf = storyPdf(4);

/** El visor y el panel de firma reales, con la colocación viva y un certificado por equipo. */
export function useSigningParts(owner: Person) {
  const own = useMemo(() => certificateOf(owner), [owner]);
  const [certificate, setCertificate] = useState<Certificate>(own);
  const [signature, setSignature] = useState(DEFAULT_VISIBLE_SIGNATURE);
  const [document] = useState({ placement: null, pageCount: 4 });
  const [measure] = useState(() => ({
    standard: standardRectOnPageOf(pdf),
    bounds: pageBoundsOnPageOf(pdf),
  }));
  const placement = usePlacement({
    document,
    standardRectOn: measure.standard,
    pageBoundsOn: measure.bounds,
  });

  const viewer = (
    <DocumentViewer
      pdf={pdf}
      placement={signature.enabled ? placement.placement : null}
      canPlace={signature.enabled}
      onMove={placement.moveBox}
      onTrace={placement.sealPage}
      onPageChange={placement.viewPage}
      onOpen={fn()}
    />
  );

  const panel = ({
    signing = {},
    lead,
    lastAction,
    previous = aReport([]),
    shared = true,
    name = DOCUMENT,
  }: {
    signing?: Partial<SigningSection>;
    lead?: ReactNode;
    lastAction?: ReactNode;
    previous?: PreviousSignaturesReport;
    /** Compartido, la firma no se guarda en el equipo. */
    shared?: boolean;
    name?: string;
  }) => (
    <SigningPanel
      document={{ id: "round", name, sizeBytes: 2_400_000 }}
      previousSignatures={previous}
      certificate={aCertificateSection(
        { kind: "chosen", certificate, certificates: [own] },
        { choose: setCertificate },
      )}
      signature={{
        value: signature,
        change: (next) => {
          setSignature(next);
          if (next.enabled && placement.placement === null) placement.placeOnViewedPage();
        },
      }}
      placementState={placement}
      rubric={aRubricSection()}
      destination={aDestinationSection({
        folder: "Documentos",
        name: signedNameOf(name),
        writable: true,
      })}
      signing={aSigningSection(signing)}
      failure={null}
      lastAction={lastAction}
      withoutDestination={shared}
      lead={lead}
    />
  );

  return { viewer, panel, certificate };
}

export const Experimental = () => <Badge>Experimental</Badge>;

export function StateMark({ state }: { state: SignerState }) {
  switch (state.kind) {
    case "signed":
      return <Icon name="success" size={16} />;
    case "signing":
      return <Icon name="loading" size={16} />;
    case "missing":
      return <span className="ronda-ring" />;
  }
}

export function stateText(state: SignerState): string {
  switch (state.kind) {
    case "signed":
      return `Firmado, ${state.at}`;
    case "signing":
      return "Firmando…";
    case "missing":
      return "Sin firmar";
  }
}

export const Trouble = ({ children }: { children: ReactNode }) => (
  <span className="rf-caption ronda-trouble" role="alert">
    {children}
  </span>
);

/** El PIN lo pide una ventana del sistema: aquí solo ocupa su sitio. */
export function NativePin({ onAccept, onCancel }: { onAccept: () => void; onCancel: () => void }) {
  return (
    <Dialog label="PIN" className="ronda-native" onClose={onCancel}>
      <div className="ronda-block ronda-block--loose">
        <span className={`rf-caption ${muted}`}>Ventana del sistema (simulada)</span>
        <label className="rf-label" htmlFor="ronda-pin">
          PIN
        </label>
        <input id="ronda-pin" className="rf-input" type="password" autoComplete="off" />
        <div className="ronda-dialog__actions">
          <Button onClick={onCancel}>Cancelar</Button>
          <Button variant="secondary" onClick={onAccept}>
            Aceptar
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
