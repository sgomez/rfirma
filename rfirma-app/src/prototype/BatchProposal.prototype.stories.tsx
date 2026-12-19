//! PROTOTIPO: las maquetas de la propuesta de usabilidad de la Firma masiva, con los componentes reales; se tira al validarla.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { fn } from "storybook/test";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { ProgressBar } from "../design-system/ProgressBar";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import { parsePageRange } from "../placement/pageRange";
import { NO_PAGE_SETS, type PageMode } from "../placement/pageSets";
import { fieldTroubleOf, pagesEchoOf } from "../placement/placementField";
import { placementStateOf } from "../placement/testing/fixtures";
import { MainWindow } from "../shell/MainWindow";
import type { MassSigningRow } from "../signing/massSigning";
import { NO_PREVIOUS_SIGNATURES } from "../signing/previousSignatures";
import { SigningPanel } from "../signing/SigningPanel";
import {
  aCertificateSection,
  aRubricSection,
  aSigningSection,
  aStoryMassSigningList,
  aVisibleSignatureSection,
} from "../signing/testing/fixtures";
import { PERSONAL_CERTIFICATE } from "../signing/testing/storyReports";
import { DEFAULT_VISIBLE_SIGNATURE } from "../signing/visibleSignature";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { storyPdf } from "../viewer/testing/storyPdf";
import "./BatchProposal.css";

type Moment =
  | "empty"
  | "dragFolder"
  | "dragFiles"
  | "review"
  | "excluded"
  | "otherFolder"
  | "files"
  | "signing"
  | "result";

type RowState = "waiting" | "current" | "signed" | "failed" | "stopped";

const RECT = { x0: 340, y0: 60, x1: 540, y1: 140 };
const ENTERED = "Contratos 2026";

function rowsOf(moment: Moment): MassSigningRow[] {
  const rows = [...aStoryMassSigningList(true).documents];
  if (moment !== "files") return rows;
  return rows.slice(0, 4).map((row) => ({ ...row, folder: null }));
}

function subfolderOf(row: MassSigningRow) {
  return row.folder?.replace(`${ENTERED}/`, "") ?? "";
}

function groupsOf(rows: readonly MassSigningRow[]) {
  const groups = new Map<string, MassSigningRow[]>();
  for (const row of rows) {
    const key = subfolderOf(row);
    groups.set(key, [...(groups.get(key) ?? []), row]);
  }
  return [...groups.entries()];
}

function statesOf(moment: Moment, rows: readonly MassSigningRow[]) {
  const states = new Map<string, RowState>();
  const admitted = rows.filter((row) => row.refusal === null);
  admitted.forEach((row, index) => {
    if (moment === "signing") {
      states.set(row.id, index < 5 ? "signed" : index === 5 ? "current" : "waiting");
    }
    if (moment === "result") states.set(row.id, index === 7 ? "failed" : "signed");
  });
  return states;
}

function StateMark({ state, row }: { state: RowState | undefined; row: MassSigningRow }) {
  if (row.refusal) return <span className="rf-caption bp-row__state">Tiene contraseña</span>;
  switch (state) {
    case "signed":
      return (
        <span className="rf-caption bp-row__state">
          <Icon name="success" size={14} />
          Firmado
        </span>
      );
    case "current":
      return (
        <span className="rf-caption bp-row__state">
          <Icon name="loading" size={14} />
          Firmando…
        </span>
      );
    case "waiting":
      return <span className="rf-caption bp-row__state">En espera</span>;
    case "failed":
      return (
        <span className="rf-caption bp-row__state bp-row__state--failed">
          <Icon name="failure" size={14} />
          Sin firmar
        </span>
      );
    default:
      if (row.pagesUnresolved) {
        return (
          <span className="rf-caption bp-row__state">
            <Icon name="warning" size={14} />
            {row.pages === 1 ? "Solo tiene 1 página" : `Solo tiene ${row.pages} páginas`}
          </span>
        );
      }
      return row.previousSignatures ? (
        <span className="rf-caption bp-row__state" title="Trae firmas previas">
          <Icon name="signed" size={14} />
          Ya firmado
        </span>
      ) : null;
  }
}

interface ListProps {
  moment: Moment;
  rows: readonly MassSigningRow[];
  chosen: string | null;
  onChoose: (id: string) => void;
  excluded: ReadonlySet<string>;
  onToggle: (ids: readonly string[], include: boolean) => void;
  wide?: boolean;
}

function BatchList({
  moment,
  rows,
  chosen,
  onChoose,
  excluded,
  onToggle,
  wide = false,
}: ListProps) {
  const reviewing = !["signing", "result"].includes(moment);
  const states = statesOf(moment, rows);
  const groups = groupsOf(rows);
  const flat = groups.length === 1 && groups[0]?.[0] === "";
  const included = rows.filter((row) => row.refusal === null && !excluded.has(row.id)).length;
  const failedFirst = (list: readonly MassSigningRow[]) =>
    moment === "result"
      ? [...list].sort(
          (a, b) => Number(states.get(b.id) === "failed") - Number(states.get(a.id) === "failed"),
        )
      : list;
  return (
    <section className={wide ? "bp-list bp-list--wide" : "bp-list"} aria-label="Documentos">
      <div className="bp-list__head">
        <span className="rf-label bp-list__title">
          {flat ? `${included} documentos` : `${ENTERED} · ${included}`}
        </span>
        {reviewing && <Button variant="ghost">Añadir…</Button>}
      </div>
      {moment === "signing" && (
        <div className="bp-progress">
          <div className="bp-progress__line">
            <span className="rf-body">Firmando 6 de 10</span>
            <span className="rf-caption bp-row__reason">Contrato-005.pdf</span>
          </div>
          <ProgressBar value={5} max={10} aria-label="Firma masiva" />
          <div>
            <Button variant="secondary">Detener</Button>
          </div>
        </div>
      )}
      <div className="bp-list__body">
        {groups.map(([folder, members]) => {
          const admitted = members.filter((row) => row.refusal === null);
          const on = admitted.filter((row) => !excluded.has(row.id)).length;
          return (
            <fieldset key={folder} className="bp-group" aria-label={folder || "Documentos"}>
              {!flat && (
                <div className="bp-group__head rf-caption">
                  {reviewing && admitted.length > 0 && (
                    <input
                      type="checkbox"
                      className="bp-check"
                      aria-label={`Incluir ${folder}`}
                      checked={on > 0}
                      ref={(box) => {
                        if (box) box.indeterminate = on > 0 && on < admitted.length;
                      }}
                      onChange={(event) =>
                        onToggle(
                          admitted.map((row) => row.id),
                          event.target.checked,
                        )
                      }
                    />
                  )}
                  <Icon name="folder" size={14} />
                  <span>{folder}</span>
                  {admitted.length > 0 && (
                    <span className="bp-group__count">
                      {on === admitted.length ? on : `${on} de ${admitted.length}`}
                    </span>
                  )}
                </div>
              )}
              {failedFirst(members).map((row) => {
                const out = row.refusal !== null;
                const off = excluded.has(row.id);
                const classes = [
                  "bp-row",
                  flat ? "bp-row--flat" : "",
                  chosen === row.id && reviewing ? "bp-row--chosen" : "",
                  off ? "bp-row--excluded" : "",
                  out ? "bp-row--out" : "",
                ].join(" ");
                return (
                  <div key={row.id} className={classes} aria-current={chosen === row.id}>
                    {reviewing && (
                      <input
                        type="checkbox"
                        className="bp-check"
                        aria-label={`Incluir ${row.name}`}
                        checked={!out && !off}
                        disabled={out}
                        onChange={(event) => onToggle([row.id], event.target.checked)}
                      />
                    )}
                    <div className="bp-row__main">
                      <button
                        type="button"
                        className="rf-body bp-row__name"
                        disabled={out || !reviewing}
                        onClick={() => onChoose(row.id)}
                      >
                        {row.name}
                      </button>
                      {states.get(row.id) === "failed" && (
                        <span className="rf-caption bp-row__reason">No se puede leer</span>
                      )}
                    </div>
                    <StateMark state={states.get(row.id)} row={row} />
                  </div>
                );
              })}
            </fieldset>
          );
        })}
      </div>
    </section>
  );
}

function EmptyState() {
  return (
    <div className="bp-empty">
      <div className="bp-empty__zone">
        <span className="bp-empty__icons">
          <Icon name="dropFile" size={32} />
          <Icon name="folder" size={32} />
        </span>
        <span className="rf-title">Arrastra aquí un PDF o una carpeta</span>
        <div className="bp-empty__actions">
          <Button variant="primary">Abrir PDF…</Button>
          <Button variant="secondary">Abrir carpeta…</Button>
        </div>
      </div>
    </div>
  );
}

function DropOverlay({ text }: { text: string }) {
  return (
    <div className="bp-overlay" aria-hidden>
      <span className="bp-overlay__icon">
        <Icon name="folder" size={40} />
      </span>
      <span className="rf-title">{text}</span>
    </div>
  );
}

function BatchResult() {
  return (
    <div className="bp-result">
      <div className="bp-result__summary">
        <span className="rf-title">9 de 10 firmados</span>
        <span className="rf-body">1 sin firmar</span>
      </div>
      <div className="bp-result__exits">
        <Button variant="primary">Abrir la carpeta</Button>
        <Button variant="secondary">Reintentar el que falta</Button>
        <Button variant="ghost">Firmar otros documentos</Button>
      </div>
    </div>
  );
}

function destinationFor(moment: Moment) {
  if (moment === "otherFolder" || moment === "signing" || moment === "result") {
    return {
      folder: "~/Firmados",
      name: "<carpeta>/<nombre>-firmado.pdf",
      writable: true,
    };
  }
  return { folder: "Junto a cada original", name: "<nombre>-firmado.pdf", writable: true };
}

function Proposal({
  moment,
  typed = "-1",
  example = 2,
}: {
  moment: Moment;
  typed?: string;
  example?: number;
}) {
  const rows = rowsOf(moment);
  const [chosen, setChosen] = useState<string | null>(rows[example]?.id ?? null);
  const [excluded, setExcluded] = useState<ReadonlySet<string>>(
    () =>
      new Set(
        moment === "excluded"
          ? rows.filter((row) => row.folder?.endsWith("marzo")).map((row) => row.id)
          : [],
      ),
  );
  const [pagesText, setPagesText] = useState(typed);
  const [pageMode, setPageMode] = useState<PageMode>("these");
  const toggle = (ids: readonly string[], include: boolean) =>
    setExcluded((was) => {
      const next = new Set(was);
      for (const id of ids) {
        if (include) next.delete(id);
        else next.add(id);
      }
      return next;
    });
  const chosenRow = rows.find((row) => row.id === chosen) ?? rows[0];
  const pageCount = chosenRow?.pages ?? 4;
  const longest = Math.max(...rows.map((row) => row.pages ?? 1));
  const fieldError = fieldTroubleOf(pagesText, pageMode, longest);
  const unresolved = (row: MassSigningRow) =>
    pageMode === "these" &&
    fieldError === null &&
    row.pages !== null &&
    !parsePageRange(pagesText, row.pages).ok;
  const listed = rows.map((row) => ({ ...row, pagesUnresolved: unresolved(row) }));
  const inTemplate = parsePageRange(pagesText, pageCount);
  const shownPages =
    pageMode === "all"
      ? ("all" as const)
      : pageMode === "single"
        ? { only: [1] }
        : inTemplate.ok && inTemplate.pages !== null
          ? inTemplate.pages
          : { only: [] };
  const included = rows.filter((row) => row.refusal === null && !excluded.has(row.id)).length;
  const batch = !["empty", "dragFolder", "dragFiles"].includes(moment);
  const running = moment === "signing";

  const list = (
    <BatchList
      moment={moment}
      rows={listed}
      chosen={chosenRow?.id ?? null}
      onChoose={setChosen}
      excluded={excluded}
      onToggle={toggle}
      wide={running || moment === "result"}
    />
  );

  let center: ReactNode = <EmptyState />;
  if (batch) {
    center =
      running || moment === "result" ? (
        list
      ) : (
        <div className="bp-split">
          {list}
          <DocumentViewer
            key={chosenRow?.id}
            pdf={storyPdf(pageCount)}
            placement={{ rect: RECT, pages: shownPages }}
            onMove={fn()}
            onTrace={fn()}
            onOpen={fn()}
          />
        </div>
      );
  }

  const placement = {
    ...placementStateOf({
      rect: RECT,
      sets: { ...NO_PAGE_SETS, single: 1 },
      mode: pageMode,
      pageCount,
    }),
    pagesText,
    rangeError: fieldError,
    pagesEcho: pagesEchoOf(pagesText, pageMode, pageCount),
    pageAction: null,
    changePageMode: setPageMode,
    typePages: setPagesText,
  };

  const panel = !batch ? null : moment === "result" ? (
    <BatchResult />
  ) : (
    <SigningPanel
      document={{ id: "mass-signing", name: "Firma masiva", sizeBytes: null }}
      previousSignatures={NO_PREVIOUS_SIGNATURES}
      certificate={aCertificateSection({
        kind: "chosen",
        certificate: PERSONAL_CERTIFICATE,
        certificates: [PERSONAL_CERTIFICATE],
      })}
      signature={aVisibleSignatureSection({ ...DEFAULT_VISIBLE_SIGNATURE, enabled: true })}
      placementState={placement}
      rubric={aRubricSection()}
      destination={{ value: destinationFor(moment), chooseSingle: fn() }}
      signing={aSigningSection({
        running,
        label: `Firmar ${included} documentos`,
      })}
      failure={null}
    />
  );

  return (
    <div style={{ position: "relative", height: "100%" }}>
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
            massSigning={
              batch ? { total: included, active: true, onActivate: fn(), onClose: fn() } : undefined
            }
          />
        }
        viewer={center}
        panel={panel ?? <div />}
      />
      {moment === "dragFolder" && <DropOverlay text="Suelta para firmar varios documentos" />}
      {moment === "dragFiles" && <DropOverlay text="Suelta para firmar varios documentos" />}
    </div>
  );
}

const meta = {
  title: "Prototipo/Firma masiva/Propuesta de usabilidad",
  component: Proposal,
  parameters: {
    docs: {
      description: {
        component: [
          "Maquetas de `src/prototype/firma-masiva-usabilidad.md`: una sola vista (lista a la izquierda, el documento de la fila elegida a la derecha), «Una página | Varias | Todas» con el eco en palabras y sin texto de ayuda, «Cambiar» la carpeta de salida para esa Firma masiva, y las subcarpetas como grupos que se desmarcan.",
          "Las historias empiezan en el orden del recorrido: vacía, arrastrando, revisar, firmando y resultado.",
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
  args: { moment: "review" },
} satisfies Meta<typeof Proposal>;

export default meta;

type Story = StoryObj<typeof meta>;

export const P1Empty: Story = { name: "1 · Ventana vacía", args: { moment: "empty" } };

export const P2DraggingAFolder: Story = {
  name: "2 · Arrastrando una carpeta",
  args: { moment: "dragFolder" },
};

export const P2bDraggingFiles: Story = {
  name: "2b · Arrastrando varios PDF",
  args: { moment: "dragFiles" },
};

export const P3Review: Story = { name: "3 · Revisar (una sola vista)", args: { moment: "review" } };

export const P3ePageTwo: Story = {
  name: "3e · Varias: la página 2",
  args: { moment: "review", typed: "2" },
};

export const P3fFirstAndLast: Story = {
  name: "3f · Varias: la primera y la última",
  args: { moment: "review", typed: "1, -1" },
};

export const P3hSecondToLast: Story = {
  name: "3h · Varias: la penúltima",
  args: { moment: "review", typed: "-2", example: 0 },
};

export const P3iRareRange: Story = {
  name: "3i · Varias: un rango raro",
  args: { moment: "review", typed: "1, -4--2", example: 5 },
};

export const P3gTypo: Story = {
  name: "3g · Varias: un error",
  args: { moment: "review", typed: "1, 5-3" },
};

export const P3bSubfolderLeftOut: Story = {
  name: "3b · Una subcarpeta fuera",
  args: { moment: "excluded" },
};

export const P3cAnotherOutputFolder: Story = {
  name: "3c · Otra carpeta de salida",
  args: { moment: "otherFolder" },
};

export const P3dLooseFiles: Story = { name: "3d · Ficheros sueltos", args: { moment: "files" } };

export const P4Signing: Story = { name: "4 · Firmando", args: { moment: "signing" } };

export const P5Result: Story = { name: "5 · Resultado con un fallo", args: { moment: "result" } };
