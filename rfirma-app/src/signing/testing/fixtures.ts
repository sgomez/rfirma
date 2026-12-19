//! Las secciones de certificado, rúbrica, firma visible, destino y firmar con espías que comparten las historias y las pruebas del panel de firma.

import { fn } from "storybook/test";
import { type CertificateSection, UNAVAILABLE_READER } from "../certificate";
import type { Destination, DestinationSection } from "../destination";
import type { SigningSection } from "../flow";
import type { MassSigningList, MassSigningRow } from "../massSigning";
import type { RubricSection } from "../rubric";
import type { VisibleSignature, VisibleSignatureSection } from "../visibleSignature";

/** La sección del certificado con espías en sus dos acciones, salvo las que se pasen. */
export function aCertificateSection(
  state: CertificateSection["state"],
  actions: Partial<Omit<CertificateSection, "state">> = {},
): CertificateSection {
  return {
    state,
    reader: UNAVAILABLE_READER,
    installFailure: null,
    install: fn(),
    choose: fn(),
    lookAgain: fn(),
    ...actions,
  };
}

/** La sección de la rúbrica con espía al elegirla, salvo lo que se pase. */
export function aRubricSection(overrides: Partial<RubricSection> = {}): RubricSection {
  return { value: null, failure: null, choose: fn(), ...overrides };
}

/** La sección de la firma visible con espía al cambiarla. */
export function aVisibleSignatureSection(
  value: VisibleSignature,
  overrides: Partial<Omit<VisibleSignatureSection, "value">> = {},
): VisibleSignatureSection {
  return { value, change: fn(), ...overrides };
}

/** La sección del destino con espía al elegir otro. */
export function aDestinationSection(
  value: Destination,
  overrides: Partial<Omit<DestinationSection, "value">> = {},
): DestinationSection {
  return { value, chooseSingle: fn(), ...overrides };
}

/** La sección de firmar, parada y con espías, salvo lo que se pase. */
export function aSigningSection(overrides: Partial<SigningSection> = {}): SigningSection {
  return { running: false, sign: fn(), back: fn(), ...overrides };
}

/** Un documento de la lista de la Firma masiva, listo para firmar salvo lo que se pase. */
export function aMassSigningRow(
  name: string,
  overrides: Partial<MassSigningRow> = {},
): MassSigningRow {
  return {
    id: `mass-${name}`,
    name,
    folder: null,
    pages: 4,
    refusal: null,
    previousSignatures: false,
    pagesUnresolved: false,
    ...overrides,
  };
}

const STORY_BATCH = [
  ["Contrato-001.pdf", "enero", 4],
  ["Contrato-002.pdf", "enero", 4],
  ["Anexo-002.pdf", "enero", 1],
  ["Contrato-003.pdf", "enero", 5],
  ["Contrato-004.pdf", "febrero", 4],
  ["Contrato-005.pdf", "febrero", 6],
  ["Anexo-005.pdf", "febrero", 1],
  ["Contrato-006.pdf", "febrero", 4],
  ["Contrato-007.pdf", "marzo", 4],
  ["Contrato-008.pdf", "marzo", 3],
] as const;

/** La lista de una carpeta de contratos con sus anexos, revisada contra la página 2 o contra `-1`. */
export function aStoryMassSigningList(againstTheLast = false): MassSigningList {
  const documents = [
    ...STORY_BATCH.map(([name, month, pages], index) =>
      aMassSigningRow(name, {
        folder: `Contratos 2026/${month}`,
        pages,
        previousSignatures: index === 4 || index === 9,
        pagesUnresolved: !againstTheLast && pages < 2,
      }),
    ),
    aMassSigningRow("Presupuesto-cifrado.pdf", {
      folder: "Contratos 2026/abril",
      pages: null,
      refusal: { situation: "documentEncrypted", detail: "cifrado", attemptsLeft: null },
    }),
  ];
  return {
    phase: "reviewing",
    documents,
    skipped: 2,
    withPreviousSignatures: 2,
    destination: { folder: "Documentos", refusal: null, besideTheOriginals: STORY_BATCH.length },
  };
}
