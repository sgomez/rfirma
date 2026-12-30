//! PROTOTIPO desechable: la ventana al estilo de VS Code, con los iconos a la izquierda, el listado de cada tipo de firma al lado y las pestañas de todo lo abierto encima.

import { type ReactNode, useCallback, useId, useRef, useState } from "react";
import { fn } from "storybook/test";
import { Button } from "../../../design-system/Button";
import { Icon } from "../../../design-system/icons";
import { Menu, MenuItem } from "../../../design-system/Menu";
import { DocumentTabs } from "../../../documents/DocumentTabs";
import { RecentRows } from "../../../documents/RecentRows";
import { storyRecents } from "../../../documents/testing/fixtures";
import { MainWindow } from "../../../shell/MainWindow";
import type { StoryMassSigningMoment } from "../../../signing/testing/fixtures";
import "../../../documents/DropZone.css";
import "../../../signing/MassSigningCenter.css";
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
import { muted } from "../ronda/pieces";
import { SharedDocument } from "../ronda/shared";
import { BATCH_TOTAL, BatchDocument } from "./batch";
import { BatchGlyph, Dot, GearGlyph, JointGlyph, JointRows, SignGlyph } from "./list";
import "./places.css";
import "./workbench.css";

type Section = "sign" | "batch" | "joint";
const OWN = "own";
const BATCH = "batch";
const NEW_PDF: Own = { name: "Solicitud de subvención.pdf", signed: null };
const ARRIVING = roundOf(HALF_ROUND.signers, {}, { id: "obra", document: "Licencia de obra.pdf" });

const SECTIONS = [
  { id: "sign", text: "Firmar un PDF", Glyph: SignGlyph },
  { id: "batch", text: "Firma en lote", Glyph: BatchGlyph },
  { id: "joint", text: "Firmas conjuntas", Glyph: JointGlyph },
] as const;

export interface WorkbenchProps {
  docs?: readonly KnownRound[];
  /** Las pestañas: `own` es un PDF suelto y `batch`, el lote. La primera, delante. */
  open?: readonly string[];
  /** El listado a la vista; `null` deja la columna del documento, si la tiene. */
  listing?: Section | null;
  news?: readonly string[];
  batch?: StoryMassSigningMoment;
}

export function Workbench({
  docs: initialDocs = [],
  open: initialOpen = [],
  listing: initialListing = null,
  news: initialNews = [],
  batch: initialBatch = "review",
}: WorkbenchProps) {
  const [docs, setDocs] = useState(initialDocs);
  const [own, setOwn] = useState<Own>(NEW_PDF);
  const [open, setOpen] = useState(initialOpen);
  const [active, setActive] = useState<string | null>(initialOpen[0] ?? null);
  const [listing, setListing] = useState(initialListing);
  const [news, setNews] = useState<ReadonlySet<string>>(new Set(initialNews));
  const [batch, setBatch] = useState(initialBatch);
  const [linking, setLinking] = useState(false);
  const [created, setCreated] = useState<string | null>(null);

  const doc = docs.find(({ round }) => round.id === active) ?? null;
  const kindOf = (id: string | null): Section =>
    id === BATCH ? "batch" : id === OWN || id === null ? "sign" : "joint";
  const section = listing ?? kindOf(active);

  const activate = (id: string | null) => {
    setActive(id);
    setListing(null);
    if (id !== null) setNews((was) => new Set([...was].filter((each) => each !== id)));
  };
  const show = (id: string) => {
    setOpen((was) => (was.includes(id) ? was : [...was, id]));
    activate(id);
  };
  const close = (id: string) => {
    const left = open.filter((each) => each !== id);
    setOpen(left);
    if (id === BATCH) setBatch("review");
    if (id !== active) return;
    const next = left[0] ?? null;
    setActive(next);
    setListing(next === null ? kindOf(id) : null);
  };
  const choose = (next: Section) => {
    if (next === "batch" && open.includes(BATCH)) return activate(BATCH);
    setListing(listing === next && active !== null ? null : next);
  };
  const change = (next: KnownRound) =>
    setDocs((was) => was.map((each) => (each.round.id === next.round.id ? next : each)));

  const elsewhere = docs.find(
    (each) =>
      each.organizes && each !== doc && each.round.signers.some((s) => s.state.kind === "missing"),
  );
  const nextSigner = elsewhere?.round.signers.find((each) => each.state.kind === "missing");

  const listings: Record<Section, ReactNode> = {
    sign: (
      <Listing title="Firmar un PDF" action="Abrir PDF…" onAction={() => show(OWN)}>
        <span className="rf-label wb-label">Abiertos recientemente</span>
        <RecentRows
          recents={storyRecents.slice(1)}
          openIds={new Set(open)}
          onSelect={() => show(OWN)}
        />
      </Listing>
    ),
    batch: (
      <Listing title="Firma en lote" action="Abrir carpeta…" onAction={() => show(BATCH)}>
        <span className={`rf-body wb-label ${muted}`}>
          Firma de una vez todos los PDF de una carpeta.
        </span>
      </Listing>
    ),
    joint: (
      <Listing title="Firmas conjuntas" action="Abrir enlace…" onAction={() => setLinking(true)}>
        {docs.length === 0 ? (
          <span className={`rf-body wb-label ${muted}`}>
            Abre el enlace que te hayan enviado, o firma un PDF y pide que lo firmen otros.
          </span>
        ) : (
          <JointRows docs={docs} news={news} active={active} onSelect={show} />
        )}
      </Listing>
    ),
  };
  const shownListing = listing ?? (active === null ? "sign" : null);

  const frame = ({
    center,
    panel,
    children,
  }: {
    center: ReactNode;
    panel?: ReactNode;
    children?: ReactNode;
  }) => (
    <div className="ronda-frame">
      <MainWindow
        menuAnchor="titlebar"
        onOpenPreferences={fn()}
        onOpenAbout={fn()}
        tabs={
          <DocumentTabs
            withOpenButton={false}
            tabs={open.flatMap((id) => {
              const each = docs.find(({ round }) => round.id === id);
              const name = id === OWN ? own.name : each?.round.document;
              return name === undefined
                ? []
                : [
                    {
                      id,
                      name,
                      badge: "Unsigned" as const,
                      modified: null,
                      placement: null,
                      remembered: false,
                    },
                  ];
            })}
            activeId={active}
            recents={[]}
            onActivate={activate}
            onClose={close}
            onOpen={fn()}
            onSelectRecent={fn()}
            onClearRecents={fn()}
            massSigning={
              open.includes(BATCH)
                ? {
                    total: BATCH_TOTAL,
                    active: active === BATCH,
                    onActivate: () => activate(BATCH),
                    onClose: () => close(BATCH),
                  }
                : null
            }
          />
        }
        viewer={
          <div className="wb">
            <Rail section={section} news={news.size > 0} onChoose={choose} />
            {shownListing && listings[shownListing]}
            <div className={shownListing ? "wb__main wb__main--listing" : "wb__main"}>{center}</div>
          </div>
        }
        panel={panel ?? null}
      />
      {children}
      {linking && (
        <OpenLinkDialog
          onClose={() => setLinking(false)}
          onOpened={() => {
            setLinking(false);
            setDocs((was) =>
              was.some(({ round }) => round.id === ARRIVING.id)
                ? was
                : [...was, { round: ARRIVING, me: MARTA.id, organizes: false }],
            );
            show(ARRIVING.id);
          }}
        />
      )}
    </div>
  );

  return (
    <div>
      <div className="ronda-bar" role="toolbar" aria-label="Control del prototipo">
        <strong>PROTOTIPO</strong>
        <span>B · Estilo VS Code</span>
        {linking && (
          <button type="button" onClick={() => pasteText(messageOf(ARRIVING))}>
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
            }}
          >
            Mientras tanto, firma {nextSigner.name}
          </button>
        )}
      </div>
      {active === OWN ? (
        <OwnDocument
          own={own}
          owner={MARTA}
          onSigned={setOwn}
          onShared={(round) => {
            setOwn(NEW_PDF);
            setCreated(round.id);
            setDocs((was) => [...was, { round, me: MARTA.id, organizes: true }]);
            setOpen((was) => was.map((id) => (id === OWN ? round.id : id)));
            activate(round.id);
          }}
          frame={frame}
        />
      ) : active === BATCH ? (
        <BatchDocument moment={batch} onMoment={setBatch} frame={frame} />
      ) : doc ? (
        <SharedDocument
          key={doc.round.id}
          doc={doc}
          owner={MARTA}
          created={created === doc.round.id}
          onChange={change}
          onBack={() => setListing("joint")}
          onStopped={() => {
            close(doc.round.id);
            setDocs(docs.filter((each) => each !== doc));
          }}
          frame={frame}
        />
      ) : (
        frame({
          center: (
            <div className="places-empty">
              <div className="drop-zone">
                <span className="drop-zone__icon">
                  <Icon name="dropFile" size={32} />
                </span>
                <span className="rf-title drop-zone__title">
                  Arrastra aquí un PDF o una carpeta
                </span>
              </div>
            </div>
          ),
        })
      )}
    </div>
  );
}

function Listing({
  title,
  action,
  onAction,
  children,
}: {
  title: string;
  action: string;
  onAction: () => void;
  children: ReactNode;
}) {
  return (
    <section className="mass-signing__list wb-listing" aria-label={title}>
      <div className="ronda-head">
        <span className="rf-title">{title}</span>
      </div>
      <div className="mass-signing__rows ronda-people">{children}</div>
      <div className="ronda-foot">
        <Button variant="secondary" onClick={onAction}>
          {action}
        </Button>
      </div>
    </section>
  );
}

function Rail({
  section,
  news,
  onChoose,
}: {
  section: Section;
  news: boolean;
  onChoose: (section: Section) => void;
}) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const close = useCallback(() => setOpen(false), []);
  return (
    <nav className="wb-rail" aria-label="Tipos de firma">
      {SECTIONS.map(({ id, text, Glyph }) => (
        <button
          key={id}
          type="button"
          className="wb-rail__item"
          title={text}
          aria-label={text}
          aria-current={section === id ? "page" : undefined}
          onClick={() => onChoose(id)}
        >
          <Glyph />
          {id === "joint" && news && <Dot />}
        </button>
      ))}
      <div className="wb-rail__end" ref={anchor}>
        <button
          type="button"
          ref={trigger}
          className="wb-rail__item"
          title="Ajustes y ayuda"
          aria-label="Ajustes y ayuda"
          aria-haspopup="menu"
          aria-expanded={open}
          aria-controls={open ? menuId : undefined}
          onClick={() => setOpen(!open)}
        >
          <GearGlyph />
        </button>
        <Menu
          open={open}
          onClose={close}
          anchorRef={anchor}
          returnFocusRef={trigger}
          id={menuId}
          className="wb-rail__menu"
        >
          {["Estado de rFirma", "Preferencias", "Ayuda", "Acerca de rFirma"].map((text) => (
            <MenuItem key={text} onClick={close}>
              {text}
            </MenuItem>
          ))}
        </Menu>
      </div>
    </nav>
  );
}
