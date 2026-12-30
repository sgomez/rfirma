//! PROTOTIPO desechable: la ventana de una persona con sus documentos compartidos, uno por pestaña, abrir un enlace, la lista de firmas conjuntas y una barra de control que no es parte del diseño.

import { useState } from "react";
import { fn } from "storybook/test";
import { storyRecents } from "../../../documents/testing/fixtures";
import { Welcome } from "../../../documents/Welcome";
import { JointRows, JointSection } from "../places/list";
import { type LinkProps, OpenLinkDialog, pasteText } from "./link";
import {
  HALF_ROUND,
  type KnownRound,
  messageOf,
  now,
  type Person,
  type Round,
  signedAt,
  skipWait,
  withState,
} from "./model";
import { type Own, OwnDocument, type OwnProps } from "./own";
import { RoundWindow } from "./pieces";
import { type Phase, type Scenario, SharedDocument } from "./shared";

const SCENARIOS: Record<Scenario, string> = {
  ok: "todo va bien",
  busy: "otra persona está firmando",
  notCounted: "tardas demasiado y otra persona se adelanta",
  offlineTurn: "se corta mientras esperas turno",
  offlinePublishing: "se corta al enviar la firma",
};

const OWN = "own";
const NOTHING_NEW: ReadonlySet<string> = new Set();

export interface DeskProps {
  owner: Person;
  /** Los documentos compartidos que ya conoce este equipo. */
  docs?: readonly KnownRound[];
  /** Cuáles están abiertos en una pestaña; el primero, delante. */
  open?: readonly string[];
  /** Lo que se abre al pegar el enlace. */
  arriving?: KnownRound;
  /** El diálogo «Abrir enlace», ya abierto. */
  link?: LinkProps | null;
  /** Un PDF suyo que aún no ha compartido, abierto delante. */
  own?: Own | null;
  ownProps?: Pick<OwnProps, "draft" | "justSigned" | "closed">;
  phase?: Phase;
  scenario?: Scenario;
  saved?: boolean;
  stopping?: boolean;
  created?: boolean;
  /** Cada vez que cambian las firmas de un documento compartido. */
  onRound?: (round: Round) => void;
}

export function Desk({
  owner,
  docs: initialDocs = [],
  open: initialOpen = initialDocs.slice(0, 1).map(({ round }) => round.id),
  arriving = { round: HALF_ROUND, me: null, organizes: false },
  link: initialLink = null,
  own: initialOwn = null,
  ownProps,
  phase,
  scenario: initialScenario = "ok",
  saved,
  stopping,
  created: initiallyCreated = false,
  onRound,
}: DeskProps) {
  const [docs, setDocs] = useState(initialDocs);
  const [open, setOpen] = useState(initialOwn ? [OWN, ...initialOpen] : initialOpen);
  const [own, setOwn] = useState(initialOwn);
  const [active, setActive] = useState<string | null>(initialOwn ? OWN : (initialOpen[0] ?? null));
  const [created, setCreated] = useState(initiallyCreated);
  const [link, setLink] = useState(initialLink);
  const [scenario, setScenario] = useState(initialScenario);
  const doc = docs.find(({ round }) => round.id === active) ?? null;

  const show = (id: string) => {
    setOpen((was) => (was.includes(id) ? was : [...was, id]));
    setActive(id);
  };
  const close = (id: string) => {
    const left = open.filter((each) => each !== id);
    setOpen(left);
    if (active === id) setActive(left[0] ?? null);
  };
  const remove = (id: string) => {
    close(id);
    setDocs((was) => was.filter(({ round }) => round.id !== id));
  };
  const change = (next: KnownRound) => {
    onRound?.(next.round);
    setDocs((was) => was.map((each) => (each.round.id === next.round.id ? next : each)));
  };
  const next =
    doc?.organizes && doc.round.life === "open"
      ? doc.round.signers.find((each) => each.state.kind === "missing")
      : undefined;

  const recents = [
    ...(own
      ? [
          {
            ...(storyRecents[0] as (typeof storyRecents)[number]),
            id: OWN,
            name: own.name,
            badge: own.signed ? ("Signed" as const) : ("Unsigned" as const),
          },
        ]
      : []),
    ...storyRecents.slice(1),
  ];
  const selectRecent = ({ id }: { id: string }) => id === OWN && show(id);
  const joint = { docs, news: NOTHING_NEW, onSelect: show, onRemove: remove };
  const shell = {
    tabs: open.flatMap((id) => {
      if (id === OWN) return own ? [{ id, name: own.name }] : [];
      const each = docs.find(({ round }) => round.id === id);
      return each ? [{ id, name: each.round.document }] : [];
    }),
    activeTab: active,
    onActivateTab: setActive,
    onCloseTab: close,
    onOpenLink: () => setLink({}),
    recents,
    onSelectRecent: selectRecent,
    jointRows: docs.length > 0 && <JointRows {...joint} inMenu />,
  };
  const dialog = link && (
    <OpenLinkDialog
      {...link}
      onClose={() => setLink(null)}
      onOpened={() => {
        setLink(null);
        setDocs((was) =>
          was.some(({ round }) => round.id === arriving.round.id) ? was : [arriving, ...was],
        );
        show(arriving.round.id);
      }}
    />
  );

  return (
    <div>
      <div className="ronda-bar" role="toolbar" aria-label="Control del prototipo">
        <strong>PROTOTIPO</strong>
        <span>Equipo de {owner.name}</span>
        {link && (
          <button type="button" onClick={() => pasteText(messageOf(arriving.round))}>
            Pegar un mensaje de ejemplo
          </button>
        )}
        {active === OWN && (
          <button type="button" onClick={skipWait}>
            Saltar la espera
          </button>
        )}
        {doc && !doc.organizes && (
          <>
            <button type="button" onClick={skipWait}>
              Saltar la espera
            </button>
            <label>
              Al firmar,
              <select
                value={scenario}
                onChange={(event) => setScenario(event.target.value as Scenario)}
              >
                {Object.entries(SCENARIOS).map(([value, label]) => (
                  <option key={value} value={value}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
          </>
        )}
        {doc && next && (
          <button
            type="button"
            onClick={() =>
              change({ ...doc, round: withState(doc.round, next.id, signedAt(now())) })
            }
          >
            Que firme {next.name}
          </button>
        )}
      </div>
      {own && active === OWN ? (
        <OwnDocument
          {...ownProps}
          own={own}
          owner={owner}
          onSigned={setOwn}
          onShared={(round) => {
            setOwn(null);
            setCreated(true);
            onRound?.(round);
            setDocs((was) => [{ round, me: owner.id, organizes: true }, ...was]);
            setOpen((was) => was.map((id) => (id === OWN ? round.id : id)));
            setActive(round.id);
          }}
          frame={({ center, panel, children }) => (
            <RoundWindow {...shell} center={center} panel={panel}>
              {children}
              {dialog}
            </RoundWindow>
          )}
        />
      ) : doc ? (
        <SharedDocument
          key={doc.round.id}
          doc={doc}
          owner={owner}
          phase={phase}
          scenario={scenario}
          saved={saved}
          stopping={stopping}
          created={created && doc.organizes}
          onChange={change}
          onStopped={() => {
            close(doc.round.id);
            setDocs(docs.filter((each) => each !== doc));
          }}
          frame={({ center, panel, children }) => (
            <RoundWindow {...shell} center={center} panel={panel}>
              {children}
              {dialog}
            </RoundWindow>
          )}
        />
      ) : (
        <RoundWindow
          {...shell}
          center={
            <Welcome
              recents={recents}
              rememberActivity
              showWelcome
              onShowWelcomeChange={fn()}
              onOpen={fn()}
              onOpenFolder={fn()}
              onOpenLink={() => setLink({})}
              onOpenStatus={fn()}
              onSelectRecent={selectRecent}
              onClearRecents={fn()}
              beforeRecents={<JointSection {...joint} />}
            />
          }
        >
          {dialog}
        </RoundWindow>
      )}
    </div>
  );
}
