//! Los dobles y ayudas de las pruebas de Preferencias (`defaults`, `renderView`, `openTab`, `anInstalledCertificate`), que usan también las de `App` y del asistente.

import { screen } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { inMemoryGoogleAccount } from "../../rounds/googleAccount";
import { inMemorySiteDefault } from "../../signing/certificate";
import { renderWithCatalog } from "../../testing/render";
import { PreferencesView } from "../PreferencesView";
import { defaults } from "./fixtures";

const noop = async () => {};

export function renderView(props: Partial<Parameters<typeof PreferencesView>[0]> = {}) {
  return renderWithCatalog(
    <PreferencesView
      preferences={defaults}
      onChooseDestination={noop}
      onChange={noop}
      onForgetActivity={noop}
      installedCertificates={[]}
      siteDefault={{ store: inMemorySiteDefault(), listing: { kind: "listed", certificates: [] } }}
      onInstallCertificate={async () => true}
      onRemoveCertificate={noop}
      onEmptyStore={noop}
      googleAccount={inMemoryGoogleAccount()}
      rounds={[]}
      onClose={noop}
      {...props}
    />,
  );
}

/** Pasa al panel de la pestaña dada, por su nombre en el índice. */
export async function openTab(user: UserEvent, name: string) {
  await user.click(screen.getByRole("tab", { name }));
}

export { anInstalledCertificate, defaults } from "./fixtures";
