//! El centro de la pestaña de la Firma masiva mientras se revisa: «Documentos (N)», la tabla con el estado de cada fila, y «Plantilla», el visor de un documento del lote elegido en un desplegable.

import type { TFunction } from "i18next";
import { type ReactNode, useCallback, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { Menu, MenuItem } from "../design-system/Menu";
import { ProgressBar } from "../design-system/ProgressBar";
import { Select } from "../design-system/Select";
import { Tab, Tabs } from "../design-system/Tabs";
import { MassSigningMenuItems } from "../documents/DocumentTabs";
import { errorText } from "../errors/errorMessage";
import type {
  MassSigningGesture,
  MassSigningList,
  MassSigningOutcome,
  MassSigningRow,
} from "./massSigning";
import type { MassSigningRun } from "./useMassSigning";
import "./MassSigningCenter.css";

/** Qué enseña el centro: la lista o la plantilla. */
export type MassSigningView = "documents" | "template";

interface MassSigningCenterProps {
  list: MassSigningList;
  view: MassSigningView;
  onViewChange: (view: MassSigningView) => void;
  /** El documento del lote que se ve en la plantilla. */
  templateRow: MassSigningRow | null;
  onChooseTemplate: (id: string) => void;
  /** El visor de la plantilla. */
  template: ReactNode;
  onAdd: (gesture: MassSigningGesture) => void;
  run?: MassSigningRun;
  onStop?: () => void;
  /** El aviso de que no se puede añadir ahora. */
  notice?: string | null;
}

const IDLE: MassSigningRun = { kind: "idle", failure: null };

/** Qué ha pasado con un documento de la lista, para su fila. */
type RowState =
  | { kind: "before" }
  | { kind: "waiting" }
  | { kind: "current" }
  | { kind: "signed" }
  | { kind: "withoutSeal" }
  | { kind: "failed"; reason: string }
  | { kind: "stopped" };

function outcomeState(outcome: MassSigningOutcome, t: TFunction): RowState {
  if (outcome.failure === null) {
    return outcome.withoutVisibleSignature ? { kind: "withoutSeal" } : { kind: "signed" };
  }
  return outcome.failure.situation === "cancelled"
    ? { kind: "stopped" }
    : { kind: "failed", reason: errorText(outcome.failure.situation, t).title };
}

function rowStates(
  list: MassSigningList,
  run: MassSigningRun,
  t: TFunction,
): ReadonlyMap<string, RowState> {
  const states = new Map<string, RowState>();
  if (run.kind === "idle") return states;
  const done = run.kind === "finished" ? finishedOutcomes(run) : run.outcomes;
  let current = true;
  for (const row of list.documents.filter((one) => one.refusal === null)) {
    const outcome = done[row.id];
    if (outcome) {
      states.set(row.id, outcomeState(outcome, t));
    } else if (run.kind === "signing") {
      states.set(row.id, { kind: current ? "current" : "waiting" });
      current = false;
    }
  }
  return states;
}

function finishedOutcomes(run: Extract<MassSigningRun, { kind: "finished" }>) {
  return Object.fromEntries(run.report.documents.map((outcome) => [outcome.id, outcome]));
}

function hasProblem(state: RowState | undefined) {
  return state !== undefined && state.kind !== "signed" && state.kind !== "before";
}

/** Las dos pestañas del centro de la Firma masiva y lo que enseña la elegida. */
export function MassSigningCenter({
  list,
  view,
  onViewChange,
  templateRow,
  onChooseTemplate,
  template,
  onAdd,
  run = IDLE,
  onStop = () => {},
  notice = null,
}: MassSigningCenterProps) {
  const { t } = useTranslation();
  const [onlyProblems, setOnlyProblems] = useState(false);
  const admitted = list.documents.filter((row) => row.refusal === null);
  const states = rowStates(list, run, t);
  const finished = run.kind === "finished";
  const shown =
    onlyProblems && finished
      ? list.documents.filter((row) => hasProblem(states.get(row.id)))
      : list.documents;
  return (
    <div className="mass-signing">
      <div className="mass-signing__strip rf-caption">
        <Tabs
          aria-label={t("massSigning.views")}
          variant="underline"
          className="mass-signing__views"
        >
          <Tab selected={view === "documents"} onClick={() => onViewChange("documents")}>
            {t("massSigning.documents", { total: list.documents.length })}
          </Tab>
          <Tab selected={view === "template"} onClick={() => onViewChange("template")}>
            {t("massSigning.template")}
          </Tab>
        </Tabs>
        <span className="mass-signing__note" role={notice ? "status" : undefined}>
          {notice ??
            (view === "template" && templateRow?.pagesUnresolved
              ? onlyPages(templateRow, t)
              : null)}
        </span>
        {view === "template" && templateRow !== null && (
          <div className="mass-signing__choice">
            <Select
              label={t("massSigning.templateChoice")}
              hideLabel
              value={templateRow.id}
              options={admitted.map((row) => ({ value: row.id, label: row.name }))}
              onChange={onChooseTemplate}
            />
          </div>
        )}
        {view === "documents" && run.kind === "idle" && <AddMenu onAdd={onAdd} />}
        {view === "documents" && finished && (
          <Button
            variant="ghost"
            className="mass-signing__problems"
            aria-pressed={onlyProblems}
            onClick={() => setOnlyProblems((was) => !was)}
          >
            {t("massSigning.result.onlyProblems")}
          </Button>
        )}
      </div>
      {view === "template" ? (
        <div className="mass-signing__template">{template}</div>
      ) : (
        <div className="mass-signing__list">
          {run.kind === "signing" && (
            <Progress admitted={admitted} states={states} stopping={run.stopping} onStop={onStop} />
          )}
          <MassSigningTable documents={shown} states={states} />
          {list.skipped > 0 && (
            <p className="rf-caption mass-signing__skipped">
              {t("massSigning.skipped", { count: list.skipped })}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

function AddMenu({ onAdd }: { onAdd: (gesture: MassSigningGesture) => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const close = useCallback(() => setOpen(false), []);
  return (
    <div className="mass-signing__add" ref={anchor}>
      <Button
        variant="ghost"
        ref={trigger}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onClick={() => setOpen((was) => !was)}
      >
        {t("massSigning.add")}
      </Button>
      <Menu
        open={open}
        onClose={close}
        anchorRef={anchor}
        returnFocusRef={trigger}
        id={menuId}
        className="open-menu open-menu--right"
      >
        <MenuItem
          onClick={() => {
            close();
            onAdd("files");
          }}
        >
          {t("massSigning.files")}
        </MenuItem>
        <MassSigningMenuItems
          onChoose={(gesture) => {
            close();
            onAdd(gesture);
          }}
        />
      </Menu>
    </div>
  );
}

/** La barra de «Firmando K de N» con el documento en curso y, bajo ella, «Detener». */
function Progress({
  admitted,
  states,
  stopping,
  onStop,
}: {
  admitted: readonly MassSigningRow[];
  states: ReadonlyMap<string, RowState>;
  stopping: boolean;
  onStop: () => void;
}) {
  const { t } = useTranslation();
  const done = admitted.filter(
    (row) => !["current", "waiting"].includes(states.get(row.id)?.kind ?? ""),
  ).length;
  const current = admitted.find((row) => states.get(row.id)?.kind === "current");
  return (
    <div className="mass-signing__progress">
      <div className="mass-signing__progress-line">
        <span className="rf-body">
          {t("massSigning.progress", {
            current: Math.min(done + 1, admitted.length),
            total: admitted.length,
          })}
        </span>
        <span className="rf-caption mass-signing__muted">{current?.name}</span>
      </div>
      <ProgressBar
        value={done}
        max={Math.max(admitted.length, 1)}
        aria-label={t("massSigning.progressLabel")}
      />
      <div>
        <Button variant="secondary" disabled={stopping} onClick={onStop}>
          {t("massSigning.stop")}
        </Button>
      </div>
    </div>
  );
}

/** La tabla de la lista: los admitidos con su estado y, al final, tachados, los que quedan fuera. */
function MassSigningTable({
  documents,
  states,
}: {
  documents: readonly MassSigningRow[];
  states: ReadonlyMap<string, RowState>;
}) {
  const { t } = useTranslation();
  const ordered = [
    ...documents.filter((row) => row.refusal === null),
    ...documents.filter((row) => row.refusal !== null),
  ];
  return (
    <table className="rf-body mass-signing__table" aria-label={t("massSigning.table")}>
      <thead>
        <tr className="rf-label">
          <th scope="col">{t("massSigning.columns.document")}</th>
          <th scope="col">{t("massSigning.columns.folder")}</th>
          <th scope="col">{t("massSigning.columns.pages")}</th>
          <th scope="col">{t("massSigning.columns.state")}</th>
        </tr>
      </thead>
      <tbody>
        {ordered.map((row) => (
          <tr key={row.id} className={row.refusal ? "mass-signing__row--out" : undefined}>
            <td>
              <span className={row.refusal ? "mass-signing__out" : undefined}>{row.name}</span>
              <Reason row={row} state={states.get(row.id)} />
            </td>
            <td className="rf-caption mass-signing__muted">{row.folder}</td>
            <td className="rf-caption mass-signing__muted">{row.refusal ? null : row.pages}</td>
            <td>
              <StateCell row={row} state={states.get(row.id)} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Reason({ row, state }: { row: MassSigningRow; state: RowState | undefined }) {
  const { t } = useTranslation();
  if (state?.kind === "failed") {
    return <div className="rf-caption mass-signing__muted">{state.reason}</div>;
  }
  if (state?.kind === "withoutSeal") {
    return <div className="rf-caption mass-signing__muted">{onlyPages(row, t)}</div>;
  }
  return null;
}

function progressState(kind: Exclude<RowState["kind"], "before">, t: TFunction) {
  switch (kind) {
    case "waiting":
      return [null, t("massSigning.row.waiting")] as const;
    case "current":
      return ["loading", t("massSigning.row.current")] as const;
    case "signed":
      return ["success", t("massSigning.row.signed")] as const;
    case "withoutSeal":
      return ["warning", t("massSigning.row.unsealed")] as const;
    case "failed":
      return ["failure", t("massSigning.row.failed")] as const;
    case "stopped":
      return [null, t("massSigning.row.stopped")] as const;
  }
}

function StateCell({ row, state }: { row: MassSigningRow; state: RowState | undefined }) {
  const { t } = useTranslation();
  if (row.refusal !== null) {
    return <span className="rf-caption">{outReason(row.refusal.situation, t)}</span>;
  }
  if (state !== undefined && state.kind !== "before") {
    const [icon, text] = progressState(state.kind, t);
    return (
      <span
        className={`rf-caption mass-signing__state${state.kind === "failed" ? " mass-signing__state--failed" : ""}`}
      >
        {icon && <Icon name={icon} size={14} />}
        <span>{text}</span>
      </span>
    );
  }
  const [icon, text] = row.pagesUnresolved
    ? (["warning", onlyPages(row, t)] as const)
    : row.previousSignatures
      ? (["signed", t("massSigning.row.previous")] as const)
      : (["documentPdf", t("massSigning.row.ready")] as const);
  return (
    <span className="rf-caption mass-signing__state">
      <Icon name={icon} size={14} />
      <span>{text}</span>
    </span>
  );
}

function onlyPages(row: MassSigningRow, t: TFunction) {
  return t("massSigning.row.onlyPages", { count: row.pages ?? 0 });
}

function outReason(situation: string, t: TFunction) {
  switch (situation) {
    case "documentEncrypted":
      return t("massSigning.row.out.documentEncrypted");
    case "documentCertified":
      return t("massSigning.row.out.documentCertified");
    case "documentUnreadable":
      return t("massSigning.row.out.unreadable");
    default:
      return t("massSigning.row.out.other");
  }
}
