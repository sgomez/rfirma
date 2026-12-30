//! PROTOTIPO desechable de la ronda de firmas: las personas, el estado de la ronda, el enlace, el mensaje único y las esperas simuladas; no es el modelo del backend.

import { useEffect, useRef, useState } from "react";
import type { Certificate } from "../../../signing/certificate";
import { PERSONAL_CERTIFICATE } from "../../../signing/testing/storyReports";

export interface Person {
  id: string;
  name: string;
  /** El titular de su certificado, si no sale del nombre escrito. */
  holder?: string;
}

export type SignerState =
  | { kind: "missing" }
  | { kind: "signing" }
  | { kind: "signed"; at: string };

export interface Signer extends Person {
  organizer: boolean;
  state: SignerState;
}

type RoundLife = "open" | "expired" | "cancelled";

export interface Round {
  id: string;
  document: string;
  signers: readonly Signer[];
  expires: string;
  life: RoundLife;
}

export const DOCUMENT = "Contrato de arrendamiento.pdf";

export const MARTA: Person = { id: "marta", name: "Marta Soler" };
export const ANA_RUIZ: Person = { id: "ana-r", name: "Ana Ruiz" };
const ANA_FERRER: Person = { id: "ana-f", name: "Ana Ferrer" };
const LUIS: Person = { id: "luis", name: "Luis Peña" };
const GUESTS: readonly Person[] = [ANA_RUIZ, ANA_FERRER, LUIS];
/** La escribieron por el apodo, y su certificado no lo lleva. */
export const CONCHI: Person = {
  id: "conchi",
  name: "Conchi Vidal",
  holder: "VIDAL GIL MARIA CONCEPCION",
};

export function roundOf(
  people: readonly Person[],
  states: Record<string, SignerState> = {},
  rest: Partial<Omit<Round, "signers">> = {},
): Round {
  return {
    id: "contrato",
    document: DOCUMENT,
    expires: "5 de enero",
    life: "open",
    ...rest,
    signers: people.map((person) => ({
      ...person,
      organizer: person.id === MARTA.id,
      state: states[person.id] ?? { kind: "missing" },
    })),
  };
}

export const signedAt = (at: string): SignerState => ({ kind: "signed", at });

const EVERYONE = [MARTA, ...GUESTS];
const TWO_SIGNED = { marta: signedAt("10:32"), luis: signedAt("10:58") };
/** Quien lo comparte ha firmado antes de crear el enlace. */
export const NEW_ROUND = roundOf(EVERYONE, { marta: signedAt("10:32") });
export const HALF_ROUND = roundOf(EVERYONE, TWO_SIGNED);
export const BUSY_ROUND = roundOf(EVERYONE, {
  marta: signedAt("10:32"),
  luis: { kind: "signing" },
});
export const FULL_ROUND = roundOf(EVERYONE, {
  ...TWO_SIGNED,
  "ana-r": signedAt("11:20"),
  "ana-f": signedAt("12:03"),
});
export const NICKNAME_ROUND = roundOf([MARTA, CONCHI, ANA_FERRER, LUIS], TWO_SIGNED);
export const CROWDED_ROUND = roundOf(
  [
    ...EVERYONE,
    ...["Carmen Vidal", "Iker Otxoa", "Nuria Castro", "Pau Ribas", "Sara Lema", "Hugo Marín"].map(
      (name, index) => ({ id: `extra-${index}`, name }),
    ),
  ],
  TWO_SIGNED,
);

/** Una ronda de las que recuerda el equipo, y quién es ahí la persona; sin ello, la organiza y no firma. */
export interface KnownRound {
  round: Round;
  me: string | null;
  organizes: boolean;
}

const other = (
  id: string,
  document: string,
  expires: string,
  states: Record<string, SignerState>,
  life: RoundLife = "open",
): KnownRound => ({
  round: roundOf([LUIS, ANA_RUIZ, MARTA], states, { id, document, expires, life }),
  me: MARTA.id,
  organizes: false,
});

/** Las rondas del equipo de Marta. */
export const KNOWN: readonly KnownRound[] = [
  other("acta", "Acta de la junta.pdf", "3 de enero", { luis: signedAt("9:12") }),
  { round: HALF_ROUND, me: MARTA.id, organizes: true },
  other("presupuesto", "Presupuesto 2027.pdf", "2 de enero", {
    luis: signedAt("9:12"),
    "ana-r": signedAt("9:40"),
    marta: signedAt("9:55"),
  }),
  other("convenio", "Convenio.pdf", "22 de diciembre", { luis: signedAt("9:12") }, "expired"),
  other("anexo", "Anexo de obra.pdf", "4 de enero", {}, "cancelled"),
];

export function withState(round: Round, id: string, state: SignerState): Round {
  return {
    ...round,
    signers: round.signers.map((each) => (each.id === id ? { ...each, state } : each)),
  };
}

export const signedCount = (round: Round) =>
  round.signers.filter((each) => each.state.kind === "signed").length;

export const isComplete = (round: Round) => signedCount(round) === round.signers.length;

/** Lo que le pasa a un documento, dicho para quien lo mira en su lista. */
export function statusOf({ round, me }: KnownRound): { text: string; yours: boolean } {
  const mine = round.signers.find((each) => each.id === me);
  const left = round.signers.length - signedCount(round);
  if (round.life === "cancelled") return { text: "Ya no se comparte", yours: false };
  if (left === 0) return { text: "Firmado por todos", yours: false };
  if (round.life === "expired") return { text: "Caducado", yours: false };
  if (mine?.state.kind === "missing") return { text: "Falta tu firma", yours: true };
  return { text: left === 1 ? "Falta una firma" : `Faltan ${left} firmas`, yours: false };
}

export const LINK = "rfirma://ronda/1rFk3Zq8LmN0pQ2sT4uV6wX8yZ0aB2cD4#k7Qm2xV9pL4tR8wZ1nB6cA";

export const messageOf = (round: Round) =>
  `Hay que firmar «${round.document}» antes del ${round.expires}.

En el ordenador, abre rFirma, elige «Enlace…» en el menú «Abrir» y pega este mensaje:

${LINK}

Si no tienes rFirma: https://rfirma.com

No lo reenvíes: con el enlace, cualquiera puede leer el documento y firmarlo.`;

export type Read = "ok" | "incomplete" | "none";

/** Busca el enlace en lo pegado, también citado con «>» o partido en líneas. */
export function readLink(text: string): Read {
  const paragraphs = text
    .split("\n")
    .map((line) => line.replace(/^[>\s]+/, "").trimEnd())
    .join("\n")
    .split(/\n{2,}/);
  const holder = paragraphs.find((each) => each.includes("rfirma://"));
  if (holder === undefined) return "none";
  const joined = holder.replaceAll("\n", "");
  return /rfirma:\/\/ronda\/[\w-]{25,44}#[\w-]{22}(?![\w-])/.test(joined) ? "ok" : "incomplete";
}

const words = (text: string) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().split(/\s+/).filter(Boolean);

/** Quienes faltan por firmar y cuyo nombre escrito está entero en el del titular. */
export function matchesOf(round: Round, holderName: string): Signer[] {
  const holder = new Set(words(holderName));
  return round.signers.filter(
    (each) => each.state.kind === "missing" && words(each.name).every((word) => holder.has(word)),
  );
}

export function certificateOf(person: Person): Certificate {
  const [given = "", ...rest] = person.name.split(" ");
  const surname = `${rest.join(" ")} Gil`.trim();
  const holderName = person.holder ?? `${surname} ${given}`.toLocaleUpperCase("es");
  return {
    ...PERSONAL_CERTIFICATE,
    id: `certificate-${person.id}`,
    holderName,
    stampedSigner: `${holderName} - NIF 0000****T`,
    givenName: given,
    surname,
  };
}

export const now = () =>
  new Intl.DateTimeFormat("es", { hour: "2-digit", minute: "2-digit" }).format(new Date());

/** Entre 12 y 20 s hasta tener el turno, y entre 7 y 15 s para subir y comprobar: lo medido en Drive. */
export const turnSeconds = () => 12 + Math.random() * 8;
export const publishSeconds = () => 7 + Math.random() * 8;

const SKIP = "ronda:skip";
export const skipWait = () => window.dispatchEvent(new Event(SKIP));

const SHORT_WAIT = 1.5;
let shortWaits = false;
/** Para enseñar el recorrido sin las esperas de verdad. */
export const setShortWaits = (short: boolean) => {
  shortWaits = short;
};

/** Los segundos que lleva una espera a tiempo real; `null` es no esperar nada. */
export function useWait(seconds: number | null, onDone: () => void): number {
  const [elapsed, setElapsed] = useState(0);
  const done = useRef(onDone);
  done.current = onDone;
  useEffect(() => {
    setElapsed(0);
    if (seconds === null) return;
    const start = Date.now();
    const pace = shortWaits ? Math.max(1, seconds / SHORT_WAIT) : 1;
    const finish = () => {
      stop();
      done.current();
    };
    const timer = setInterval(() => {
      const so = ((Date.now() - start) / 1000) * pace;
      if (so >= seconds) finish();
      else setElapsed(so);
    }, 100);
    const stop = () => {
      clearInterval(timer);
      window.removeEventListener(SKIP, finish);
    };
    window.addEventListener(SKIP, finish);
    return stop;
  }, [seconds]);
  return elapsed;
}
