//! PROTOTIPO desechable de la Firma masiva en la ventana principal: tres variantes (A, B, C) en tres momentos cada una; vive solo en la rama prototype/firma-masiva.

import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { fn } from "storybook/test";
import { Admonition } from "../design-system/Admonition";
import { Badge } from "../design-system/Badge";
import { Button } from "../design-system/Button";
import { Dialog } from "../design-system/Dialog";
import { Icon } from "../design-system/icons";
import type { IconName } from "../design-system/icons/names";
import { ProgressBar } from "../design-system/ProgressBar";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import { MainWindow } from "../shell/MainWindow";
import { SigningPanel } from "../signing/SigningPanel";
import panelMeta from "../signing/SigningPanel.stories";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";

type Moment = "review" | "signing" | "result";
type RowState = "ready" | "previous" | "pending" | "current" | "signed" | "unsealed" | "failed";

interface Row {
  name: string;
  folder: string;
  pages: number;
  state: RowState;
  reason?: string;
}

const FOLDER = "Contratos 2026";
const NAMES = [
  ["Contrato-001.pdf", "enero", 4],
  ["Contrato-002.pdf", "enero", 4],
  ["Anexo-002.pdf", "enero", 1],
  ["Contrato-003.pdf", "enero", 5],
  ["Contrato-004.pdf", "febrero", 4],
  ["Contrato-005.pdf", "febrero", 6],
  ["Anexo-005.pdf", "febrero", 1],
  ["Contrato-006.pdf", "febrero", 4],
  ["Contrato-007.pdf", "marzo", 4],
  ["Contrato-008.pdf", "marzo", 3],
  ["Contrato-009.pdf", "marzo", 4],
  ["Anexo-009.pdf", "marzo", 2],
  ["Contrato-010.pdf", "marzo", 4],
  ["Contrato-011.pdf", "abril", 4],
  ["Contrato-012.pdf", "abril", 7],
  ["Contrato-013.pdf", "abril", 4],
  ["Contrato-014.pdf", "abril", 4],
  ["Anexo-014.pdf", "abril", 1],
  ["Contrato-015.pdf", "mayo", 4],
  ["Contrato-016.pdf", "mayo", 4],
  ["Contrato-017.pdf", "mayo", 5],
  ["Contrato-018.pdf", "mayo", 4],
  ["Contrato-019.pdf", "mayo", 4],
] as const;

const PREVIOUS = new Set([4, 9, 15]);
const UNSEALED = new Set([2, 17]);
const FAILED = new Map([[12, "El documento está dañado y no se puede firmar."]]);
const CURRENT = 9;

function rows(moment: Moment): Row[] {
  return NAMES.map(([name, folder, pages], index) => {
    const base = { name, folder: `${FOLDER}/${folder}`, pages };
    if (moment === "review") return { ...base, state: PREVIOUS.has(index) ? "previous" : "ready" };
    if (moment === "signing") {
      if (index < CURRENT) return { ...base, state: UNSEALED.has(index) ? "unsealed" : "signed" };
      return { ...base, state: index === CURRENT ? "current" : "pending" };
    }
    const reason = FAILED.get(index);
    if (reason !== undefined) return { ...base, state: "failed", reason };
    if (UNSEALED.has(index))
      return { ...base, state: "unsealed", reason: "La página 2 no existe: sin firma visible." };
    return { ...base, state: "signed" };
  });
}

const TOTAL = NAMES.length;
const SIGNED = TOTAL - FAILED.size - UNSEALED.size;

const STATE_ICON: Record<RowState, IconName | null> = {
  ready: "documentPdf",
  previous: "signed",
  pending: null,
  current: "loading",
  signed: "success",
  unsealed: "warning",
  failed: "failure",
};

const STATE_TEXT: Record<RowState, string> = {
  ready: "Lista",
  previous: "Ya trae firmas",
  pending: "En espera",
  current: "Firmando…",
  signed: "Firmado",
  unsealed: "Firmado sin firma visible",
  failed: "No se ha firmado",
};

const muted = { color: "var(--rf-text-muted)" } as const;

function StateCell({ state }: { state: RowState }) {
  const icon = STATE_ICON[state];
  return (
    <span className="rf-row rf-gap-xs rf-caption" style={state === "failed" ? {} : muted}>
      {icon && <Icon name={icon} size={14} />}
      <span style={state === "failed" ? { fontWeight: 700 } : {}}>{STATE_TEXT[state]}</span>
    </span>
  );
}

function BatchTable({ moment, compact = false }: { moment: Moment; compact?: boolean }) {
  return (
    <table className="rf-body" style={{ width: "100%", borderCollapse: "collapse" }}>
      <thead>
        <tr className="rf-label" style={{ textAlign: "left" }}>
          <th style={{ padding: "6px 8px" }}>Documento</th>
          {!compact && <th style={{ padding: "6px 8px" }}>Carpeta</th>}
          {!compact && <th style={{ padding: "6px 8px" }}>Págs.</th>}
          <th style={{ padding: "6px 8px" }}>Estado</th>
        </tr>
      </thead>
      <tbody>
        {rows(moment).map((row) => (
          <tr key={row.name} style={{ borderTop: "1px solid var(--rf-border-subtle)" }}>
            <td style={{ padding: "6px 8px" }}>
              {row.name}
              {row.reason && (
                <div className="rf-caption" style={muted}>
                  {row.reason}
                </div>
              )}
            </td>
            {!compact && (
              <td className="rf-caption" style={{ padding: "6px 8px", ...muted }}>
                {row.folder}
              </td>
            )}
            {!compact && (
              <td className="rf-caption" style={{ padding: "6px 8px", ...muted }}>
                {row.pages}
              </td>
            )}
            <td style={{ padding: "6px 8px" }}>
              <StateCell state={row.state} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function ReviewNotices() {
  return (
    <div className="rf-stack">
      <Admonition tone="info">
        Se han saltado 2 ficheros que no son PDF. {TOTAL} documentos de la carpeta «{FOLDER}» y sus
        subcarpetas.
      </Admonition>
      <Admonition
        tone="warning"
        title="Fuera del lote: 1 documento"
        action={<Button size="sm">Ver</Button>}
      >
        Presupuesto-cifrado.pdf está protegido con contraseña.
      </Admonition>
      <Admonition tone="neutral" action={<Button size="sm">Ver cuáles</Button>}>
        3 documentos ya traen firmas. Se firmarán igualmente.
      </Admonition>
    </div>
  );
}

function ResultSummary() {
  return (
    <div className="rf-stack">
      <div className="rf-row rf-gap-sm">
        <Icon name="success" />
        <span className="rf-title">
          {SIGNED + UNSEALED.size} de {TOTAL} firmados
        </span>
      </div>
      <Admonition tone="error" title="1 documento no se ha firmado">
        Contrato-010.pdf: el documento está dañado y no se puede firmar.
      </Admonition>
      <Admonition tone="warning" title="2 sin firma visible">
        Anexo-002.pdf y Anexo-014.pdf no tienen la página 2.
      </Admonition>
      <div className="rf-caption" style={muted}>
        Guardados junto a cada original, con «-firmado» en el nombre.
      </div>
    </div>
  );
}

const template = storyPdf(4);
const placement = { rect: { x0: 340, y0: 60, x1: 540, y1: 140 }, pages: { only: [2] } };

function batchPanel(name: string, signingNow = false) {
  return (
    <SigningPanel
      {...panelMeta.args}
      document={{ id: "batch", name, sizeBytes: 0 }}
      signing={{ ...panelMeta.args.signing, ...(signingNow ? { running: true } : {}) }}
    />
  );
}

function tabsWith(label: string | null) {
  return (
    <DocumentTabs
      tabs={[
        {
          id: "a",
          name: "Memoria técnica.pdf",
          badge: "Unsigned",
          modified: null,
          placement: null,
          remembered: true,
        },
        ...(label
          ? [
              {
                id: "batch",
                name: label,
                badge: "Unsigned" as const,
                modified: null,
                placement: null,
                remembered: true,
              },
            ]
          : []),
      ]}
      activeId={label ? "batch" : "a"}
      recents={storyRecents}
      onActivate={fn()}
      onClose={fn()}
      onOpen={fn()}
      onSelectRecent={fn()}
      onClearRecents={fn()}
    />
  );
}

function Window({ tabs, viewer, panel }: { tabs: ReactNode; viewer: ReactNode; panel: ReactNode }) {
  return (
    <MainWindow
      menuAnchor="header"
      onOpenPreferences={fn()}
      onOpenAbout={fn()}
      onOpenStatus={fn()}
      onOpenHelp={fn()}
      tabs={tabs}
      viewer={viewer}
      panel={panel}
    />
  );
}

function Strip({ children }: { children: ReactNode }) {
  return (
    <div
      className="rf-row rf-gap-sm rf-caption"
      style={{
        padding: "8px 16px",
        borderBottom: "1px solid var(--rf-border-subtle)",
        background: "var(--rf-surface)",
      }}
    >
      {children}
    </div>
  );
}

function ColumnShell({ children, footer }: { children: ReactNode; footer: ReactNode }) {
  return (
    <div style={{ height: "100%", display: "flex", flexDirection: "column" }}>
      <div style={{ flex: 1, overflow: "auto", padding: "14px 24px" }}>{children}</div>
      <div
        className="rf-stack"
        style={{ padding: "10px 24px 16px", borderTop: "1px solid var(--rf-border-subtle)" }}
      >
        {footer}
      </div>
    </div>
  );
}

function ProgressBlock() {
  return (
    <div className="rf-stack rf-gap-xs">
      <div className="rf-row" style={{ justifyContent: "space-between" }}>
        <span className="rf-body">
          Firmando {CURRENT + 1} de {TOTAL}
        </span>
        <span className="rf-caption" style={muted}>
          {NAMES[CURRENT][0]}
        </span>
      </div>
      <ProgressBar value={CURRENT} max={TOTAL} aria-label="Firma masiva" />
    </div>
  );
}

const resultFooter = (
  <>
    <Button variant="primary">Abrir la carpeta</Button>
    <Button variant="ghost">Firmar otros documentos</Button>
  </>
);

// A: una pestaña «Firma masiva»; el visor enseña la plantilla (el primer PDF) y el panel de firma de siempre.
function VariantA({ moment }: { moment: Moment }) {
  const tabs = tabsWith(`Firma masiva · ${TOTAL}`);
  const viewer = (
    <div style={{ height: "100%", display: "flex", flexDirection: "column" }}>
      <Strip>
        <Icon name="folder" size={16} />
        <span>
          Plantilla: <strong>{NAMES[0][0]}</strong>, el primero de {TOTAL} documentos de «{FOLDER}».
          El recuadro se coloca igual en todos.
        </span>
        <span style={{ flex: 1 }} />
        <Button size="sm" variant="ghost">
          Ver los {TOTAL}
        </Button>
      </Strip>
      <div style={{ flex: 1, display: "grid" }}>
        <DocumentViewer
          pdf={template}
          placement={placement}
          onMove={fn()}
          onTrace={fn()}
          onOpen={fn()}
        />
      </div>
    </div>
  );
  if (moment === "review")
    return <Window tabs={tabs} viewer={viewer} panel={batchPanel(`${TOTAL} documentos`)} />;
  if (moment === "signing")
    return (
      <>
        <Window tabs={tabs} viewer={viewer} panel={batchPanel(`${TOTAL} documentos`, true)} />
        <Dialog label="Firma masiva" className="rf-stack" style={{ width: 420, padding: 24 }}>
          <span className="rf-heading">Firmando los documentos</span>
          <ProgressBlock />
          <div className="rf-caption" style={muted}>
            No retires la tarjeta hasta que acabe.
          </div>
          <Button variant="secondary">Detener tras este documento</Button>
        </Dialog>
      </>
    );
  return (
    <Window
      tabs={tabs}
      viewer={viewer}
      panel={
        <ColumnShell footer={resultFooter}>
          <ResultSummary />
        </ColumnShell>
      }
    />
  );
}

// B: la lista ocupa el sitio del visor y avanza fila a fila; la plantilla se coloca a demanda.
function VariantB({ moment }: { moment: Moment }) {
  const tabs = tabsWith(`Firma masiva · ${TOTAL}`);
  const list = (
    <div style={{ height: "100%", display: "flex", flexDirection: "column" }}>
      <Strip>
        <Icon name="folder" size={16} />
        <strong>{FOLDER}</strong>
        <span style={muted}>{TOTAL} documentos · 2 ficheros que no son PDF saltados</span>
        <span style={{ flex: 1 }} />
        {moment === "review" && (
          <>
            <Button size="sm" variant="ghost">
              Añadir…
            </Button>
            <Button size="sm" variant="ghost">
              Colocar la firma visible en el primero
            </Button>
          </>
        )}
        {moment === "result" && (
          <Button size="sm" variant="ghost">
            Solo los que tienen problemas
          </Button>
        )}
      </Strip>
      {moment === "signing" && (
        <div style={{ padding: "10px 16px" }}>
          <ProgressBlock />
        </div>
      )}
      {moment === "review" && (
        <div style={{ padding: "10px 16px 0" }}>
          <Admonition tone="warning" title="Fuera del lote: Presupuesto-cifrado.pdf">
            Está protegido con contraseña.
          </Admonition>
        </div>
      )}
      <div style={{ flex: 1, overflow: "auto", padding: "0 8px" }}>
        <BatchTable moment={moment} />
      </div>
    </div>
  );
  const panel =
    moment === "result" ? (
      <ColumnShell footer={resultFooter}>
        <ResultSummary />
      </ColumnShell>
    ) : (
      batchPanel(`${TOTAL} documentos`, moment === "signing")
    );
  return <Window tabs={tabs} viewer={list} panel={panel} />;
}

// C: un asistente con velo sobre la ventana: documentos → firma → resultado.
function VariantC({ moment }: { moment: Moment }) {
  const step = { review: 1, signing: 2, result: 3 }[moment];
  const steps = ["Documentos", "Firma", "Resultado"];
  return (
    <>
      <Window
        tabs={tabsWith(null)}
        viewer={<DocumentViewer pdf={storyPdf()} placement={null} onOpen={fn()} />}
        panel={null}
      />
      <Dialog
        label="Firma masiva"
        className="rf-stack"
        style={{ width: 860, height: 540, padding: 0, display: "flex", flexDirection: "column" }}
      >
        <div
          className="rf-row rf-gap-md"
          style={{ padding: "14px 24px", borderBottom: "1px solid var(--rf-border-subtle)" }}
        >
          <span className="rf-heading">Firmar varios documentos</span>
          <span style={{ flex: 1 }} />
          {steps.map((label, index) => (
            <span key={label} className="rf-row rf-gap-xs rf-caption">
              {index + 1 === step ? (
                <Badge variant="primary">{index + 1}</Badge>
              ) : (
                <Badge>{index + 1}</Badge>
              )}
              <span style={index + 1 === step ? { fontWeight: 700 } : muted}>{label}</span>
            </span>
          ))}
        </div>
        <div style={{ flex: 1, display: "flex", minHeight: 0 }}>
          {moment === "result" ? (
            <div style={{ flex: 1, overflow: "auto", padding: "14px 24px" }}>
              <ResultSummary />
              <BatchTable moment="result" compact />
            </div>
          ) : (
            <>
              <div style={{ flex: 1, display: "grid", minWidth: 0 }}>
                <DocumentViewer
                  pdf={template}
                  placement={placement}
                  onMove={fn()}
                  onTrace={fn()}
                  onOpen={fn()}
                />
              </div>
              <div
                style={{
                  width: 340,
                  overflow: "auto",
                  padding: "14px 20px",
                  borderLeft: "1px solid var(--rf-border-subtle)",
                }}
                className="rf-stack"
              >
                {moment === "review" ? <ReviewNotices /> : <ProgressBlock />}
                <BatchTable moment={moment} compact />
              </div>
            </>
          )}
        </div>
        <div
          className="rf-row"
          style={{
            padding: "10px 24px",
            borderTop: "1px solid var(--rf-border-subtle)",
            justifyContent: "flex-end",
          }}
        >
          {moment === "review" && (
            <>
              <Button variant="ghost">Cancelar</Button>
              <Button variant="primary">Siguiente: certificado y PIN</Button>
            </>
          )}
          {moment === "signing" && <Button variant="secondary">Detener tras este documento</Button>}
          {moment === "result" && resultFooter}
        </div>
      </Dialog>
    </>
  );
}

const meta = {
  title: "Prototipo/Firma masiva",
  parameters: { layout: "centered" },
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
} satisfies Meta;

export default meta;

type Story = StoryObj<typeof meta>;

export const A1PlantillaRevisar: Story = { render: () => <VariantA moment="review" /> };
export const A2PlantillaFirmando: Story = { render: () => <VariantA moment="signing" /> };
export const A3PlantillaResultado: Story = { render: () => <VariantA moment="result" /> };
export const B1ListaRevisar: Story = { render: () => <VariantB moment="review" /> };
export const B2ListaFirmando: Story = { render: () => <VariantB moment="signing" /> };
export const B3ListaResultado: Story = { render: () => <VariantB moment="result" /> };
export const C1AsistenteRevisar: Story = { render: () => <VariantC moment="review" /> };
export const C2AsistenteFirmando: Story = { render: () => <VariantC moment="signing" /> };
export const C3AsistenteResultado: Story = { render: () => <VariantC moment="result" /> };
