import { describe, expect, it } from "vitest";
import { createI18n } from "../i18n/i18n";
import type { Certificate } from "./certificate";
import {
  certificateCompactSubtitle,
  certificateHeadline,
  certificateSubtitle,
  groupCertificates,
  installedCertificates,
  sitePreselection,
} from "./certificate";
import { browserStore } from "./testing/storeMarks";

const { t } = createI18n("es");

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
    status: { kind: "valid", notAfter: 1_894_752_000 },
    remembered: false,
    siteDefault: false,
    stuck: false,
    installed: false,
    ...overrides,
  };
}

describe("certificateHeadline", () => {
  it("puts the entity and its tax id first for a representative certificate", () => {
    const certificate = aCertificate({
      entityName: "Acme S.L.",
      capacity: "representative",
      organizationIdentifier: "VATES-A12345674",
    });

    expect(certificateHeadline(certificate)).toBe("Acme S.L. · A12345674");
  });

  it("puts the holder first for a personal certificate", () => {
    const certificate = aCertificate({ entityName: null, holderName: "Ada Lovelace Byron" });

    expect(certificateHeadline(certificate)).toBe("Ada Lovelace Byron");
  });
});

describe("certificateSubtitle", () => {
  it("names the representative by given name, surnames and id number, for a representative certificate", () => {
    const certificate = aCertificate({
      entityName: "Acme S.L.",
      capacity: "representative",
      holderName: "IDCES-99999999R ADA LOVELACE (R: A12345674)",
      givenName: "Ada",
      surname: "Lovelace Byron",
      idNumber: "IDCES-99999999R",
      organizationIdentifier: "VATES-A12345674",
    });

    expect(certificateSubtitle(certificate, t)).toBe(
      "Representante · Ada Lovelace Byron · 99999999R",
    );
  });

  it("falls back to the common name when a representative certificate carries no given name or surname", () => {
    const certificate = aCertificate({
      entityName: "Acme S.L.",
      capacity: "representative",
      holderName: "Ada Lovelace Byron",
      givenName: "",
      surname: "",
      organizationIdentifier: "A12345674",
    });

    expect(certificateSubtitle(certificate, t)).toBe(
      "Representante · Ada Lovelace Byron · 99999999R",
    );
  });

  it("says «a título personal» with the id number, for a personal certificate", () => {
    const certificate = aCertificate({ entityName: null, idNumber: "99999999R" });

    expect(certificateSubtitle(certificate, t)).toBe("A título personal · 99999999R");
  });

  it("drops the ETSI semantics prefix from the id number", () => {
    const certificate = aCertificate({ entityName: null, idNumber: "IDCES-99999999R" });

    expect(certificateSubtitle(certificate, t)).toBe("A título personal · 99999999R");
  });
});

describe("an entity seal", () => {
  const seal = aCertificate({
    holderName: "SERVICIO DE PRUEBAS",
    givenName: "",
    surname: "",
    idNumber: "Q0000000J",
    organizationIdentifier: "VATES-Q0000000J",
    entityName: null,
    capacity: "entitySeal",
  });

  it("is named by its common name and its tax id, never as a personal certificate", () => {
    expect(certificateHeadline(seal)).toBe("SERVICIO DE PRUEBAS");
    expect(certificateSubtitle(seal, t)).toBe("Sello de entidad · Q0000000J");
    expect(certificateCompactSubtitle(seal, t)).toBe("Sello de entidad · Q0000000J");
  });
});

describe("a pseudonym certificate", () => {
  it("is named by its pseudonym and signs in a personal capacity", () => {
    const pseudonym = aCertificate({
      holderName: "PUESTO TEST - TEST-0000 - FNMT-RCM PRUEBAS",
      givenName: "",
      surname: "",
      idNumber: "",
      organizationIdentifier: null,
      capacity: "personal",
    });

    expect(certificateHeadline(pseudonym)).toBe("PUESTO TEST - TEST-0000 - FNMT-RCM PRUEBAS");
    expect(certificateSubtitle(pseudonym, t)).toBe("A título personal · ");
  });
});

describe("certificateCompactSubtitle", () => {
  it("drops the representative's id number for a representative certificate", () => {
    const certificate = aCertificate({
      entityName: "Acme S.L.",
      capacity: "representative",
      organizationIdentifier: "A12345674",
    });

    expect(certificateCompactSubtitle(certificate, t)).toBe("Representante · Ada Lovelace Byron");
  });

  it("is the same as the full subtitle for a personal certificate", () => {
    const certificate = aCertificate({ entityName: null, idNumber: "99999999R" });

    expect(certificateCompactSubtitle(certificate, t)).toBe(certificateSubtitle(certificate, t));
  });
});

describe("groupCertificates", () => {
  it("puts the usable ones in the available group and the rest in the unusable one", () => {
    const valid = aCertificate({ id: "valid" });
    const expired = aCertificate({ id: "expired", status: { kind: "expired", notAfter: 0 } });

    const groups = groupCertificates([expired, valid]);

    expect(groups.available).toEqual([valid]);
    expect(groups.unusable).toEqual([expired]);
  });

  /** Caducado, aún no válido y no leído son motivos distintos, pero caen en el
   * mismo grupo: la agrupación es «se puede firmar o no», no el motivo. */
  it("groups every unusable reason together, whatever it is", () => {
    const expired = aCertificate({ id: "expired", status: { kind: "expired", notAfter: 0 } });
    const notYetValid = aCertificate({
      id: "notYetValid",
      status: { kind: "notYetValid", notBefore: 0 },
    });
    const unreadable = aCertificate({
      id: "unreadable",
      status: { kind: "unreadable", detail: "DER roto" },
    });

    const groups = groupCertificates([expired, notYetValid, unreadable]);

    expect(groups.available).toEqual([]);
    expect(groups.unusable).toHaveLength(3);
  });

  /** Un estado que hoy no emite nadie (#194): la agrupación no cambia el día
   * que empiece a emitirse. */
  it("files a revoked certificate under unusable too", () => {
    const revoked = aCertificate({ id: "revoked", status: { kind: "revoked", reason: "" } });

    const groups = groupCertificates([revoked]);

    expect(groups.unusable).toEqual([revoked]);
  });

  it("sorts each group alphabetically by holder, in Spanish, accents and «ñ» included", () => {
    const alvaro = aCertificate({ id: "a", holderName: "Álvaro Núñez" });
    const zutano = aCertificate({ id: "b", holderName: "Zutano García" });
    const alfonso = aCertificate({ id: "c", holderName: "Alfonso Ruiz" });

    const groups = groupCertificates([zutano, alvaro, alfonso]);

    // «Álvaro» y «Alfonso» solo se separan al comparar con `sensitivity:
    // "base"`, que iguala la tilde con la letra sin tilde y deja decidir a la
    // «l»/«v» siguiente: sin el `"es"` del `Intl.Collator` (o con `en`, `de`,
    // sin locale) esta terna ya da otro orden.
    expect(groups.available.map((c) => c.holderName)).toEqual([
      "Alfonso Ruiz",
      "Álvaro Núñez",
      "Zutano García",
    ]);
  });

  /** En la colación de `es`, la «ñ» es letra propia y ordena **después de
   * toda la n**: en `en` es una n con tilde y el orden se invierte. Este par
   * falla el día que alguien quite el `"es"` del `Intl.Collator`, que es
   * justo lo que este criterio protege (#197, TD del #194). */
  it("orders «ñ» after every plain «n», the Spanish way", () => {
    const penz = aCertificate({ id: "a", holderName: "Penz Ruiz" });
    const pena = aCertificate({ id: "b", holderName: "Peña Ruiz" });

    const groups = groupCertificates([pena, penz]);

    expect(groups.available.map((c) => c.holderName)).toEqual(["Penz Ruiz", "Peña Ruiz"]);
  });

  /** `sensitivity: "base"` iguala dos titulares que solo se distinguen por la
   * tilde: decide entonces el desempate por almacén, no el nombre. Con el
   * `sensitivity` por defecto ("variant") el resultado sería otro. */
  it("treats holders that differ only by an accent as equal, deciding by store", () => {
    const angel = aCertificate({
      id: "chrome",
      holderName: "Ángel Ruiz",
      stores: [browserStore("Chrome")],
    });
    const angelPlain = aCertificate({ id: "card", holderName: "Angel Ruiz", stores: ["card"] });

    const groups = groupCertificates([angel, angelPlain]);

    expect(groups.available.map((c) => c.stores[0])).toEqual(["card", browserStore("Chrome")]);
  });

  it("breaks a tie between same-holder certificates by store", () => {
    const chrome = aCertificate({ id: "chrome", stores: [browserStore("Chrome")] });
    const card = aCertificate({ id: "card", stores: ["card"] });
    const firefox = aCertificate({ id: "firefox", stores: [browserStore("Firefox")] });

    const groups = groupCertificates([chrome, firefox, card]);

    expect(groups.available.map((c) => c.stores[0])).toEqual([
      "card",
      browserStore("Chrome"),
      browserStore("Firefox"),
    ]);
  });

  it("returns two empty groups for an empty list", () => {
    expect(groupCertificates([])).toEqual({ available: [], unusable: [] });
  });

  it("sorts a representative certificate by its entity name, not its holder", () => {
    const zutanoRepresentsAcme = aCertificate({
      id: "a",
      holderName: "Zutano García",
      entityName: "Acme S.L.",
      capacity: "representative",
    });
    const bautistaPersonal = aCertificate({ id: "b", holderName: "Bautista Ruiz" });

    const groups = groupCertificates([bautistaPersonal, zutanoRepresentsAcme]);

    expect(groups.available.map((c) => c.id)).toEqual(["a", "b"]);
  });
});

describe("installedCertificates", () => {
  /**
   * Preferencias enseña **sólo** los `.p12` que se metieron en rFirma: son los
   * únicos que puede quitar, y quitar el certificado del perfil de Firefox de
   * nadie no es un gesto de esta aplicación (ID-198).
   */
  it("keeps only the ones installed in rFirma", () => {
    const installed = aCertificate({ id: "installed", stores: ["installed"], installed: true });
    const profile = aCertificate({ id: "firefox", stores: [browserStore("Firefox")] });
    const shared = aCertificate({ id: "nssdb", stores: ["nssdb"] });

    expect(installedCertificates([profile, installed, shared])).toEqual([installed]);
  });

  /** En macOS el `.p12` instalado vive en el llavero, junto a los que no puso rFirma. */
  it("keeps only the macOS store ones that rFirma installed", () => {
    const fromRfirma = aCertificate({ id: "rfirma", stores: ["macos"], installed: true });
    const fromSafari = aCertificate({ id: "safari", stores: ["macos"] });

    expect(installedCertificates([fromSafari, fromRfirma])).toEqual([fromRfirma]);
  });

  /** Un caducado se queda: que desaparezca no le explica nada a quien lo instaló. */
  it("keeps an expired one, unlike the dropdown's available group", () => {
    const expired = aCertificate({
      id: "expired",
      stores: ["installed"],
      installed: true,
      status: { kind: "expired", notAfter: 0 },
    });

    expect(installedCertificates([expired])).toEqual([expired]);
  });

  it("orders them by holder, like the dropdown does", () => {
    const ada = aCertificate({
      id: "ada",
      stores: ["installed"],
      installed: true,
      holderName: "Ada Lovelace Byron",
    });
    const grace = aCertificate({
      id: "grace",
      stores: ["installed"],
      installed: true,
      holderName: "Grace Hopper Murray",
    });

    expect(installedCertificates([grace, ada]).map((one) => one.id)).toEqual(["ada", "grace"]);
  });
});

describe("sitePreselection", () => {
  const expired = { kind: "expired", notAfter: 1_600_000_000 } as const;

  it("takes the site default when it can be used", () => {
    const byDefault = aCertificate({ id: "d", holderName: "Zoe", siteDefault: true });
    expect(sitePreselection([aCertificate({ id: "a", holderName: "Ana" }), byDefault])).toBe(
      byDefault,
    );
  });

  it("takes the certificate stuck to the session over the site default", () => {
    const stuck = aCertificate({ id: "s", holderName: "Zoe", stuck: true });
    const byDefault = aCertificate({ id: "d", holderName: "Ana", siteDefault: true });
    expect(sitePreselection([byDefault, stuck])).toBe(stuck);
  });

  it("chooses none of several without a site default, not even the remembered one", () => {
    const certificates = [
      aCertificate({ id: "a", holderName: "Ana", remembered: true }),
      aCertificate({ id: "z", holderName: "Zoe" }),
    ];
    expect(sitePreselection(certificates)).toBeNull();
  });

  it("takes the only usable certificate, whatever else has expired", () => {
    const certificates = [
      aCertificate({ id: "a", holderName: "Ana", status: expired }),
      aCertificate({ id: "z", holderName: "Zoe" }),
    ];
    expect(sitePreselection(certificates)?.id).toBe("z");
  });

  it("ignores an expired site default", () => {
    const byDefault = aCertificate({ id: "d", siteDefault: true, status: expired });
    const one = aCertificate({ id: "b", holderName: "Bea" });
    const other = aCertificate({ id: "z", holderName: "Zoe" });

    expect(sitePreselection([byDefault, one])).toBe(one);
    expect(sitePreselection([byDefault, one, other])).toBeNull();
  });

  it("never preselects a certificate that cannot be used", () => {
    expect(sitePreselection([aCertificate({ status: expired })])).toBeNull();
  });
});
