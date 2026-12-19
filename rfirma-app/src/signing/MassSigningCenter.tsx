//! El centro de la pestaña de la Firma masiva mientras se revisa: «Documentos (N)», la tabla con el estado de cada fila, y «Plantilla», el visor de un documento del lote elegido en un desplegable.

import type { TFunction } from "i18next";
import { type ReactNode, useCallback, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { Icon } from "../design-system/icons";
import { Menu } from "../design-system/Menu";
import { Select } from "../design-system/Select";
import { Tab, Tabs } from "../design-system/Tabs";
import { MassSigningMenuItems } from "../documents/DocumentTabs";
import type { MassSigningGesture, MassSigningList, MassSigningRow } from "./massSigning";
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
}: MassSigningCenterProps) {
  const { t } = useTranslation();
  const admitted = list.documents.filter((row) => row.refusal === null);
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
        <span className="mass-signing__note">
          {view === "template" && templateRow?.pagesUnresolved && onlyPages(templateRow, t)}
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
        {view === "documents" && list.phase === "reviewing" && <AddMenu onAdd={onAdd} />}
      </div>
      {view === "template" ? (
        <div className="mass-signing__template">{template}</div>
      ) : (
        <div className="mass-signing__list">
          <MassSigningTable documents={list.documents} />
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

/** La tabla de la lista: los admitidos con su estado y, al final, tachados, los que quedan fuera. */
function MassSigningTable({ documents }: { documents: readonly MassSigningRow[] }) {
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
            </td>
            <td className="rf-caption mass-signing__muted">{row.folder}</td>
            <td className="rf-caption mass-signing__muted">{row.refusal ? null : row.pages}</td>
            <td>
              <StateCell row={row} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function StateCell({ row }: { row: MassSigningRow }) {
  const { t } = useTranslation();
  if (row.refusal !== null) {
    return <span className="rf-caption">{outReason(row.refusal.situation, t)}</span>;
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
