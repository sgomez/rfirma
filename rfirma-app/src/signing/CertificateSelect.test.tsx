import { fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderWithCatalog } from "../testing/render";
import { CertificateSelect } from "./CertificateSelect";
import type { Certificate } from "./certificate";
import { browserStore } from "./testing/storeMarks";

/**
 * **Grada A**: el selector son datos y una devolución de llamada; no habla con
 * el token.
 */
function aCertificate(overrides: Partial<Certificate> = {}): Certificate {
  return {
    id: "0123456789abcdef0123456789abcdef",
    label: "Firma",
    holderName: "Ada Lovelace Byron",
    stampedSigner: "Ada Lovelace Byron",
    givenName: "Ada",
    surname: "Lovelace Byron",
    idNumber: "99999999R",
    organizationIdentifier: null,
    entityName: null,
    capacity: "personal",
    issuer: "AC FNMT Usuarios",
    certificateSerialNumber: "1234567890",
    stores: ["card"],
    status: { kind: "valid", notAfter: Date.UTC(2028, 2, 15, 12) / 1000 },
    remembered: false,
    siteDefault: false,
    stuck: false,
    installed: false,
    ...overrides,
  };
}

const personal = aCertificate({
  id: "personal",
  stores: [browserStore("Firefox", "Snap"), browserStore("Brave", "Flatpak")],
});
const representative = aCertificate({
  id: "representative",
  entityName: "Reformas Martín SL",
  capacity: "representative",
  organizationIdentifier: "B12345678",
  issuer: "AC Representación",
  stores: ["installed"],
});
const seal = aCertificate({
  id: "seal",
  holderName: "SERVICIO DE PRUEBAS",
  givenName: "",
  surname: "",
  idNumber: "Q0000000J",
  organizationIdentifier: "VATES-Q0000000J",
  capacity: "entitySeal",
});
const expired = aCertificate({
  id: "expired",
  holderName: "Beatriz Núñez",
  status: { kind: "expired", notAfter: Date.UTC(2025, 2, 3, 12) / 1000 },
});
const revoked = aCertificate({
  id: "revoked",
  holderName: "Carlos Peña",
  status: { kind: "revoked", reason: "keyCompromise" },
});

const everyKind: readonly Certificate[] = [expired, representative, revoked, personal];

function renderSelect(props: Partial<Parameters<typeof CertificateSelect>[0]> = {}) {
  const onChoose = vi.fn();
  const { container } = renderWithCatalog(
    <CertificateSelect certificates={everyKind} chosen={null} onChoose={onChoose} {...props} />,
  );
  return { onChoose, container };
}

const box = () => screen.getByRole("combobox", { name: "Certificado" });
const rows = () => screen.getAllByRole("option");

function row(index: number): HTMLElement {
  const found = rows()[index];
  if (found === undefined) throw new Error(`la lista no tiene fila ${index}`);
  return found;
}

describe("CertificateSelect", () => {
  describe("closed", () => {
    it("says «Buscando certificados…» and does not open while the certificates are being listed", async () => {
      renderSelect({ certificates: [], searching: true });

      expect(box()).toHaveTextContent("Buscando certificados…");
      expect(box()).toBeDisabled();
      await userEvent.click(box());
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });

    it("does not open while disabled", async () => {
      renderSelect({ chosen: personal, disabled: true });

      expect(box()).toBeDisabled();
      await userEvent.click(box());
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });
  });

  describe("open", () => {
    it("turns the box into a focused search field and hangs the list below it", async () => {
      renderSelect();

      await userEvent.click(box());

      const search = screen.getByRole("combobox", { name: "Certificado" });
      expect(search).toHaveAttribute("placeholder", "Nombre, empresa, NIF o almacén");
      expect(search).toHaveFocus();
      expect(search).toHaveAttribute("aria-expanded", "true");
      expect(search).toHaveAttribute("aria-controls", screen.getByRole("listbox").id);
    });

    it("mounts the list in a portal outside its own container", async () => {
      const { container } = renderSelect();

      await userEvent.click(box());

      expect(container.querySelector('[role="listbox"]')).toBeNull();
      expect(document.body.querySelector('[role="listbox"]')).not.toBeNull();
    });

    it("always opens downwards, even with little room below the box", async () => {
      const { container } = renderSelect({ listMaxHeight: 300 });
      const frame = container.querySelector(".combobox__frame") as HTMLElement;
      vi.spyOn(frame, "getBoundingClientRect").mockReturnValue(
        DOMRect.fromRect({ x: 20, y: 300, width: 480, height: 52 }),
      );

      await userEvent.click(box());

      const layer = document.querySelector(".combobox__layer") as HTMLElement;
      expect(layer.style.top).toBe("356px");
      expect(layer.style.bottom).toBe("");
      expect(layer.style.width).toBe("480px");
      expect(layer.style.maxHeight).toBe("300px");
    });

    it("puts its footer under the open list", async () => {
      renderSelect({ footer: "sede.ejemplo.es solo admite algunos certificados" });
      await userEvent.click(box());

      expect(
        screen.getByText("sede.ejemplo.es solo admite algunos certificados"),
      ).toBeInTheDocument();
    });

    it("has no footer unless given one", async () => {
      renderSelect();
      await userEvent.click(box());

      expect(document.querySelector(".combobox__footer")).toBeNull();
    });

    it("opens upwards when asked to, with the room above the box as its ceiling", async () => {
      const { container } = renderSelect({ opens: "up" });
      const frame = container.querySelector(".combobox__frame") as HTMLElement;
      vi.spyOn(frame, "getBoundingClientRect").mockReturnValue(
        DOMRect.fromRect({ x: 20, y: 300, width: 480, height: 52 }),
      );

      await userEvent.click(box());

      const layer = document.querySelector(".combobox__layer") as HTMLElement;
      expect(layer.style.top).toBe("");
      expect(layer.style.bottom).toBe(`${window.innerHeight - 300 + 4}px`);
      expect(layer.style.maxHeight).toBe(`${300 - 4 - 8}px`);
    });

    it("keeps the list inside the window, which is its ceiling", async () => {
      const { container } = renderSelect();
      const frame = container.querySelector(".combobox__frame") as HTMLElement;
      vi.spyOn(frame, "getBoundingClientRect").mockReturnValue(
        DOMRect.fromRect({ x: 20, y: window.innerHeight - 252, width: 332, height: 52 }),
      );

      await userEvent.click(box());

      const layer = document.querySelector(".combobox__layer") as HTMLElement;
      expect(layer.style.maxHeight).toBe("188px");
    });

    it("groups «Disponibles» over «No se pueden usar», alphabetical by first line", async () => {
      renderSelect();

      await userEvent.click(box());

      const available = screen.getByRole("group", { name: "Disponibles" });
      const unusable = screen.getByRole("group", { name: "No se pueden usar" });
      expect(within(available).getAllByRole("option")).toHaveLength(2);
      expect(rows().map((option) => option.textContent)).toEqual([
        expect.stringMatching(/^Ada Lovelace Byron/),
        expect.stringMatching(/^Reformas Martín SL/),
        expect.stringMatching(/^Beatriz Núñez/),
        expect.stringMatching(/^Carlos Peña/),
      ]);
      expect(within(unusable).getAllByRole("option")).toHaveLength(2);
    });

    it("keeps the «Disponibles» header with several certificates that are all usable", async () => {
      renderSelect({ certificates: [personal, representative] });

      await userEvent.click(box());

      expect(screen.getByRole("group", { name: "Disponibles" })).toBeInTheDocument();
    });

    it("keeps the «No se pueden usar» header when no certificate is usable", async () => {
      renderSelect({ certificates: [expired, revoked] });

      await userEvent.click(box());

      expect(screen.getByRole("group", { name: "No se pueden usar" })).toBeInTheDocument();
    });

    it("shows no group header when there is a single certificate", async () => {
      renderSelect({ certificates: [personal] });

      await userEvent.click(box());

      expect(screen.queryByText("Disponibles")).not.toBeInTheDocument();
      expect(rows()).toHaveLength(1);
    });

    it("puts the company and its tax id first on a representative row, then the representative", async () => {
      renderSelect();

      await userEvent.click(box());

      expect(row(1)).toHaveTextContent("Reformas Martín SL · B12345678");
      expect(row(1)).toHaveTextContent("Representante · Ada Lovelace Byron · 99999999R");
      expect(row(0)).toHaveTextContent("A título personal · 99999999R");
    });

    it("tags every store the certificate is in, and says when it expires", async () => {
      renderSelect();

      await userEvent.click(box());

      expect(within(row(0)).getByText("Firefox · Snap")).toBeVisible();
      expect(within(row(0)).getByText("Brave · Flatpak")).toBeVisible();
      expect(row(0)).toHaveTextContent("Caduca en 03/2028");
      expect(within(row(1)).getByText("Instalado en rFirma")).toBeVisible();
    });

    it("names the Windows personal store as the Windows store and never as a card", async () => {
      renderSelect({
        certificates: [aCertificate({ id: "windows", stores: ["windows", "card"] })],
      });

      await userEvent.click(box());

      expect(within(row(0)).getByText("Almacén de Windows")).toBeVisible();
      expect(within(row(0)).getByText("Tarjeta")).toBeVisible();
    });

    it("names the macOS personal store as the macOS store", async () => {
      renderSelect({
        certificates: [aCertificate({ id: "macos", stores: ["macos"] })],
      });

      await userEvent.click(box());

      expect(within(row(0)).getByText("Almacén de macOS")).toBeVisible();
    });

    it("tags a DNIe certificate as «DNIe» and a certificate on any other card as «Tarjeta»", async () => {
      renderSelect({
        certificates: [
          aCertificate({ id: "dnie", holderName: "Ada", stores: ["dnie"] }),
          aCertificate({ id: "card", holderName: "Beatriz", stores: ["card"] }),
        ],
      });

      await userEvent.click(box());

      expect(within(row(0)).getByText("DNIe")).toBeVisible();
      expect(within(row(0)).queryByText("Tarjeta")).toBeNull();
      expect(within(row(1)).getByText("Tarjeta")).toBeVisible();
    });

    it("tags the same browser once per channel and the shared Chromium store as shared", async () => {
      renderSelect({
        certificates: [
          aCertificate({
            id: "channels",
            stores: [browserStore("Firefox"), browserStore("Firefox", "Flatpak"), "sharedChromium"],
          }),
        ],
      });

      await userEvent.click(box());

      expect(within(row(0)).getByText("Firefox")).toBeVisible();
      expect(within(row(0)).getByText("Firefox · Flatpak")).toBeVisible();
      expect(within(row(0)).getByText("Chrome y derivados")).toBeVisible();
    });

    it("keeps the issuer for the tooltip, naming the other stores of the same certificate", async () => {
      renderSelect();

      await userEvent.click(box());

      expect(row(0)).toHaveAttribute(
        "title",
        "Emitido por AC FNMT Usuarios · el mismo certificado en Firefox · Snap y Brave · Flatpak",
      );
      expect(row(1)).toHaveAttribute("title", "Emitido por AC Representación");
      expect(row(0)).not.toHaveTextContent("AC FNMT Usuarios");
    });

    it("lists an unusable certificate with its reason, in bold with its icon, and refuses it", async () => {
      const { onChoose } = renderSelect();
      await userEvent.click(box());

      const expiredRow = row(2);
      expect(expiredRow).toHaveAttribute("aria-disabled", "true");
      expect(expiredRow).toHaveTextContent("Caducó el 3 de marzo de 2025");
      expect(expiredRow).toHaveAttribute("title", "Caducó el 3 de marzo de 2025");
      expect(expiredRow.querySelector(".certificate-card__reason svg")).not.toBeNull();
      expect(row(3)).toHaveTextContent("Revocado (keyCompromise)");

      fireEvent.pointerDown(expiredRow);

      expect(onChoose).not.toHaveBeenCalled();
      expect(screen.getByRole("listbox")).toBeInTheDocument();
    });

    it("marks the chosen row", async () => {
      renderSelect({ chosen: representative });

      await userEvent.click(box());

      expect(row(1)).toHaveAttribute("aria-selected", "true");
      expect(row(0)).toHaveAttribute("aria-selected", "false");
    });
  });

  describe("choosing", () => {
    it("chooses the row that is pressed and closes", async () => {
      const { onChoose } = renderSelect();
      await userEvent.click(box());

      fireEvent.pointerDown(row(1));

      expect(onChoose).toHaveBeenCalledWith(representative);
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
      expect(box()).toHaveFocus();
    });

    it("tells two certificates with the same label apart by their handle", async () => {
      const twins = [
        aCertificate({ id: "aaaa", stores: [browserStore("Chrome")] }),
        aCertificate({ id: "bbbb", stores: [browserStore("Firefox")] }),
      ];
      const { onChoose } = renderSelect({ certificates: twins });
      await userEvent.click(box());

      fireEvent.pointerDown(row(1));

      expect(onChoose).toHaveBeenCalledWith(twins[1]);
    });

    it("closes when something outside is pressed", async () => {
      const { onChoose } = renderSelect();
      await userEvent.click(box());

      fireEvent.pointerDown(document.body);

      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
      expect(onChoose).not.toHaveBeenCalled();
    });
  });

  describe("search", () => {
    it("filters by company and heads the list with «N de M»", async () => {
      renderSelect();
      await userEvent.click(box());

      await userEvent.keyboard("reformas");

      expect(rows()).toHaveLength(1);
      expect(row(0)).toHaveTextContent("Reformas Martín SL");
      expect(screen.getByText("1 de 4")).toBeVisible();
    });

    it.each([
      ["the entity's tax id", "b1234"],
      ["the store", "instalado"],
      ["the issuer", "representación"],
      ["the holder, without accents", "nunez"],
    ])("filters by %s", async (_what, query) => {
      renderSelect();
      await userEvent.click(box());

      await userEvent.keyboard(query);

      expect(rows()).toHaveLength(1);
    });

    it("filters personal certificates by the word «personal», leaving out the representative one", async () => {
      renderSelect();
      await userEvent.click(box());

      await userEvent.keyboard("personal");

      expect(rows()).toHaveLength(3);
      expect(screen.queryByText("Reformas Martín SL")).not.toBeInTheDocument();
    });

    it("offers neither entity seals nor representative certificates for the word «personal»", async () => {
      renderSelect({ certificates: [seal, representative, personal] });
      await userEvent.click(box());

      await userEvent.keyboard("personal");

      expect(rows()).toHaveLength(1);
      expect(row(0)).toHaveTextContent("A título personal · 99999999R");
    });

    it("says «Ningún certificado coincide» when nothing matches", async () => {
      renderSelect();
      await userEvent.click(box());

      await userEvent.keyboard("zzz");

      expect(screen.queryAllByRole("option")).toHaveLength(0);
      expect(screen.getByText("Ningún certificado coincide")).toBeVisible();
    });

    it("empties the search after choosing", async () => {
      renderSelect();
      await userEvent.click(box());
      await userEvent.keyboard("reformas{Enter}");

      await userEvent.click(box());

      expect(rows()).toHaveLength(4);
    });
  });

  describe("keyboard", () => {
    it("opens with the arrow from the box and walks the list without choosing", async () => {
      const { onChoose } = renderSelect();
      box().focus();

      await userEvent.keyboard("{ArrowDown}");
      await userEvent.keyboard("{ArrowDown}");

      expect(box()).toHaveAttribute("aria-activedescendant", row(1).id);
      expect(onChoose).not.toHaveBeenCalled();
    });

    it("chooses the row under the cursor with Enter", async () => {
      const { onChoose } = renderSelect();
      box().focus();

      await userEvent.keyboard("{ArrowDown}{ArrowDown}{Enter}");

      expect(onChoose).toHaveBeenCalledWith(representative);
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });

    it("stops on an unusable row so its reason is read, but Enter does not choose it", async () => {
      const { onChoose } = renderSelect();
      box().focus();

      await userEvent.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}{Enter}");

      expect(box()).toHaveAttribute("aria-activedescendant", row(2).id);
      expect(onChoose).not.toHaveBeenCalled();
    });

    it("puts the cursor on what is already chosen when it opens", async () => {
      renderSelect({ chosen: representative });

      await userEvent.click(box());

      expect(box()).toHaveAttribute("aria-activedescendant", row(1).id);
    });

    it("closes on Escape without choosing, empties the search and gives the focus back", async () => {
      const { onChoose } = renderSelect();
      await userEvent.click(box());
      await userEvent.keyboard("reformas");

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
      expect(onChoose).not.toHaveBeenCalled();
      expect(box()).toHaveFocus();
      await userEvent.click(box());
      expect(rows()).toHaveLength(4);
    });
  });
});
