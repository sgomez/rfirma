//! Los diálogos de la versión en la ventana principal: «Acerca de» y la instalación de la versión nueva.

import type { ComponentProps } from "react";
import { AboutDialog } from "./about/AboutDialog";
import { InstallUpdateDialog } from "./updates/InstallUpdateDialog";

export type VersionDialog = "about" | "installUpdate" | null;

type VersionDialogsProps = ComponentProps<typeof AboutDialog> & { open: VersionDialog };

export function VersionDialogs({ open, ...about }: VersionDialogsProps) {
  const { newVersion, versions, onClose } = about;
  if (open === "about") return <AboutDialog {...about} />;
  if (open !== "installUpdate" || newVersion === null) return null;
  return <InstallUpdateDialog newVersion={newVersion} versions={versions} onClose={onClose} />;
}
