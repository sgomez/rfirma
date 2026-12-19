//! PROTOTIPO desechable de la Firma masiva en la ventana principal: tres variantes (A, B, C) en tres momentos cada una; vive solo en la rama prototype/firma-masiva.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { fn } from "storybook/test";
import { Admonition } from "../design-system/Admonition";
import { Button } from "../design-system/Button";
import { Dialog } from "../design-system/Dialog";
import { Icon } from "../design-system/icons";
import type { IconName } from "../design-system/icons/names";
import { ProgressBar } from "../design-system/ProgressBar";
import { Select } from "../design-system/Select";
import { Tab, Tabs } from "../design-system/Tabs";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import type { PageMode } from "../placement/pageSets";
import { placementStateOf } from "../placement/testing/fixtures";
import { MainWindow } from "../shell/MainWindow";
import { SigningPanel } from "../signing/SigningPanel";
import panelMeta from "../signing/SigningPanel.stories";
import { aDestinationSection, aVisibleSignatureSection } from "../signing/testing/fixtures";
import { DEFAULT_VISIBLE_SIGNATURE } from "../signing/visibleSignature";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";

type Moment = "review" | "signing" | "result" | "stopped";
type RowState =
  | "ready"
  | "noPage"
  | "previous"
  | "pending"
  | "current"
  | "signed"
  | "unsealed"
  | "failed"
  | "stopped";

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
const VISIBLE_PAGE = 2;
const UNSEALED = new Set(
  NAMES.flatMap(([, , pages], index) => (pages < VISIBLE_PAGE ? [index] : [])),
);
const FAILED = new Map([[12, "El documento está dañado y no se puede firmar."]]);
const CURRENT = 9;

function rows(moment: Moment, last = false): Row[] {
  return NAMES.map(([name, folder, pages], index) => {
    const base = { name, folder: `${FOLDER}/${folder}`, pages };
    if (moment === "review") {
      if (!last && UNSEALED.has(index)) return { ...base, state: "noPage" };
      return { ...base, state: PREVIOUS.has(index) ? "previous" : "ready" };
    }
    if (moment === "signing") {
      if (index < CURRENT) return { ...base, state: UNSEALED.has(index) ? "unsealed" : "signed" };
      return { ...base, state: index === CURRENT ? "current" : "pending" };
    }
    if (moment === "stopped" && index > CURRENT) return { ...base, state: "stopped" };
    const reason = FAILED.get(index);
    if (reason !== undefined) return { ...base, state: "failed", reason };
    if (UNSEALED.has(index))
      return { ...base, state: "unsealed", reason: `${pagesOnly(pages)}: sin firma visible.` };
    return { ...base, state: "signed" };
  });
}

const TOTAL = NAMES.length;
const SIGNED = TOTAL - FAILED.size - UNSEALED.size;

const STATE_ICON: Record<RowState, IconName | null> = {
  ready: "documentPdf",
  noPage: "warning",
  previous: "signed",
  pending: null,
  current: "loading",
  signed: "success",
  unsealed: "warning",
  failed: "failure",
  stopped: null,
};

const STATE_TEXT: Record<RowState, string> = {
  ready: "Lista",
  noPage: "Solo tiene {n} páginas",
  previous: "Ya firmado",
  pending: "En espera",
  current: "Firmando…",
  signed: "Firmado",
  unsealed: "Firmado sin firma visible",
  failed: "No se ha firmado",
  stopped: "Sin firmar · detenida",
};

const pagesOnly = (pages: number) =>
  pages === 1 ? "Solo tiene 1 página" : `Solo tiene ${pages} páginas`;

const muted = { color: "var(--rf-text-muted)" } as const;

function StateCell({ state, pages }: { state: RowState; pages: number }) {
  const icon = STATE_ICON[state];
  return (
    <span className="rf-row rf-gap-xs rf-caption" style={state === "failed" ? {} : muted}>
      {icon && <Icon name={icon} size={14} />}
      <span style={state === "failed" ? { fontWeight: 700 } : {}}>
        {state === "noPage" ? pagesOnly(pages) : STATE_TEXT[state]}
      </span>
    </span>
  );
}

function LeanSummary({ stopped = false }: { stopped?: boolean }) {
  const signed = stopped ? CURRENT + 1 : SIGNED + UNSEALED.size;
  return (
    <div className="rf-stack">
      <span className="rf-title">
        {signed} de {TOTAL} firmados
      </span>
      <span className="rf-body">{TOTAL - signed} sin firmar</span>
      <span className="rf-body">{UNSEALED.size} sin firma visible</span>
    </div>
  );
}

function BatchTable({
  moment,
  compact = false,
  excluded = false,
  last = false,
}: {
  moment: Moment;
  compact?: boolean;
  excluded?: boolean;
  last?: boolean;
}) {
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
        {rows(moment, last).map((row) => (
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
              <StateCell state={row.state} pages={row.pages} />
            </td>
          </tr>
        ))}
        {excluded && (
          <tr style={{ borderTop: "1px solid var(--rf-border-subtle)", ...muted }}>
            <td style={{ padding: "6px 8px", textDecoration: "line-through" }}>
              Presupuesto-cifrado.pdf
            </td>
            {!compact && (
              <td className="rf-caption" style={{ padding: "6px 8px" }}>
                {FOLDER}/abril
              </td>
            )}
            {!compact && <td />}
            <td className="rf-caption" style={{ padding: "6px 8px" }}>
              Fuera: con contraseña
            </td>
          </tr>
        )}
      </tbody>
    </table>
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
        No tienen la página {VISIBLE_PAGE}.
      </Admonition>
      <div className="rf-caption" style={muted}>
        Guardados junto a cada original, con «-firmado» en el nombre.
      </div>
    </div>
  );
}

const template = storyPdf(4);
const EXAMPLES = NAMES.map(([name]) => ({ value: name, label: name }));
const placement = { rect: { x0: 340, y0: 60, x1: 540, y1: 140 }, pages: { only: [2] } };

function batchPanel(name: string, signingNow = false, last = false) {
  return (
    <SigningPanel
      {...panelMeta.args}
      document={{ id: "batch", name, sizeBytes: 0 }}
      signature={aVisibleSignatureSection({ ...DEFAULT_VISIBLE_SIGNATURE, enabled: true })}
      destination={aDestinationSection({
        folder: "Junto a cada original",
        name: "<nombre>-firmado.pdf",
        writable: true,
      })}
      signing={{ ...panelMeta.args.signing, ...(signingNow ? { running: true } : {}) }}
      placementState={{
        ...placementStateOf({ viewedPage: 2, pageCount: 4 }),
        ...(last ? { pageMode: "these" as PageMode, pagesText: "-1", rangeError: null } : {}),
      }}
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

const nowrap = { whiteSpace: "nowrap", flexShrink: 0 } as const;
const ellipsis = {
  flex: 1,
  minWidth: 0,
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
} as const;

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

function ProgressBlock({ onStop }: { onStop?: () => void }) {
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
      {onStop && (
        <div>
          <Button variant="secondary" onClick={onStop}>
            Detener
          </Button>
        </div>
      )}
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
    <div
      style={{
        height: "100%",
        display: "flex",
        flexDirection: "column",
        minWidth: 0,
        overflow: "hidden",
      }}
    >
      <Strip>
        <Icon name="folder" size={16} />
        <span style={ellipsis}>
          Plantilla: <strong>{NAMES[0][0]}</strong>, el primero de {TOTAL}. El recuadro va igual en
          todos.
        </span>
        <Button variant="ghost" style={nowrap}>
          Ver los {TOTAL}
        </Button>
      </Strip>
      <div style={{ flex: 1, display: "grid", minHeight: 0, overflow: "hidden" }}>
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
          <span className="rf-title">Firmando los documentos</span>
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

type BView = "list" | "template";

// B: la lista ocupa el sitio del visor; la pestaña «Plantilla» enseña el primer PDF para colocar el recuadro.
function VariantB({
  moment,
  view: initial = "list",
  example: firstExample = NAMES[0][0],
  last = false,
  closing = false,
}: {
  moment: Moment;
  view?: BView;
  example?: string;
  last?: boolean;
  closing?: boolean;
}) {
  const [view, setView] = useState<BView>(initial);
  const [example, setExample] = useState<string>(firstExample);
  const examplePages = NAMES.find(([name]) => name === example)?.[2] ?? 4;
  const tabs = tabsWith(`Firma masiva · ${TOTAL}`);
  const center = (
    <div
      style={{
        height: "100%",
        display: "flex",
        flexDirection: "column",
        minHeight: 0,
        minWidth: 0,
        overflow: "hidden",
      }}
    >
      <Strip>
        <Tabs aria-label="Vista de la Firma masiva" variant="underline" style={{ flex: "none" }}>
          <Tab selected={view === "list"} onClick={() => setView("list")}>
            Documentos ({TOTAL})
          </Tab>
          <Tab selected={view === "template"} onClick={() => setView("template")}>
            Plantilla
          </Tab>
        </Tabs>
        <span className="rf-caption" style={{ ...ellipsis, ...muted, textAlign: "right" }}>
          {view === "template" && !last && examplePages < VISIBLE_PAGE
            ? pagesOnly(examplePages)
            : ""}
        </span>
        {view === "template" && (
          <div style={{ width: 240, flex: "none" }}>
            <Select
              label="Ver en"
              hideLabel
              value={example}
              options={EXAMPLES}
              onChange={setExample}
            />
          </div>
        )}
        {moment === "review" && view === "list" && (
          <Button variant="ghost" style={nowrap}>
            Añadir…
          </Button>
        )}
        {(moment === "result" || moment === "stopped") && view === "list" && (
          <Button variant="ghost" style={nowrap}>
            Solo con problemas
          </Button>
        )}
      </Strip>
      {view === "template" ? (
        <div style={{ flex: 1, display: "grid", minHeight: 0, overflow: "hidden" }}>
          <DocumentViewer
            pdf={storyPdf(examplePages)}
            placement={last ? { ...placement, pages: { only: [examplePages] } } : placement}
            key={example}
            onMove={fn()}
            onTrace={fn()}
            onOpen={fn()}
          />
        </div>
      ) : (
        <>
          {moment === "signing" && (
            <div style={{ padding: "10px 16px" }}>
              <ProgressBlock onStop={fn()} />
            </div>
          )}
          <div style={{ flex: 1, overflow: "auto", padding: "0 8px", minHeight: 0 }}>
            <BatchTable moment={moment} excluded={moment === "review"} last={last} />
            {moment === "review" && (
              <div className="rf-caption" style={{ padding: "8px", ...muted }}>
                2 ficheros saltados: no son PDF.
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
  const panel =
    moment === "result" || moment === "stopped" ? (
      <ColumnShell footer={resultFooter}>
        <LeanSummary stopped={moment === "stopped"} />
      </ColumnShell>
    ) : (
      batchPanel(`${TOTAL} documentos`, moment === "signing", last)
    );
  return (
    <>
      <Window tabs={tabs} viewer={center} panel={panel} />
      {closing && (
        <Dialog label="Cerrar" className="rf-stack" style={{ width: 420, padding: 24 }}>
          <span className="rf-body">Hay una firma masiva en curso. ¿Detenerla y cerrar?</span>
          <div className="rf-row rf-gap-sm" style={{ justifyContent: "flex-end" }}>
            <Button variant="ghost">Seguir firmando</Button>
            <Button variant="primary">Detener y cerrar</Button>
          </div>
        </Dialog>
      )}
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
export const B1bListaPlantilla: Story = {
  render: () => <VariantB moment="review" view="template" />,
};
export const B1cPlantillaEnUnAnexo: Story = {
  render: () => <VariantB moment="review" view="template" example="Anexo-002.pdf" />,
};
export const B1dVariasUltima: Story = { render: () => <VariantB moment="review" last /> };
export const B1eVariasUltimaEnUnAnexo: Story = {
  render: () => <VariantB moment="review" view="template" example="Anexo-002.pdf" last />,
};
export const B2ListaFirmando: Story = { render: () => <VariantB moment="signing" /> };
export const B3ListaResultado: Story = { render: () => <VariantB moment="result" /> };
export const B4ListaDetenida: Story = { render: () => <VariantB moment="stopped" /> };
export const B5CerrarFirmando: Story = { render: () => <VariantB moment="signing" closing /> };
