import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { inMemorySiteDefault, type SiteDefaultStore } from "../signing/certificate";
import { anInstalledCertificate, renderView } from "./testing/harness";

const FIELD = "Certificado por defecto en las sedes";

const ada = anInstalledCertificate();
const charles = anInstalledCertificate({
  id: "2a02",
  holderName: "Charles Babbage",
  stores: ["card"],
  installed: false,
});

const notListed = (store: SiteDefaultStore) => ({
  store,
  listing: { kind: "listed" as const, certificates: [] },
});

const box = () => screen.findByRole("combobox", { name: FIELD });

describe("the default certificate for sites", () => {
  it("shows the one set as default", async () => {
    renderView({
      initialSection: "signing",
      siteDefault: {
        store: inMemorySiteDefault({ kind: "found", certificate: charles }),
        listing: { kind: "listed", certificates: [ada, charles] },
      },
    });

    expect(await within(await box()).findByText("Charles Babbage")).toBeInTheDocument();
  });

  it("says there is none when nothing is set", async () => {
    renderView({
      initialSection: "signing",
      siteDefault: {
        store: inMemorySiteDefault({ kind: "unset" }),
        listing: { kind: "listed", certificates: [ada] },
      },
    });

    expect(await within(await box()).findByText("Ninguno")).toBeInTheDocument();
  });

  it("says the saved one is not available when it is in no store", async () => {
    renderView({
      initialSection: "signing",
      siteDefault: notListed(inMemorySiteDefault({ kind: "notFound" })),
    });

    expect(await within(await box()).findByText("Certificado no disponible")).toBeInTheDocument();
  });

  it("saves the certificate chosen from every store, and shows it", async () => {
    const user = userEvent.setup();
    const store = inMemorySiteDefault({ kind: "unset" }, [ada, charles]);
    const choose = vi.spyOn(store, "chooseSiteDefault");
    renderView({
      initialSection: "signing",
      siteDefault: { store: store, listing: { kind: "listed", certificates: [ada, charles] } },
    });

    await within(await box()).findByText("Ninguno");
    await user.click(await box());
    expect(screen.getAllByRole("option")[0]).toHaveTextContent("Ninguno");
    expect(screen.getAllByRole("option")[0]?.closest('[role="group"]')).toBeNull();
    await user.click(screen.getByRole("option", { name: /Charles Babbage/ }));

    expect(choose).toHaveBeenCalledWith("2a02");
    expect(await within(await box()).findByText("Charles Babbage")).toBeInTheDocument();
  });

  it("removes it when none is chosen, even if it is not available", async () => {
    const user = userEvent.setup();
    const store = inMemorySiteDefault({ kind: "notFound" });
    const forget = vi.spyOn(store, "forgetSiteDefault");
    renderView({ initialSection: "signing", siteDefault: notListed(store) });

    await within(await box()).findByText("Certificado no disponible");
    await user.click(await box());
    await user.click(screen.getByRole("option", { name: "Ninguno" }));

    expect(forget).toHaveBeenCalled();
    expect(await within(await box()).findByText("Ninguno")).toBeInTheDocument();
  });

  it("warns in the signing section when it cannot be saved, and keeps what there was", async () => {
    const user = userEvent.setup();
    const store = inMemorySiteDefault({ kind: "unset" }, [ada]);
    store.chooseSiteDefault = () => Promise.reject(new Error("disco lleno"));
    renderView({
      initialSection: "signing",
      siteDefault: { store: store, listing: { kind: "listed", certificates: [ada] } },
    });

    await within(await box()).findByText("Ninguno");
    await user.click(await box());
    await user.click(screen.getByRole("option", { name: /Ada Lovelace/ }));

    expect(await screen.findByRole("alert")).toBeInTheDocument();
    expect(within(await box()).getByText("Ninguno")).toBeInTheDocument();
  });
});
