//! PROTOTIPO desechable: la ventana de quien tiene firmas conjuntas en marcha, que se encuentran en el menú «Abrir» y en la bienvenida.

import { type ReactNode, useState } from "react";
import { fn } from "storybook/test";
import { Button } from "../../../design-system/Button";
import { Icon } from "../../../design-system/icons";
import { DropZone } from "../../../documents/DropZone";
import { storyRecents } from "../../../documents/testing/fixtures";
import { Welcome } from "../../../documents/Welcome";
import { OpenLinkDialog, pasteText } from "../ronda/link";
import {
  HALF_ROUND,
  type KnownRound,
  MARTA,
  messageOf,
  now,
  roundOf,
  signedAt,
  skipWait,
  withState,
} from "../ronda/model";
import { type Own, OwnDocument } from "../ronda/own";
import { RoundWindow } from "../ronda/pieces";
import { SharedDocument } from "../ronda/shared";
import { type JointListProps, JointRows, JointSection } from "./list";

const OWN = "own";
const NEW_PDF: Own = { name: "Solicitud de subvención.pdf", signed: null };

/** Lo que ha pasado en un documento que no está delante. */
interface Toast {
  id: string;
  text: string;
}

export interface PlacesProps {
  docs?: readonly KnownRound[];
  /** Las pestañas abiertas; `own` es un PDF suyo sin firmar. La primera, delante. */
  open?: readonly string[];
  news?: readonly string[];
  /** Sin bienvenida ni recientes. */
  bare?: boolean;
  toast?: Toast | null;
}

export function Places({
  docs: initialDocs = [],
  open: initialOpen = [],
  news: initialNews = [],
  bare = false,
  toast: initialToast = null,
}: PlacesProps) {
  const [docs, setDocs] = useState(initialDocs);
  const [own, setOwn] = useState<Own | null>(NEW_PDF);
  const [open, setOpen] = useState(initialOpen);
  const [active, setActive] = useState<string | null>(initialOpen[0] ?? null);
  const [news, setNews] = useState<ReadonlySet<string>>(new Set(initialNews));
  const [recents, setRecents] = useState(bare ? [] : storyRecents.slice(1));
  const [linking, setLinking] = useState(false);
  const [toast, setToast] = useState(initialToast);
  const [created, setCreated] = useState<string | null>(null);
  const doc = docs.find(({ round }) => round.id === active) ?? null;

  const activate = (id: string | null) => {
    setActive(id);
    if (id === null) return;
    if (id === toast?.id) setToast(null);
    setNews((was) => new Set([...was].filter((each) => each !== id)));
  };
  const show = (id: string) => {
    setOpen((was) => (was.includes(id) ? was : [...was, id]));
    activate(id);
  };
  const close = (id: string) => {
    const left = open.filter((each) => each !== id);
    setOpen(left);
    if (active === id) activate(left[0] ?? null);
  };
  const remove = (id: string) => {
    close(id);
    setDocs((was) => was.filter(({ round }) => round.id !== id));
  };
  const change = (next: KnownRound) =>
    setDocs((was) => was.map((each) => (each.round.id === next.round.id ? next : each)));

  const elsewhere = docs.find(
    (each) =>
      each.organizes && each !== doc && each.round.signers.some((s) => s.state.kind === "missing"),
  );
  const nextSigner = elsewhere?.round.signers.find((each) => each.state.kind === "missing");
  const list: JointListProps = { docs, news, onSelect: show, onRemove: remove };
  const arriving = roundOf(
    HALF_ROUND.signers,
    {},
    { id: "obra", document: "Licencia de obra.pdf" },
  );

  const shell = {
    tabs: open.flatMap((id) => {
      if (id === OWN) return own ? [{ id, name: own.name }] : [];
      const each = docs.find(({ round }) => round.id === id);
      return each ? [{ id, name: each.round.document }] : [];
    }),
    activeTab: active,
    onActivateTab: activate,
    onCloseTab: close,
    onOpenLink: () => setLinking(true),
    onOpen: () => show(OWN),
    recents,
    onClearRecents: () => setRecents([]),
    jointRows: docs.length > 0 && <JointRows {...list} inMenu />,
  };

  const frame = ({
    center,
    panel,
    children,
  }: {
    center: ReactNode;
    panel?: ReactNode;
    children?: ReactNode;
  }) => (
    <RoundWindow {...shell} center={center} panel={panel}>
      {children}
      {toast && (
        <div className="places-toast" role="status">
          <span className="rf-body">{toast.text}</span>
          <Button variant="secondary" onClick={() => show(toast.id)}>
            Ver
          </Button>
          <Button variant="ghost" size="sm" aria-label="Descartar" onClick={() => setToast(null)}>
            <Icon name="close" />
          </Button>
        </div>
      )}
      {linking && (
        <OpenLinkDialog
          onClose={() => setLinking(false)}
          onOpened={() => {
            setLinking(false);
            setDocs((was) =>
              was.some(({ round }) => round.id === arriving.id)
                ? was
                : [...was, { round: arriving, me: MARTA.id, organizes: false }],
            );
            show(arriving.id);
          }}
        />
      )}
    </RoundWindow>
  );

  const empty = () => {
    const joint = <JointSection {...list} />;
    if (bare)
      return (
        <div className="places-empty">
          <DropZone onOpen={() => show(OWN)} onOpenFolder={fn()} onOpenLink={shell.onOpenLink} />
          <div className="places-empty__list">{joint}</div>
        </div>
      );
    return (
      <Welcome
        recents={recents}
        rememberActivity
        showWelcome
        onShowWelcomeChange={fn()}
        onOpen={() => show(OWN)}
        onOpenFolder={fn()}
        onOpenLink={shell.onOpenLink}
        onOpenStatus={fn()}
        onSelectRecent={fn()}
        onClearRecents={shell.onClearRecents}
        beforeRecents={joint}
      />
    );
  };

  return (
    <div>
      <div className="ronda-bar" role="toolbar" aria-label="Control del prototipo">
        <strong>PROTOTIPO</strong>
        <span>Equipo de {MARTA.name}</span>
        {linking && (
          <button type="button" onClick={() => pasteText(messageOf(arriving))}>
            Pegar un mensaje de ejemplo
          </button>
        )}
        {active !== null && (
          <button type="button" onClick={skipWait}>
            Saltar la espera
          </button>
        )}
        {elsewhere && nextSigner && (
          <button
            type="button"
            onClick={() => {
              change({
                ...elsewhere,
                round: withState(elsewhere.round, nextSigner.id, signedAt(now())),
              });
              setNews((was) => new Set([...was, elsewhere.round.id]));
              setToast({
                id: elsewhere.round.id,
                text: `${nextSigner.name} ha firmado ${elsewhere.round.document}`,
              });
            }}
          >
            Mientras tanto, firma {nextSigner.name}
          </button>
        )}
      </div>
      {own && active === OWN ? (
        <OwnDocument
          own={own}
          owner={MARTA}
          onSigned={setOwn}
          onShared={(round) => {
            setOwn(null);
            setCreated(round.id);
            setDocs((was) => [...was, { round, me: MARTA.id, organizes: true }]);
            setOpen((was) => was.map((id) => (id === OWN ? round.id : id)));
            activate(round.id);
          }}
          frame={frame}
        />
      ) : doc ? (
        <SharedDocument
          key={doc.round.id}
          doc={doc}
          owner={MARTA}
          created={created === doc.round.id}
          onChange={change}
          onStopped={() => {
            close(doc.round.id);
            setDocs(docs.filter((each) => each !== doc));
          }}
          frame={frame}
        />
      ) : (
        frame({ center: empty() })
      )}
    </div>
  );
}
