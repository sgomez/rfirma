//! La lista de la Firma en lote como árbol de las subcarpetas de lo que entró, con cada carpeta de entrada como nivel si entró más de una: en cada carpeta, primero sus subcarpetas y luego sus documentos, con los rechazados al final. Sin React.

import type { MassSigningRow } from "./massSigning";

/** Una carpeta del árbol; la raíz, sin nombre, es la carpeta que entró o los ficheros sueltos. */
export interface MassSigningFolder {
  id: string;
  name: string;
  folders: MassSigningFolder[];
  rows: MassSigningRow[];
}

function segments(folder: string | null): string[] {
  return (folder ?? "").split(/[\\/]/).filter(Boolean);
}

function enteredFolders(documents: readonly MassSigningRow[]): Set<string> {
  return new Set(documents.flatMap((row) => segments(row.folder).slice(0, 1)));
}

function childOf(parent: MassSigningFolder, name: string): MassSigningFolder {
  const id = `${parent.id}/${name}`;
  const found = parent.folders.find((folder) => folder.id === id);
  if (found) return found;
  const made: MassSigningFolder = { id, name, folders: [], rows: [] };
  parent.folders.push(made);
  return made;
}

function refusedLast(folder: MassSigningFolder): MassSigningFolder {
  return {
    ...folder,
    folders: folder.folders.map(refusedLast),
    rows: [
      ...folder.rows.filter((row) => row.refusal === null),
      ...folder.rows.filter((row) => row.refusal !== null),
    ],
  };
}

/** El árbol de los documentos, con las carpetas en el orden en que aparecen. */
export function treeOf(documents: readonly MassSigningRow[]): MassSigningFolder {
  const root: MassSigningFolder = { id: "folder:", name: "", folders: [], rows: [] };
  const skipped = enteredFolders(documents).size > 1 ? 0 : 1;
  for (const row of documents) {
    segments(row.folder).slice(skipped).reduce(childOf, root).rows.push(row);
  }
  return refusedLast(root);
}

/** Las subcarpetas de `folder` a cualquier profundidad, sin ella. */
export function foldersIn(folder: MassSigningFolder): MassSigningFolder[] {
  return folder.folders.flatMap((child) => [child, ...foldersIn(child)]);
}

/** Los admitidos de `folder` y sus subcarpetas, en el orden en que se ven. */
export function admittedUnder(folder: MassSigningFolder): MassSigningRow[] {
  return [
    ...folder.folders.flatMap(admittedUnder),
    ...folder.rows.filter((row) => row.refusal === null),
  ];
}

/** Los admitidos en el orden en que se ven, que es el que recorren ↑ y ↓. */
export function admittedInOrder(documents: readonly MassSigningRow[]): MassSigningRow[] {
  return admittedUnder(treeOf(documents));
}
