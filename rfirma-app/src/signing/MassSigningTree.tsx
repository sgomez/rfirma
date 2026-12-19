//! La lista de la Firma masiva como árbol de carpetas sobre `Tree` de react-aria: casillas de tres estados mientras se revisa, el estado de cada fila y la fila elegida.

import type { TFunction } from "i18next";
import { type KeyboardEvent, useState } from "react";
import { Button, Checkbox, type Key, Tree, TreeItem, TreeItemContent } from "react-aria-components";
import { useTranslation } from "react-i18next";
import { Icon } from "../design-system/icons";
import type { MassSigningRow } from "./massSigning";
import { admittedUnder, foldersIn, type MassSigningFolder, treeOf } from "./massSigningTree";
import "./MassSigningTree.css";

/** Qué ha pasado con un documento de la lista, para su fila. */
export type RowState =
  | { kind: "before" }
  | { kind: "waiting" }
  | { kind: "current" }
  | { kind: "signed" }
  | { kind: "withoutSeal" }
  | { kind: "failed"; reason: string }
  | { kind: "stopped" };

interface MassSigningTreeProps {
  documents: readonly MassSigningRow[];
  states: ReadonlyMap<string, RowState>;
  /** Si los que fallan van primeros en su carpeta, como en el resultado. */
  failedFirst: boolean;
  chosenId: string | null;
  onChoose: ((id: string) => void) | null;
  /** Sin él no hay casillas: se está firmando o ya se firmó. */
  onMark: ((ids: readonly string[], included: boolean) => void) | null;
  pagesInError: boolean;
}

export function MassSigningTree({
  documents,
  states,
  failedFirst,
  chosenId,
  onChoose,
  onMark,
  pagesInError,
}: MassSigningTreeProps) {
  const { t } = useTranslation();
  const root = treeOf(documents);
  const folders = foldersIn(root);
  const [expanded, setExpanded] = useState<Set<Key>>(() => new Set(folders.map(({ id }) => id)));
  const isRow = (key: Key) => documents.some((row) => row.id === key);
  const marked = (folder: MassSigningFolder) => admittedUnder(folder).filter((row) => row.included);
  const fullyMarked = (folder: MassSigningFolder) =>
    admittedUnder(folder).length > 0 && marked(folder).length === admittedUnder(folder).length;
  const markFolder = (folder: MassSigningFolder) =>
    onMark?.(
      admittedUnder(folder).map((row) => row.id),
      !fullyMarked(folder),
    );
  const markRow = (row: MassSigningRow) => onMark?.([row.id], !row.included);
  const markWithSpace = (event: KeyboardEvent<HTMLDivElement>) => {
    const key = (event.target as HTMLElement).closest("[role=row]")?.getAttribute("data-key");
    if (event.key !== " " || onMark === null || !key || event.target instanceof HTMLInputElement)
      return;
    const folder = folders.find(({ id }) => id === key);
    const row = documents.find(({ id }) => id === key);
    if (folder) markFolder(folder);
    else if (row && row.refusal === null) markRow(row);
    else return;
    event.preventDefault();
    event.stopPropagation();
  };
  const toggle = (key: Key) =>
    setExpanded((was) => {
      const next = new Set(was);
      next.has(key) ? next.delete(key) : next.add(key);
      return next;
    });

  const rowsOf = (folder: MassSigningFolder) =>
    failedFirst ? failedOnTop(folder.rows, states) : folder.rows;

  const renderFolder = (folder: MassSigningFolder) => (
    <TreeItem key={folder.id} id={folder.id} textValue={folder.name} className="mass-tree__item">
      <TreeItemContent>
        {({ isExpanded }) => (
          <div className="mass-tree__line">
            {onMark !== null && (
              <Selector
                label={t("massSigning.include", { name: folder.name })}
                on={fullyMarked(folder)}
                partly={marked(folder).length > 0 && !fullyMarked(folder)}
                hidden={admittedUnder(folder).length === 0}
                onChange={() => markFolder(folder)}
              />
            )}
            <Button slot="chevron" className="mass-tree__chevron">
              <Icon name={isExpanded ? "expanded" : "collapsed"} size={12} />
            </Button>
            <Icon name="folder" size={14} />
            <span className="mass-tree__name">{folder.name}</span>
            <FolderCount folder={folder} />
          </div>
        )}
      </TreeItemContent>
      {folder.folders.map(renderFolder)}
      {rowsOf(folder).map(renderRow)}
    </TreeItem>
  );

  const renderRow = (row: MassSigningRow) => (
    <TreeItem
      key={row.id}
      id={row.id}
      textValue={row.name}
      className="mass-tree__item"
      data-out={row.refusal !== null || undefined}
      data-left={(row.refusal === null && !row.included) || undefined}
    >
      <TreeItemContent>
        <div className="mass-tree__line">
          {onMark !== null && (
            <Selector
              label={t("massSigning.include", { name: row.name })}
              on={row.refusal === null && row.included}
              disabled={row.refusal !== null}
              onChange={() => markRow(row)}
            />
          )}
          <span className="mass-tree__chevron" />
          <Icon name="documentPdf" size={14} />
          <span className="mass-tree__text">
            <span className="mass-tree__name">{row.name}</span>
            <Reason row={row} state={states.get(row.id)} />
          </span>
          <StateCell
            row={row}
            state={states.get(row.id)}
            pagesInError={pagesInError}
            compact={onChoose !== null}
          />
        </div>
      </TreeItemContent>
    </TreeItem>
  );

  return (
    <div onKeyDownCapture={markWithSpace}>
      <Tree
        aria-label={t("massSigning.table")}
        className="rf-body mass-tree"
        selectionMode={onChoose === null ? "none" : "single"}
        selectionBehavior="replace"
        disallowEmptySelection
        selectedKeys={chosenId === null ? [] : [chosenId]}
        onSelectionChange={(keys) => {
          const [key] = keys === "all" ? [] : keys;
          if (key !== undefined && isRow(key)) onChoose?.(String(key));
        }}
        disabledKeys={[
          ...folders.map(({ id }) => id),
          ...documents.filter((row) => row.refusal !== null).map((row) => row.id),
        ]}
        disabledBehavior="selection"
        expandedKeys={expanded}
        onExpandedChange={setExpanded}
        onAction={(key) => {
          if (!isRow(key)) toggle(key);
        }}
      >
        {root.folders.map(renderFolder)}
        {rowsOf(root).map(renderRow)}
      </Tree>
    </div>
  );
}

function Selector({
  label,
  on,
  partly = false,
  disabled = false,
  hidden = false,
  onChange,
}: {
  label: string;
  on: boolean;
  partly?: boolean;
  disabled?: boolean;
  hidden?: boolean;
  onChange: () => void;
}) {
  if (hidden) return <span className="mass-tree__check" />;
  return (
    <Checkbox
      aria-label={label}
      isSelected={on}
      isIndeterminate={partly}
      isDisabled={disabled}
      onChange={onChange}
      className="mass-tree__check"
    >
      {({ isSelected, isIndeterminate }) => (
        <span className="mass-tree__box">
          {isSelected && !isIndeterminate && <Icon name="done" size={12} strokeWidth={3} />}
        </span>
      )}
    </Checkbox>
  );
}

function FolderCount({ folder }: { folder: MassSigningFolder }) {
  const { t } = useTranslation();
  const admitted = admittedUnder(folder);
  if (admitted.length === 0) return null;
  const on = admitted.filter((row) => row.included).length;
  return (
    <span className="rf-caption mass-tree__count">
      {on === admitted.length ? on : t("massSigning.groupSome", { on, total: admitted.length })}
    </span>
  );
}

function failedOnTop(rows: readonly MassSigningRow[], states: ReadonlyMap<string, RowState>) {
  const failed = (row: MassSigningRow) => {
    const kind = states.get(row.id)?.kind;
    return kind === "failed" || kind === "stopped";
  };
  return [...rows.filter(failed), ...rows.filter((row) => !failed(row))];
}

function Reason({ row, state }: { row: MassSigningRow; state: RowState | undefined }) {
  const { t } = useTranslation();
  if (state?.kind === "failed") {
    return <span className="rf-caption mass-tree__muted">{state.reason}</span>;
  }
  if (state?.kind === "withoutSeal") {
    return <span className="rf-caption mass-tree__muted">{onlyPages(row, t)}</span>;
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

function reviewState(row: MassSigningRow, pagesInError: boolean, t: TFunction) {
  if (row.refusal !== null) return ["notApplicable", outReason(row.refusal.situation, t)] as const;
  if (row.pagesUnresolved && !pagesInError) return ["warning", onlyPages(row, t)] as const;
  if (row.previousSignatures) return ["signed", t("massSigning.row.previous")] as const;
  return null;
}

/** El estado de la fila: un icono con su nombre mientras se revisa, junto al visor; la palabra entera al firmar. */
function StateCell({
  row,
  state,
  pagesInError,
  compact,
}: {
  row: MassSigningRow;
  state: RowState | undefined;
  pagesInError: boolean;
  compact: boolean;
}) {
  const { t } = useTranslation();
  const [icon, text] =
    state !== undefined && state.kind !== "before"
      ? progressState(state.kind, t)
      : (reviewState(row, pagesInError, t) ?? [null, null]);
  if (text === null) return null;
  if (compact && icon !== null) {
    return (
      <span className="mass-tree__state" role="img" aria-label={text} title={text}>
        <Icon name={icon} size={14} />
      </span>
    );
  }
  return (
    <span
      className={`rf-caption mass-tree__state${state?.kind === "failed" ? " mass-tree__state--failed" : ""}`}
    >
      {icon && <Icon name={icon} size={14} />}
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
