import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";
import { createI18n } from "../i18n/i18n";
import { LanguageProvider } from "../i18n/LanguageProvider";
import { inMemoryLanguagePreference } from "../i18n/preference";
import { PlacementBlock } from "./PlacementBlock";
import type { Placement, UserSpaceRect } from "./pageSets";
import { type PlacementState, type StandardRectOn, usePlacement } from "./usePlacement";

const PAGE_COUNT = 27;

const RECT: UserSpaceRect = { x0: 100, y0: 100, x1: 300, y1: 180 };

const standardRectOn: StandardRectOn = async (page) => ({
  x0: page,
  y0: page,
  x1: page + 100,
  y1: page + 40,
});

type Language = Parameters<typeof createI18n>[0];

function catalogIn(language: Language) {
  const i18n = createI18n(language);
  return function WithCatalog({ children }: { children: ReactNode }) {
    return (
      <LanguageProvider i18n={i18n} preference={inMemoryLanguagePreference(language)}>
        {children}
      </LanguageProvider>
    );
  };
}

function renderBlock(saved: Placement | null, language: Language = "es") {
  const onChange = vi.fn();
  const document = { placement: saved, pageCount: PAGE_COUNT };
  const state: { current: PlacementState | null } = { current: null };
  function Live() {
    const placement = usePlacement({ document, standardRectOn, pageBoundsOn: null, onChange });
    state.current = placement;
    return <PlacementBlock state={placement} />;
  }
  render(<Live />, { wrapper: catalogIn(language) });
  const latest = () => {
    if (state.current === null) throw new Error("el bloque no se ha pintado");
    return state.current;
  };
  return { onChange, latest };
}

const onPageThree: Placement = { rect: RECT, pages: { only: [3] } };
const onThreeAndTen: Placement = { rect: RECT, pages: { only: [3, 10] } };

const field = () => screen.getByRole("textbox", { name: "Páginas de la firma visible" });
const radio = (name: string) => screen.getByRole("radio", { name });

describe("PlacementBlock", () => {
  it("moves along the segmented group with the arrow keys", async () => {
    const user = userEvent.setup();
    renderBlock(onPageThree);

    radio("Una página").focus();
    await user.keyboard("{ArrowRight}");

    expect(radio("Varias")).toBeChecked();
    expect(radio("Varias")).toHaveFocus();

    await user.keyboard("{ArrowLeft}{ArrowLeft}");

    expect(radio("Todas")).toBeChecked();
  });

  it("moves the box to the page in view under «one page» instead of adding it", async () => {
    const user = userEvent.setup();
    const { latest } = renderBlock(onPageThree);
    act(() => latest().viewPage(7));

    expect(screen.getByText("En la página 3")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ponerla aquí" }));

    expect(screen.getByText("En la página 7")).toBeInTheDocument();
    expect(latest().placement?.pages).toEqual({ only: [7] });
  });

  it("offers no page button under «one page» on the page that has it", () => {
    renderBlock(onPageThree);

    expect(screen.queryByRole("button", { name: /aquí/ })).not.toBeInTheDocument();
  });

  it("takes the page in view off under «several» when that page has it", async () => {
    const user = userEvent.setup();
    const { latest } = renderBlock(onThreeAndTen);
    act(() => latest().viewPage(10));

    await user.click(screen.getByRole("button", { name: "Quitarla de aquí" }));

    expect(field()).toHaveValue("3");
  });

  it("puts the page in view on under «several» when that page lacks it", async () => {
    const user = userEvent.setup();
    const { latest } = renderBlock(onThreeAndTen);
    act(() => latest().viewPage(5));

    await user.click(screen.getByRole("button", { name: "Ponerla aquí" }));

    expect(field()).toHaveValue("3,5,10");
  });

  it("writes -1 under «several» when the page put on is the last one", async () => {
    const user = userEvent.setup();
    const { latest } = renderBlock(onThreeAndTen);
    act(() => latest().viewPage(PAGE_COUNT));

    await user.click(screen.getByRole("button", { name: "Ponerla aquí" }));

    expect(field()).toHaveValue("3,10,-1");
    expect(latest().placement?.pages).toEqual({ relative: "3,10,-1" });
  });

  it("shows nothing under «all pages»", async () => {
    const user = userEvent.setup();
    renderBlock(onPageThree);

    await user.click(radio("Todas"));

    expect(screen.queryByText("En la página 3")).not.toBeInTheDocument();
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("keeps the page of the box on the round trip one page, all and one page again", async () => {
    const user = userEvent.setup();
    renderBlock(onPageThree);

    await user.click(radio("Todas"));
    await user.click(radio("Una página"));

    expect(screen.getByText("En la página 3")).toBeInTheDocument();
  });

  it("starts «several» for the first time with the page of «one page»", async () => {
    const user = userEvent.setup();
    renderBlock(onPageThree);

    await user.click(radio("Varias"));

    expect(field()).toHaveValue("3");
  });

  it("places what the field says, in the everyday print format", () => {
    const { latest } = renderBlock(onThreeAndTen);

    fireEvent.change(field(), { target: { value: "1,2-3,10-20" } });

    expect(latest().placement?.pages).toEqual({
      only: [1, 2, 3, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20],
    });
    expect(field()).toHaveValue("1,2-3,10-20");
  });

  it("does not rewrite what is being typed", async () => {
    const user = userEvent.setup();
    const { latest } = renderBlock(onThreeAndTen);

    await user.clear(field());
    await user.type(field(), "1,3");

    expect(field()).toHaveValue("1,3");
    expect(latest().placement?.pages).toEqual({ only: [1, 3] });
  });

  it.each([
    ["3-1", "«3-1» va al revés"],
    ["0", "No hay página 0"],
    ["99", "Solo hay 27 páginas"],
    ["1;2", "Separa las páginas con comas"],
    ["-30", "Solo hay 27 páginas"],
    ["-30--1", "Solo hay 27 páginas"],
    ["-1--3", "«-1--3» va al revés"],
  ])("says why, short, and applies nothing of %s", (typed, said) => {
    const { onChange, latest } = renderBlock(onThreeAndTen);

    fireEvent.change(field(), { target: { value: typed } });

    expect(screen.getByText(said)).toBeInTheDocument();
    expect(field()).toHaveAttribute("aria-invalid", "true");
    expect(screen.queryByRole("button", { name: /aquí/ })).not.toBeInTheDocument();
    expect(onChange).not.toHaveBeenCalled();
    expect(latest().placement?.pages).toEqual({ only: [3, 10] });
  });

  it("says the empty field instead of taking the box away with it", () => {
    const { onChange, latest } = renderBlock(onThreeAndTen);

    fireEvent.change(field(), { target: { value: "" } });

    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByText("Escribe las páginas")).toBeInTheDocument();
    expect(latest().rangeError).toEqual({ kind: "empty" });

    fireEvent.change(field(), { target: { value: "5" } });

    expect(latest().placement?.pages).toEqual({ only: [5] });
  });

  it("rewrites the field when a page is taken off from the viewer", async () => {
    const { latest } = renderBlock({
      rect: RECT,
      pages: { only: [3, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20] },
    });
    expect(field()).toHaveValue("3,10-20");

    act(() => latest().unsealPage(12));

    await waitFor(() => expect(field()).toHaveValue("3,10-11,13-20"));
  });

  it("places the last page, as written, when the field says -1", () => {
    const { latest } = renderBlock(onThreeAndTen);

    fireEvent.change(field(), { target: { value: "-1" } });

    expect(latest().placement?.pages).toEqual({ relative: "-1" });
    expect(latest().rangeError).toBeNull();
    expect(field()).toHaveValue("-1");
  });

  it("shows no fixed hint under the field", () => {
    renderBlock(onThreeAndTen);

    expect(screen.queryByText("-1 es la última")).not.toBeInTheDocument();
  });

  it.each([
    ["2", "La página 2"],
    ["2-5", "De la página 2 a la 5"],
    ["-1", "La última página"],
    ["-3--1", "Las 3 últimas páginas"],
    ["3--1", "De la página 3 a la última"],
    ["1, -1", "Las páginas 1 y la última"],
    ["1,3,7", "Las páginas 1, 3 y 7"],
    ["1-3,-3--1", "Las páginas 1 a 3 y las 3 últimas"],
    ["-2", "En este documento, la página 26"],
    ["-4--2", "En este documento, de la página 24 a la 26"],
    ["1,-2", "En este documento, las páginas 1 y 26"],
  ])("echoes %s as «%s»", (typed, said) => {
    renderBlock(onThreeAndTen);

    fireEvent.change(field(), { target: { value: typed } });

    expect(screen.getByText(said)).toBeInTheDocument();
  });

  it("echoes the field as it is written right after opening, without typing", () => {
    renderBlock(onThreeAndTen);

    expect(screen.getByText("Las páginas 3 y 10")).toBeInTheDocument();
  });

  it("echoes nothing while the field has an error, and the error stays inline", () => {
    renderBlock(onThreeAndTen);

    fireEvent.change(field(), { target: { value: "5-3" } });

    expect(screen.getByText("«5-3» va al revés")).toBeInTheDocument();
    expect(screen.queryByText(/^(La|Las|De la|En este) /)).not.toBeInTheDocument();
  });

  it.each([
    ["ca", "1,3,-3--1", "Les pàgines 1, 3 i les 3 últimes"],
    ["en", "-3--1", "The last 3 pages"],
    ["en", "-2--1", "The last 2 pages"],
  ] as const)("says the echo in the language of the window (%s, %s)", (language, typed, said) => {
    renderBlock(onThreeAndTen, language);

    fireEvent.change(screen.getByRole("textbox"), { target: { value: typed } });

    expect(screen.getByText(said)).toBeInTheDocument();
  });

  it("brings back the pages from the end of a remembered placement as they were written", () => {
    renderBlock({ rect: RECT, pages: { relative: "1,-3--1" } });

    expect(radio("Varias")).toBeChecked();
    expect(field()).toHaveValue("1,-3--1");
  });

  it("keeps -1 in the field when a page is sealed from the viewer", async () => {
    const { latest } = renderBlock({ rect: RECT, pages: { relative: "-1" } });

    act(() => latest().sealPage(RECT, 2));

    await waitFor(() => expect(field()).toHaveValue("2,-1"));
  });

  it("turns the range from the end into numbers when its page is taken off from the viewer", async () => {
    const { latest } = renderBlock({ rect: RECT, pages: { relative: "-3--1" } });

    act(() => latest().unsealPage(27));

    await waitFor(() => expect(field()).toHaveValue("25-26"));
  });
});
