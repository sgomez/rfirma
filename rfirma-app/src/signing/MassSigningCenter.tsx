//! El centro de la pestaña de la Firma masiva: el árbol de carpetas con el estado de cada fila y, mientras se revisa, el visor del documento de la fila elegida a su derecha.

import type { TFunction } from "i18next";
import { type ReactNode, useCallback, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Menu, MenuItem } from "../design-system/Menu";
import { ProgressBar } from "../design-system/ProgressBar";
import { MassSigningMenuItems } from "../documents/DocumentTabs";
import { errorText } from "../errors/errorMessage";
import { MassSigningTree, type RowState } from "./MassSigningTree";
import type {
  MassSigningGesture,
  MassSigningList,
  MassSigningOutcome,
  MassSigningRow,
} from "./massSigning";
import { admittedInOrder } from "./massSigningFolders";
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
  const reviewing = run.kind === "idle";
  const finished = run.kind === "finished";
  const included = list.documents.filter((row) => row.included);
  const admitted = admittedInOrder(reviewing ? list.documents : included);
  const states = rowStates(
    included.filter((row) => row.refusal === null),
    run,
    t,
  );
  const shown = reviewing ? list.documents : included;
  const body = (
    <section className="mass-signing__list" aria-label={t("massSigning.list")}>
      <div className="mass-signing__head rf-caption">
        <span className="rf-label mass-signing__title">{headOf(list, included.length, t)}</span>
        <span className="mass-signing__note" role={notice ? "status" : undefined}>
          {notice}
        </span>
        {reviewing && <AddMenu onAdd={onAdd} />}
      </div>
      {run.kind === "signing" && (
        <Progress admitted={admitted} states={states} stopping={run.stopping} onStop={onStop} />
      )}
      <div className="mass-signing__rows">
        <MassSigningTree
          documents={shown}
          states={states}
          failedFirst={finished}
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
