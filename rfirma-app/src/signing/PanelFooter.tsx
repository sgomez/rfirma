//! El pie fijo del panel, también tras firmar: el destino y, según el estado, «Firmar», «Reintentar» y «Volver» o las salidas de abrir el firmado.

import type { TFunction } from "i18next";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../design-system/Button";
import { classNames } from "../design-system/classNames";
import { Icon } from "../design-system/icons";
import { Row } from "../design-system/Row";
import type { Certificate, CertificateState } from "./certificate";
import { isUsable } from "./certificate";
import type { Destination } from "./destination";
import { shortenDestination } from "./destination";
import type { SigningFailure } from "./failure";

interface PanelFooterCommonProps {
  documentName: string;
  /** El botón que cierra el pie, bajo la fila de acciones. */
  lastAction?: ReactNode;
}

interface PanelFooterSigningProps extends PanelFooterCommonProps {
  moment?: undefined;
  /** `null`, si la firma no se guarda en el equipo. */
  destination: Destination | null;
  failure: SigningFailure | null;
  onChangeDestination: (() => void) | undefined;
  signing: boolean;
  blocked: boolean;
  /** Si la firma local lo rechaza por certificado. */
  closed: boolean;
  certificate: CertificateState;
  onSign: () => void;
  /** El texto del botón de firmar, si no es «Firmar». */
  signLabel?: string;
  /** Si el botón queda desactivado por algo ajeno al panel, como no tener nada marcado. */
  signDisabled?: boolean;
  /** Cierra el error y vuelve al panel, con el ciclo a medias olvidado en el backend. */
  onBack: () => void;
}

interface PanelFooterExitsProps extends PanelFooterCommonProps {
  destination: Destination;
  /** Abre el documento con el visor del sistema. */
  onOpenDocument: () => void;
  /** Abre la carpeta donde está, con las firmas anteriores dentro. */
  onOpenFolder: () => void;
  /** Vuelve al panel de firma con el original releído del disco. */
  onSign: () => void;
}

interface PanelFooterAcknowledgementProps extends PanelFooterExitsProps {
  moment: "acknowledgement";
  /** Mueve el destino del documento firmado (ADR-0011). */
  onChangeDestination: () => void;
}

interface PanelFooterReadingProps extends PanelFooterExitsProps {
  moment: "reading";
  /** Si el documento se puede firmar en el escritorio, que solo firma PDF. */
  signable: boolean;
  onChangeDestination?: never;
}

type PanelFooterProps =
  | PanelFooterSigningProps
  | PanelFooterAcknowledgementProps
  | PanelFooterReadingProps;

/** El mensaje de destino no escribible, con la carpeta en negrita. */
function unwritableMessage(message: string, folder: string) {
  const at = message.indexOf(folder);
  if (at < 0) {
    return message;
  }
  return (
    <>
      {message.slice(0, at)}
      <strong>{folder}</strong>
      {message.slice(at + folder.length)}
    </>
  );
}

/**
 * El pie del panel: 162 px en todos los estados, y lo que ocupe si lo cierra otro botón
 * (docs/design/panel-de-firma.md § Pie fijo). El destino arriba —«Guardar
 * en» mientras se decide, «Documento» en el resumen— y, abajo, la fila de 44 px
 * con la acción del momento: «Firmar», «Reintentar»/«Volver», o los dos
 * caminos hasta el fichero firmado y «Firmar».
 */
export function PanelFooter(props: PanelFooterProps) {
  const { t } = useTranslation();
  const signable = props.moment !== "reading" || props.signable;

  return (
    <footer
      className={classNames(
        "panel__footer",
        props.lastAction || props.destination === null ? "panel__footer--taller" : undefined,
      )}
    >
      {props.destination !== null && (
        <DestinationBox
          destination={props.destination}
          documentName={props.documentName}
          signed={props.moment !== undefined}
          signing={props.moment === undefined && props.signing}
          onChange={props.onChangeDestination}
        />
      )}
      {props.moment !== undefined ? (
        <Row gap="xs" className="panel__signed-actions">
          <Button variant="primary" className="panel__signed-open" onClick={props.onOpenDocument}>
            {t(signable ? "panel.signed.openDocument" : "panel.signed.openFile")}
          </Button>
          <Button
            variant="secondary"
            title={t("panel.signed.openFolder")}
            className="panel__signed-folder"
            onClick={props.onOpenFolder}
          >
            <Icon name="folder" />
          </Button>
          <Button
            variant="ghost"
            className="panel__signed-sign"
            title={signable ? undefined : t("panel.signed.onlyPdfs")}
            disabled={!signable}
            onClick={props.onSign}
          >
            {t("actions.sign")}
          </Button>
        </Row>
      ) : (
        <>
          {props.failure && (
            <Row gap="xs" className="panel__failure-actions">
              <Button variant="primary" className="panel__failure-retry" onClick={props.onSign}>
                {t("actions.retry")}
              </Button>
              <Button variant="ghost" className="panel__failure-back" onClick={props.onBack}>
                {t("actions.back")}
              </Button>
            </Row>
          )}
          {!props.failure && (
            <SignButton
              chosen={props.certificate.kind === "chosen" ? props.certificate.certificate : null}
              signing={props.signing}
              blocked={props.blocked}
              closed={props.closed}
              label={props.signLabel}
              unavailable={props.signDisabled === true}
              onSign={props.onSign}
            />
          )}
        </>
      )}
      {props.lastAction}
    </footer>
  );
}

interface DestinationBoxProps {
  destination: Destination;
  documentName: string;
  signed: boolean;
  signing: boolean;
  onChange: (() => void) | undefined;
}

function DestinationBox({
  destination,
  documentName,
  signed,
  signing,
  onChange,
}: DestinationBoxProps) {
  const { t } = useTranslation();
  const fullName = destination.name ?? documentName;
  const shortened = shortenDestination({ folder: destination.folder, name: fullName });
  const writable = signed || destination.writable;
  return (
    <div className="panel__destination">
      <Row className="panel__destination-label-row">
        <p className="rf-label panel__destination-label">
          {t(signed ? "panel.signed.document" : "panel.footer.savedIn")}
        </p>
        {onChange !== undefined && (
          <Button
            variant="ghost"
            className={`panel__destination-change${signing ? " panel__controls--dim" : ""}`}
            onClick={onChange}
          >
            {t("actions.change")}
          </Button>
        )}
      </Row>
      {writable ? (
        <div className="panel__destination-box">
          {destination.folder !== "" && (
            <Row
              as="span"
              gap="xs"
              className="rf-text-muted panel__destination-folder"
              title={destination.folder}
            >
              <Icon name="folder" size={15} />
              <span className="panel__destination-ellipsis">{shortened.folder}</span>
            </Row>
          )}
          <Row as="span" gap="xs" className="panel__destination-name" title={fullName}>
            <Icon name="document" size={15} />
            <span className="panel__destination-ellipsis">{shortened.name}</span>
          </Row>
        </div>
      ) : (
        <Row gap="xs" className="panel__destination-unwritable">
          <Icon name="warning" size={16} />
          <span className="panel__destination-unwritable-text" title={destination.folder}>
            {unwritableMessage(
              t("panel.footer.unwritable", { folder: shortened.folder }),
              shortened.folder,
            )}
          </span>
        </Row>
      )}
    </div>
  );
}

interface SignButtonProps {
  chosen: Certificate | null;
  signing: boolean;
  /** Con la firma visible encendida y el rango en error o el recuadro vacío. */
  blocked: boolean;
  closed: boolean;
  label: string | undefined;
  unavailable: boolean;
  onSign: () => void;
}

function SignButton({
  chosen,
  signing,
  blocked,
  closed,
  label,
  unavailable,
  onSign,
}: SignButtonProps) {
  const { t } = useTranslation();
  const usable = chosen !== null && isUsable(chosen.status);
  return (
    <Row className="panel__sign-row">
      <Button
        variant="primary"
        className="panel__sign"
        title={signButtonTitle(t, closed)}
        disabled={signing || blocked || closed || unavailable || !usable}
        onClick={onSign}
      >
        {signing ? t("panel.footer.signing") : (label ?? t("actions.sign"))}
      </Button>
    </Row>
  );
}

function signButtonTitle(t: TFunction, closed: boolean) {
  return closed ? t("panel.previousSignatures.closed") : undefined;
}
