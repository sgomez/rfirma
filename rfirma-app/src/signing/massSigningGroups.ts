//! La lista de la Firma masiva en el orden en que se enseña: un grupo por subcarpeta de lo que entró, con los rechazados al final de cada uno. Sin React.

import type { MassSigningRow } from "./massSigning";

/** Los documentos de una misma carpeta; `label` es `null` en los que entraron sueltos. */
export interface MassSigningGroup {
  key: string;
  label: string | null;
  rows: readonly MassSigningRow[];
}

function labelOf(folder: string): string {
  const [entered = folder, ...inside] = folder.split(/[\\/]/);
  return inside.length > 0 ? inside.join("/") : entered;
}

/** Los grupos por orden de aparición; sin ningún documento de una carpeta, uno solo y sin nombre. */
export function groupsOf(documents: readonly MassSigningRow[]): MassSigningGroup[] {
  const byFolder = new Map<string | null, MassSigningRow[]>();
  for (const row of documents) {
    byFolder.set(row.folder, [...(byFolder.get(row.folder) ?? []), row]);
  }
  return [...byFolder.entries()].map(([folder, rows]) => ({
    key: folder ?? "",
    label: folder === null ? null : labelOf(folder),
    rows: [...rows.filter((row) => row.refusal === null), ...rows.filter((row) => row.refusal)],
  }));
}

/** Los admitidos en el orden en que se ven, que es el que recorren ↑ y ↓. */
export function admittedInOrder(documents: readonly MassSigningRow[]): MassSigningRow[] {
  return groupsOf(documents).flatMap((group) => group.rows.filter((row) => row.refusal === null));
}
