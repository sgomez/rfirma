import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { renderApp } from "./testing/harness";

const SEVERAL = "Suelta para firmar varios documentos";
const ONE = "Suelta para abrir el documento";

describe("App, el velo del arrastre", () => {
  it("says several documents will be signed when several files or a folder are dragged in", async () => {
    const { drops } = renderApp();

    act(() => drops.drag("several"));

    expect(await screen.findByText(SEVERAL)).toBeInTheDocument();
    expect(screen.queryByText(ONE)).not.toBeInTheDocument();
  });

  it("says the document will open when a single PDF is dragged in", async () => {
    const { drops } = renderApp();

    act(() => drops.drag("one"));

    expect(await screen.findByText(ONE)).toBeInTheDocument();
  });

  it("goes away when the drag leaves", async () => {
    const { drops } = renderApp();
    act(() => drops.drag("several"));
    await screen.findByText(SEVERAL);

    act(() => drops.drag(null));

    expect(screen.queryByText(SEVERAL)).not.toBeInTheDocument();
  });

  it("goes away when something is dropped", async () => {
    const { drops } = renderApp();
    act(() => drops.drag("one"));
    await screen.findByText(ONE);

    act(() => drops.drop({ document: null, alsoEntering: [], failure: null, discarded: 0 }));

    expect(screen.queryByText(ONE)).not.toBeInTheDocument();
  });

  it("is not there when nothing is being dragged", () => {
    renderApp();

    expect(screen.queryByText(SEVERAL)).not.toBeInTheDocument();
    expect(screen.queryByText(ONE)).not.toBeInTheDocument();
  });
});
