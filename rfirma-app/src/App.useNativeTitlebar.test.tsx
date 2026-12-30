import { renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";
import { type TitlebarHandlers, useNativeTitlebar } from "./App.useNativeTitlebar";
import { inMemoryNativeTitlebar } from "./shell/nativeTitlebar";
import { CatalogProvider } from "./testing/render";

const ignored: TitlebarHandlers = {
  open: () => {},
  status: () => {},
  preferences: () => {},
  feedback: () => {},
  about: () => {},
  clearRecents: () => {},
  massSigningFolder: () => {},
  recent: () => {},
};

function listen(handlers: Partial<TitlebarHandlers>) {
  const titlebar = inMemoryNativeTitlebar();
  renderHook(() => useNativeTitlebar(titlebar, true, false, [], [], { ...ignored, ...handlers }), {
    wrapper: ({ children }: { children: ReactNode }) => (
      <CatalogProvider language="es">{children}</CatalogProvider>
    ),
  });
  return titlebar;
}

// Grada A: el gancho con el doble de la barra de título GTK.
describe("useNativeTitlebar with the shared documents actions", () => {
  it("hands opening a link, and opening and removing a round, to the window", () => {
    const openLink = vi.fn();
    const openRound = vi.fn();
    const removeRound = vi.fn();
    const titlebar = listen({ openLink, openRound, removeRound });

    titlebar.press({ action: "openLink" });
    titlebar.press({ action: "openRound", id: "contrato" });
    titlebar.press({ action: "removeRound", id: "acta" });

    expect(openLink).toHaveBeenCalledOnce();
    expect(openRound).toHaveBeenCalledWith("contrato");
    expect(removeRound).toHaveBeenCalledWith("acta");
  });

  it("ignores them while the window has nothing to do with them", () => {
    const titlebar = listen({});

    expect(() => {
      titlebar.press({ action: "openLink" });
      titlebar.press({ action: "openRound", id: "contrato" });
      titlebar.press({ action: "removeRound", id: "acta" });
    }).not.toThrow();
  });
});
