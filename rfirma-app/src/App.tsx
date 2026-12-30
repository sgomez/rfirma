//! El componente `App` de la ventana principal: compone los `App.use*`, reparte su estado por el árbol y entrega el `AppHandle` que abre sus vistas desde fuera.

import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { forgetActivity } from "./App.forgetActivity";
import type { MainWindowPorts } from "./App.ports";
import { useDropNotices } from "./App.useDropNotices";
import { useMassSigningClosing } from "./App.useMassSigningClosing";
import { useNativeTitlebar } from "./App.useNativeTitlebar";
import { useOpenShortcut } from "./App.useOpenShortcut";
import { usePreferencesState } from "./App.usePreferencesState";
import { useStartupNotices } from "./App.useStartupNotices";
import { useStartupWelcome } from "./App.useStartupWelcome";
import { AboutDialog } from "./about/AboutDialog";
import { DocumentTabs } from "./documents/DocumentTabs";
import { DragVeil } from "./documents/DragVeil";
import { type DocumentInHand, isAPdf } from "./documents/document";
import type { RecentDocument } from "./documents/recents";
import { type Documents, useDocuments } from "./documents/useDocuments";
import { useDragging } from "./documents/useDragging";
import { useOpenPdf } from "./documents/useOpenPdf";
import { Welcome } from "./documents/Welcome";
import { SigningJourneyDialogs } from "./journey/SigningJourneyDialogs";
import { type SigningJourney, useSigningJourney } from "./journey/useSigningJourney";
import { usePlacement } from "./placement/usePlacement";
import { PreferencesView } from "./preferences/PreferencesView";
import { isToday } from "./rounds/dates";
import { RoundCreatedDialog } from "./rounds/RoundCreatedDialog";
import { RoundFrame } from "./rounds/RoundFrame";
import { StartingRoundColumn } from "./rounds/StartingRoundColumn";
import { StartRoundButton } from "./rounds/StartRoundButton";
import { type SignedDocumentInFront, useRoundOffer } from "./rounds/useRoundOffer";
import { useStartingRound } from "./rounds/useStartingRound";
import { MainWindow } from "./shell/MainWindow";
import { type MenuAnchor, menuAnchorFor } from "./shell/menuAnchor";
import { MassSigningCenter } from "./signing/MassSigningCenter";
import { MassSigningCloseDialog } from "./signing/MassSigningCloseDialog";
import { MassSigningResult } from "./signing/MassSigningResult";
import { batchDestinationOf, type MassSigningList } from "./signing/massSigning";
import { NO_PREVIOUS_SIGNATURES } from "./signing/previousSignatures";
import { SignaturesPanel, SignedDocumentPanel } from "./signing/SignaturesPanel";
import { SigningPanel } from "./signing/SigningPanel";
import { useCertificateListing } from "./signing/useCertificateListing";
import { useMassSigning, useMassSigningReview } from "./signing/useMassSigning";
import { useSignatureReading } from "./signing/useSignatureReading";
import type { VisibleSignature } from "./signing/visibleSignature";
import { StatusWindow } from "./status/StatusWindow";
import { InstallUpdateDialog } from "./updates/InstallUpdateDialog";
import { NewVersionStrip } from "./updates/NewVersionStrip";
import { DocumentViewer } from "./viewer/DocumentViewer";
import { pageBoundsOnPageOf, standardRectOnPageOf } from "./viewer/signatureBox";

type OpenDialog = "about" | "installUpdate" | null;
type ActiveView = "status" | "preferences" | null;

const NO_RECENTS: readonly RecentDocument[] = [];

interface AppProps {
  /** Los puertos de la ventana. Ver [`MainWindowPorts`]. */
  ports: MainWindowPorts;
  initialSignature: VisibleSignature;
  /** La versión del binario que enseña «Acerca de». */
  version: string;
  /** Dónde va el menú. Por omisión, lo que diga la plataforma. */
  menuAnchor?: MenuAnchor;
  /** Recibe, una vez montada, el asa con la que `main.tsx` abre sus vistas desde fuera. */
  onReady?: (handle: AppHandle) => void;
  /** Otra pantalla tapa la ventana, como el asistente del primer arranque. */
  covered?: boolean;
  /** «Mostrar la bienvenida al abrir», leída antes del primer pintado. */
  welcomeAtStartup?: boolean;
}

/** El asa que `onReady` entrega: lo único de `App` que se abre desde fuera. */
export interface AppHandle {
  openStatus: () => void;
  openPreferences: () => void;
  openAbout: () => void;
}

/**
 * La composición: quién habla con quién.
 *
 * Todo lo que toca el disco entra por parámetro —los recientes, el portal y los
 * ajustes—, así que la aplicación entera se puede pintar en una prueba sin
 * backend. Quien elige las implementaciones de verdad es `main.tsx`.
 *
 * Los diálogos se montan **sobre** la ventana y no la desmontan: no hay
 * navegación, y los documentos abiertos siguen vivos debajo.
 */
export function App({
  ports,
  initialSignature,
  version,
  menuAnchor,
  onReady,
  covered = false,
  welcomeAtStartup = false,
}: AppProps) {
  const {
    recents,
    picker,
    drops,
    preferences,
    pdfs,
    destinations,
    certificates,
    rubrics,
    stamps,
    signer,
    opener,
    massSigning: massSigningBackend,
    rounds,
    googleAccount,
    versions,
    externalDestinations,
    status,
    titlebar,
    windowTheme,
    windowClosing,
  } = ports;
  const [dialog, setDialog] = useState<OpenDialog>(null);
  const [view, setView] = useState<ActiveView>(null);
  const { t } = useTranslation();

  useEffect(() => {
    onReady?.({
      openStatus: () => setView("status"),
      openPreferences: () => setView("preferences"),
      openAbout: () => setDialog("about"),
    });
  }, [onReady]);

  const { newVersion, versionDismissed, setVersionDismissed, setStatusRows, hasAttention } =
    useStartupNotices(status, versions);

  const certificateListing = useCertificateListing(certificates);
  const { settings, changeSettings, chooseDestination, rubric, rubricFailure, chooseRubric } =
    usePreferencesState(preferences, rubrics, covered, windowTheme);
  const rubricSection = useMemo(
    () => ({ value: rubric, failure: rubricFailure, choose: () => void chooseRubric() }),
    [rubric, rubricFailure, chooseRubric],
  );
  // Mientras los ajustes se leen todavía no se sabe, y lo guardado por omisión es recordar.
  const rememberActivity = settings?.rememberActivity ?? true;
  const documents = useDocuments(recents, picker, rememberActivity);
  const activeId = documents.active?.id ?? null;
  const massSigning = useMassSigning(massSigningBackend);
  const massShown = massSigning.active && massSigning.list !== null;
  const massRunning = massSigning.run.kind === "signing";
  const massClosing = useMassSigningClosing(massSigning, windowClosing);
  const front = massShown ? massSigning.template : documents.active;
  useHideMassSigningOnAnotherDocument(documents, massShown && !massRunning, massSigning.hide);
  const {
    pdf,
    failure: pdfFailure,
    sizeBytes,
    opening,
    open: openDocument,
    clearRecents,
  } = useOpenPdf({ ...documents, active: front }, pdfs);
  // Con la actividad apagada no se enseñan los recientes que ya hubiera guardados.
  const visibleRecents = rememberActivity ? documents.recents : NO_RECENTS;

  const standardRectOn = useMemo(() => (pdf === null ? null : standardRectOnPageOf(pdf)), [pdf]);
  const pageBoundsOn = useMemo(() => (pdf === null ? null : pageBoundsOnPageOf(pdf)), [pdf]);
  const placementState = usePlacement({
    document: opening,
    standardRectOn,
    pageBoundsOn,
    onChange: massShown ? massSigning.place : documents.place,
    fieldPageCount: massShown ? longestOf(massSigning.list) : null,
  });
  const { placement, viewPage, moveBox, sealPage } = placementState;

  const journey = useSigningJourney({
    ports: { signer, stamps, destinations, opener },
    document: { active: front, pdf, sizeBytes, opening },
    placement: placementState,
    certificates: certificateListing,
    rubric,
    settingsFolder: settings?.destination ?? null,
    initialSignature,
    reopenDocument: documents.reopen,
  });
  const { stamp, acknowledgement } = journey;
  const signedPages = journey.signature.value.enabled ? (placement?.pages ?? null) : null;
  useMassSigningReview(massSigningBackend, massSigning, signedPages);

  const signatureReading = useSignatureReading(
    signer,
    opener,
    massShown ? null : documents.active,
    visibleRecents.find((row) => row.id === activeId),
  );
  const roundOffer = useRoundOffer(
    rounds,
    massShown ? null : signedInFront(documents.active, journey),
    certificateListing.listing,
  );
  const startingRound = useStartingRound({
    rounds,
    google: googleAccount,
    activeId: massShown ? null : activeId,
    openIds: documents.tabs.map(({ id }) => id),
    offer: roundOffer,
  });
  const startedRound = startingRound.shown;
  // El recién firmado conserva el recuadro con el que se firmó.
  const besideTheRound = startedRound !== null && acknowledgement === null;
  const startRound = roundOffer && (
    <StartRoundButton disabled={journey.signals.signing} onClick={startingRound.start} />
  );
  const dragging = useDragging(drops);
  const { dropNotice, invocation } = useDropNotices(
    drops,
    documents.accept,
    documents.enter,
    activeId,
    signatureReading.view,
  );

  // Los dos avisos caben en el mismo sitio, y manda el del PDF: si el
  // documento que se soltó tampoco se deja pintar, eso es más urgente
  // que contar cuántos ficheros venían con él.
  const viewerFailure = pdfFailure ?? (dropNotice?.about === activeId ? dropNotice.failure : null);
  const startupScreen = useStartupWelcome(
    welcomeAtStartup,
    invocation,
    documents.tabs.length > 0 || viewerFailure !== null || massSigning.list !== null,
  );
  const changeShowWelcome = async (showWelcome: boolean) => {
    const current = settings ?? (await preferences.read());
    await changeSettings({ ...current, showWelcome }).catch(() => {});
  };

  const modalOpen =
    dialog !== null ||
    journey.signals.dialogOpen ||
    massClosing.asking ||
    startedRound?.announcing === true;
  const openFolder = () => massSigning.enter("folder");
  const signMass = async () => {
    const order = await journey.batchOrder();
    if (order !== null) await massSigning.sign(order);
  };
  const canOpen = !covered && view === null && !modalOpen;
  useOpenShortcut(openDocument, canOpen);

  const anchor = menuAnchor ?? menuAnchorFor(navigator.userAgent);
  const warningVisible = hasAttention && view !== "status";
  const openHelp = () => void externalDestinations.open("discussions");
  const signaturesShown = acknowledgement ?? signatureReading.reading;
  const acknowledgementMoment = acknowledgement && {
    kind: "acknowledgement" as const,
    signedAt: acknowledgement.signedAt,
    signatures: acknowledgement.signatures,
    findings: acknowledgement.findings,
    onChangeDestination: () => void acknowledgement.changeDestination(),
  };
  const readingMoment = signatureReading.reading && {
    kind: "reading" as const,
    state: signatureReading.reading,
    signable: signatureReading.reading.signable,
  };
  const signaturesMoment = acknowledgementMoment ?? readingMoment;
  const unlessModal = (action: () => void) => () => {
    if (!modalOpen) action();
  };
  useNativeTitlebar(
    titlebar,
    !covered && view === null,
    warningVisible && !covered,
    visibleRecents,
    {
      open: () => {
        if (canOpen) openDocument();
      },
      status: unlessModal(() => setView("status")),
      preferences: unlessModal(() => setView("preferences")),
      feedback: unlessModal(openHelp),
      about: unlessModal(() => setDialog("about")),
      clearRecents: unlessModal(clearRecents),
      massSigningFolder: unlessModal(() => massSigning.enter("folder")),
      recent: (id) => {
        const row = visibleRecents.find((one) => one.id === id);
        if (!modalOpen && row?.available) documents.select(row);
      },
    },
  );

  const forgetAll = () =>
    forgetActivity(
      () => preferences.forgetActivity(),
      () => documents.forgetAll(),
    );

  const notifyNewVersion = settings?.notifyNewVersion ?? true;

  const documentViewer = (
    <DocumentViewer
      pdf={pdf}
      stamped={stamp.pdf}
      stampFrozen={stamp.frozen}
      onGesture={stamp.onGesture}
      placement={
        (massShown && massSigning.templateRow?.pagesUnresolved) || besideTheRound ? null : placement
      }
      canPlace={journey.signature.value.enabled && !besideTheRound}
      onMove={moveBox}
      onTrace={sealPage}
      onPageChange={viewPage}
      onOpen={openDocument}
      onOpenFolder={openFolder}
      failure={viewerFailure}
      withoutPreview={front && !isAPdf(front) ? front.name : null}
      stamp={stamp.state}
      rubricGap={stamp.rubricGap}
      onComposeStamp={stamp.compose}
      onOpenHelp={openHelp}
    />
  );
  const massList = massShown ? massSigning.list : null;
  const markedCount = massSigning.list?.documents.filter((row) => row.included).length ?? 0;

  return (
    <>
      <MainWindow
        menuAnchor={anchor}
        hasAttention={warningVisible}
        onOpenStatus={() => setView("status")}
        onOpenPreferences={() => setView("preferences")}
        onOpenHelp={openHelp}
        onOpenAbout={() => setDialog("about")}
        view={
          view === "status" ? (
            <StatusWindow
              statusPort={status}
              externalDestinations={externalDestinations}
              onClose={() => setView(null)}
              onRowsChange={setStatusRows}
              reader={certificateListing.reader}
            />
          ) : view === "preferences" && settings !== null ? (
            <PreferencesView
              preferences={settings}
              onChooseDestination={chooseDestination}
              onChange={changeSettings}
              onForgetActivity={forgetAll}
              installedCertificates={certificateListing.installed}
              onInstallCertificate={certificateListing.install}
              onRemoveCertificate={certificateListing.remove}
              onEmptyStore={certificateListing.emptyStore}
              onClose={() => setView(null)}
            />
          ) : null
        }
        notification={
          <NewVersionStrip
            newVersion={versionDismissed || !notifyNewVersion ? null : newVersion}
            onOpen={setDialog}
            onDismiss={() => setVersionDismissed(true)}
          />
        }
        tabs={
          anchor === "titlebar" &&
          documents.tabs.length === 0 &&
          massSigning.list === null ? null : (
            <DocumentTabs
              tabs={documents.tabs}
              activeId={massShown ? null : activeId}
              recents={visibleRecents}
              onActivate={documents.activate}
              onClose={documents.close}
              onOpen={openDocument}
              onSelectRecent={documents.select}
              onClearRecents={clearRecents}
              signingLocked={journey.signals.signing || massRunning || startingRound.creating}
              withOpenButton={anchor !== "titlebar"}
              onMassSigning={massSigning.enter}
              massSigning={
                massSigning.list && {
                  total: markedCount,
                  active: massShown,
                  onActivate: massSigning.show,
                  onClose: massClosing.closeTab,
                }
              }
            />
          )
        }
        viewer={
          startupScreen === "welcome" ? (
            <Welcome
              recents={visibleRecents}
              rememberActivity={rememberActivity}
              showWelcome={settings?.showWelcome ?? welcomeAtStartup}
              onShowWelcomeChange={(show) => void changeShowWelcome(show)}
              onOpen={openDocument}
              onOpenFolder={openFolder}
              onOpenStatus={() => setView("status")}
              onSelectRecent={documents.select}
              onClearRecents={clearRecents}
            />
          ) : startupScreen === "waiting" ? null : massList ? (
            <MassSigningCenter
              list={massList}
              chosen={massSigning.templateRow}
              onChoose={massSigning.chooseTemplate}
              viewer={documentViewer}
              pagesInError={placementState.rangeError !== null}
              onAdd={massSigning.enter}
              onMark={(ids, included) => massSigning.mark(ids, included, signedPages)}
              run={massSigning.run}
              onStop={massSigning.stop}
              notice={massSigning.busy ? t("massSigning.busy") : null}
            />
          ) : (
            <RoundFrame
              column={
                startedRound && (
                  <StartingRoundColumn
                    round={startedRound}
                    actions={startingRound}
                    onOpenPreferences={() => setView("preferences")}
                    onOpenHelp={openHelp}
                  />
                )
              }
            >
              {documentViewer}
            </RoundFrame>
          )
        }
        panel={
          massList && massSigning.run.kind === "finished" ? (
            <MassSigningResult
              report={massSigning.run.report}
              onOpenFolder={massSigning.openDestination}
              onSignOthers={massSigning.startAgain}
              onRetry={() => massSigning.retry(signedPages)}
            />
          ) : massList ? (
            <SigningPanel
              document={{
                id: "mass-signing",
                name: t("massSigning.tab", { count: markedCount }),
                sizeBytes: null,
              }}
              previousSignatures={NO_PREVIOUS_SIGNATURES}
              certificate={journey.certificate}
              signature={journey.signature}
              placementState={placementState}
              rubric={rubricSection}
              destination={{
                value: batchDestinationOf(massList, {
                  besideEach: t("massSigning.besideEach"),
                  signedName: t("massSigning.signedName"),
                  signedNameInFolder: t("massSigning.signedNameInFolder"),
                }),
                chooseSingle: () => massSigning.chooseDestination(signedPages),
              }}
              signing={{
                running: massRunning,
                label: t("massSigning.signCount", { count: markedCount }),
                disabled: markedCount === 0,
                sign: signMass,
                back: massSigning.dismissFailure,
              }}
              onOpenHelp={openHelp}
              failure={massSigning.run.kind === "idle" ? massSigning.run.failure : null}
              onEmptyStore={() => void certificateListing.emptyStore()}
            />
          ) : startedRound !== null ? (
            <SignedDocumentPanel
              signedAt={
                startedRound.source.signedAt && isToday(startedRound.source.signedAt)
                  ? startedRound.source.signedAt
                  : null
              }
              signatures={startedRound.source.signatures}
              findings={startedRound.source.findings}
            />
          ) : signaturesShown !== null && signaturesMoment !== null ? (
            // Firmado: la columna derecha cambia de contenido, no de sitio. Es
            // el único acuse de recibo que recibe quien firma, así que se monta
            // en cuanto la postfirma devuelve el documento.
            // Solo mientras siga activo **el documento que se firmó**: el
            // recuento de páginas sale del PDF abierto, y con otro delante sería
            // el nombre de un fichero con las páginas de otro. Sin documento
            // activo tampoco se monta, o quedaría una tercera columna al lado
            // del visor vacío.
            <SignaturesPanel
              documentName={signaturesShown.documentName}
              destination={signaturesShown.destination}
              moment={signaturesMoment}
              onOpenDocument={signaturesShown.openDocument}
              onOpenFolder={signaturesShown.openFolder}
              onSign={signaturesShown.signAgain}
              failure={signaturesShown.openFailure}
              onOpenHelp={openHelp}
              lastAction={startRound}
            />
          ) : pdf && documents.active ? (
            <SigningPanel
              document={{
                id: documents.active.id,
                name: documents.active.name,
                sizeBytes,
              }}
              previousSignatures={journey.previousSignatures}
              certificate={journey.certificate}
              signature={journey.signature}
              placementState={placementState}
              rubric={rubricSection}
              destination={journey.destination}
              signing={journey.signing}
              onOpenHelp={openHelp}
              failure={journey.failure}
              onEmptyStore={() => void certificateListing.emptyStore()}
              lastAction={startRound}
            />
          ) : null
        }
      />
      {dialog === "about" && (
        <AboutDialog
          version={version}
          newVersion={newVersion}
          versions={versions}
          offerUpdate={notifyNewVersion}
          onOpenSourceCode={() => void externalDestinations.open("sourceCode")}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === "installUpdate" && newVersion !== null && (
        <InstallUpdateDialog
          newVersion={newVersion}
          versions={versions}
          onClose={() => setDialog(null)}
        />
      )}
      {dragging !== null && <DragVeil dragging={dragging} />}
      <SigningJourneyDialogs journey={journey} />
      {startedRound?.announcing && startedRound.stage.kind === "created" && (
        <RoundCreatedDialog
          expiresAt={startedRound.stage.round.expiresAt}
          copied={startedRound.copied}
          mailNotOpened={startedRound.mailNotOpened}
          onCopy={() => void startingRound.copyMessage()}
          onMail={() => void startingRound.mailMessage()}
          onClose={startingRound.closeAnnouncement}
        />
      )}
      {massClosing.asking && (
        <MassSigningCloseDialog
          onStopAndClose={massClosing.stopAndClose}
          onKeepSigning={massClosing.keepSigning}
        />
      )}
    </>
  );
}

/** El documento activo, si se acaba de firmar o ya traía firmas y admite más. */
function signedInFront(
  active: DocumentInHand | null,
  { acknowledgement, previousSignatures }: SigningJourney,
): SignedDocumentInFront | null {
  if (acknowledgement !== null) {
    const { documentName: name, signedAt, signatures, findings } = acknowledgement;
    return { document: null, name, signedAt, signatures, findings };
  }
  if (active === null || !isAPdf(active)) return null;
  const { signatures, findings, closed } = previousSignatures;
  if (signatures.length === 0 || closed === true) return null;
  return { document: active.id, name: active.name, signedAt: null, signatures, findings };
}

function longestOf(list: MassSigningList | null): number | null {
  const pages = (list?.documents ?? []).flatMap((row) =>
    row.refusal === null && row.pages !== null ? [row.pages] : [],
  );
  return pages.length === 0 ? null : Math.max(...pages);
}

/** Un documento traído delante, abierto, soltado o elegido, quita de delante la Firma masiva, salvo mientras firma. */
function useHideMassSigningOnAnotherDocument(
  documents: Documents,
  hideable: boolean,
  hide: () => void,
) {
  const { broughtToFront, active, reopen } = documents;
  const seen = useRef({ times: broughtToFront, id: active?.id ?? null });
  useEffect(() => {
    const before = seen.current;
    const id = active?.id ?? null;
    seen.current = { times: broughtToFront, id };
    if (!hideable || id === null || before.times === broughtToFront) return;
    hide();
    if (before.id === id) reopen();
  }, [broughtToFront, active, hideable, hide, reopen]);
}
