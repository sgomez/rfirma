//! El centro de la pestaña de la Firma masiva: la lista agrupada por subcarpeta con el estado de cada fila y, mientras se revisa, el visor del documento de la fila elegida a su derecha.

import type { TFunction } from "i18next";
import { type KeyboardEvent, type ReactNode, useCallback, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { Menu, MenuItem } from "../design-system/Menu";
import { ProgressBar } from "../design-system/ProgressBar";
import { MassSigningMenuItems } from "../documents/DocumentTabs";
import { errorText } from "../errors/errorMessage";
import type {
  MassSigningGesture,
  MassSigningList,
  MassSigningOutcome,
  MassSigningRow,
} from "./massSigning";
import { admittedInOrder, groupsOf } from "./massSigningGroups";
import type { MassSigningRun } from "./useMassSigning";
import "./MassSigningCenter.css";

interface MassSigningCenterProps {
  list: MassSigningList;
  /** La fila elegida, cuyo documento se ve en el visor. */
  chosen: MassSigningRow | null;
  onChoose: (id: string) => void;
  /** El visor del documento de la fila elegida, solo mientras se revisa. */
  viewer: ReactNode;
  /** Si el campo de páginas tiene un error, con el que ninguna fila dice que le faltan. */
  pagesInError?: boolean;
  onAdd: (gesture: MassSigningGesture) => void;
  /** Marca o desmarca esos documentos para firmarse. */
  onMark?: (ids: readonly string[], included: boolean) => void;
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
  admitted: readonly MassSigningRow[],
  run: MassSigningRun,
  t: TFunction,
): ReadonlyMap<string, RowState> {
  const states = new Map<string, RowState>();
  if (run.kind === "idle") return states;
  const done = run.kind === "finished" ? finishedOutcomes(run) : run.outcomes;
  let current = true;
  for (const row of admitted) {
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

/** La lista a la izquierda y, mientras se revisa, el visor de la fila elegida a la derecha. */
export function MassSigningCenter({
  list,
  chosen,
  onChoose,
  viewer,
  pagesInError = false,
  onAdd,
  onMark = () => {},
  run = IDLE,
  onStop = () => {},
  notice = null,
}: MassSigningCenterProps) {
  const { t } = useTranslation();
  const [onlyProblems, setOnlyProblems] = useState(false);
  const reviewing = run.kind === "idle";
  const finished = run.kind === "finished";
  const included = list.documents.filter((row) => row.included);
  const admitted = admittedInOrder(reviewing ? list.documents : included);
  const states = rowStates(admitted, run, t);
  const shown = reviewing
    ? list.documents
    : onlyProblems && finished
      ? included.filter((row) => hasProblem(states.get(row.id)))
      : included;
  const body = (
    <section className="mass-signing__list" aria-label={t("massSigning.list")}>
      <div className="mass-signing__head rf-caption">
        <span className="rf-label mass-signing__title">{headOf(list, included.length, t)}</span>
        <span className="mass-signing__note" role={notice ? "status" : undefined}>
          {notice}
        </span>
        {reviewing && <AddMenu onAdd={onAdd} />}
        {finished && (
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
      {run.kind === "signing" && (
        <Progress admitted={admitted} states={states} stopping={run.stopping} onStop={onStop} />
      )}
      <div className="mass-signing__rows">
        <MassSigningTable
          documents={shown}
          states={states}
          chosenId={reviewing ? (chosen?.id ?? null) : null}
          onChoose={reviewing ? onChoose : null}
          onMark={reviewing ? onMark : null}
          pagesInError={pagesInError}
        />
      </div>
    </section>
  );
  if (!reviewing) return <div className="mass-signing">{body}</div>;
  return (
    <div className="mass-signing mass-signing--split">
      {body}
      <div className="mass-signing__viewer">{viewer}</div>
    </div>
  );
}

/** La carpeta que entró y cuántos van marcados, o solo cuántos si entraron ficheros sueltos. */
function headOf(list: MassSigningList, marked: number, t: TFunction) {
  const entered = list.documents.find((row) => row.folder !== null)?.folder?.split(/[\\/]/)[0];
  return entered === undefined
    ? t("massSigning.looseHead", { count: marked })
    : t("massSigning.folderHead", { folder: entered, marked });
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

/** La tabla de la lista: un grupo por subcarpeta, con los admitidos y, al final, atenuados, los que quedan fuera. */
function MassSigningTable({
  documents,
  states,
  chosenId,
  onChoose,
  onMark,
  pagesInError,
}: {
  documents: readonly MassSigningRow[];
  states: ReadonlyMap<string, RowState>;
  chosenId: string | null;
  onChoose: ((id: string) => void) | null;
  /** Sin él no hay casillas: se está firmando o ya se firmó. */
  onMark: ((ids: readonly string[], included: boolean) => void) | null;
  pagesInError: boolean;
}) {
  const { t } = useTranslation();
  const table = useRef<HTMLTableElement>(null);
  const groups = groupsOf(documents);
  const order = admittedInOrder(documents);
  const step = (event: KeyboardEvent<HTMLTableElement>) => {
    const by = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (by === 0 || onChoose === null) return;
    event.preventDefault();
    const at = order.findIndex((row) => row.id === chosenId);
    const next = order[Math.min(Math.max(at + by, 0), order.length - 1)];
    if (next === undefined) return;
    onChoose(next.id);
    const buttons = table.current?.querySelectorAll<HTMLButtonElement>("button[data-row]") ?? [];
    [...buttons].find((button) => button.dataset.row === next.id)?.focus();
  };
  return (
    <table
      ref={table}
      className="rf-body mass-signing__table"
      aria-label={t("massSigning.table")}
      onKeyDown={step}
    >
      {groups.map((group) => (
        <tbody key={group.key} aria-label={group.label ?? undefined}>
          {group.label !== null && (
            <tr className="mass-signing__group">
              <th scope="rowgroup" colSpan={3} className="rf-caption">
                <GroupHead label={group.label} rows={group.rows} onMark={onMark} />
              </th>
            </tr>
          )}
          {group.rows.map((row) => (
            <tr
              key={row.id}
              className={rowClass(row, row.id === chosenId)}
              aria-current={row.id === chosenId ? "true" : undefined}
            >
              {onMark !== null && (
                <td className="mass-signing__check-cell">
                  <input
                    type="checkbox"
                    className="mass-signing__check"
                    aria-label={t("massSigning.include", { name: row.name })}
                    checked={row.included}
                    disabled={row.refusal !== null}
                    onChange={(event) => onMark([row.id], event.target.checked)}
                  />
                </td>
              )}
              <td className="mass-signing__name">
                {onChoose === null ? (
                  <span>{row.name}</span>
                ) : (
                  <button
                    type="button"
                    className="mass-signing__choose"
                    data-row={row.id}
                    disabled={row.refusal !== null}
                    tabIndex={row.id === chosenId || chosenId === null ? 0 : -1}
                    onClick={() => onChoose(row.id)}
                  >
                    {row.name}
                  </button>
                )}
                <Reason row={row} state={states.get(row.id)} />
              </td>
              <td className="mass-signing__state-cell">
                <StateCell row={row} state={states.get(row.id)} pagesInError={pagesInError} />
              </td>
            </tr>
          ))}
        </tbody>
      ))}
    </table>
  );
}

/** La cabecera de una subcarpeta: su casilla de tres estados y cuántos van. */
function GroupHead({
  label,
  rows,
  onMark,
}: {
  label: string;
  rows: readonly MassSigningRow[];
  onMark: ((ids: readonly string[], included: boolean) => void) | null;
}) {
  const { t } = useTranslation();
  const admitted = rows.filter((row) => row.refusal === null);
  const on = admitted.filter((row) => row.included).length;
  const partial = on > 0 && on < admitted.length;
  return (
    <>
      {onMark !== null && admitted.length > 0 && (
        <input
          type="checkbox"
          className="mass-signing__check"
          aria-label={t("massSigning.include", { name: label })}
          checked={on === admitted.length}
          ref={(box) => {
            if (box) box.indeterminate = partial;
          }}
          onChange={() =>
            onMark(
              admitted.map((row) => row.id),
              on < admitted.length,
            )
          }
        />
      )}
      <Icon name="folder" size={14} />
      <span>{label}</span>
      {admitted.length > 0 && (
        <span className="mass-signing__count">
          {on === admitted.length ? on : t("massSigning.groupSome", { on, total: admitted.length })}
        </span>
      )}
    </>
  );
}

function rowClass(row: MassSigningRow, chosen: boolean) {
  return [
    "mass-signing__row",
    row.refusal ? "mass-signing__row--out" : "",
    row.refusal === null && !row.included ? "mass-signing__row--left" : "",
    chosen ? "mass-signing__row--chosen" : "",
  ]
    .filter(Boolean)
    .join(" ");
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

function StateCell({
  row,
  state,
  pagesInError,
}: {
  row: MassSigningRow;
  state: RowState | undefined;
  pagesInError: boolean;
}) {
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
  const shortOfPages = row.pagesUnresolved && !pagesInError;
  if (!shortOfPages && !row.previousSignatures) return null;
  const [icon, text] = shortOfPages
    ? (["warning", onlyPages(row, t)] as const)
    : (["signed", t("massSigning.row.previous")] as const);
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
