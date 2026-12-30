//! La pieza de dominio que pinta un certificado: titular o representado, línea con el NIF, almacenes, caducidad y motivo si no sirve para firmar.

import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { Badge } from "../design-system/Badge";
import { Icon } from "../design-system/icons";
import type { Certificate } from "./certificate";
import { certificateHeadline, certificateSubtitle, expiryMonthYear, isUsable } from "./certificate";
import { browserStoreLabel, isBrowserStoreMark } from "./storeMark";
import "./CertificateCard.css";

type Store = Certificate["stores"][number];

interface CertificateCardProps {
  certificate: Certificate;
  /** Señala con «Por defecto» el certificado por defecto en las sedes. */
  marksSiteDefault?: boolean;
}

/** Cómo se ve un certificado, igual en el selector y en la lista de Preferencias. */
export function CertificateCard({ certificate, marksSiteDefault = false }: CertificateCardProps) {
  const { t, i18n } = useTranslation();
  const usable = isUsable(certificate.status);
  return (
    <span className={`certificate-card${usable ? "" : " certificate-card--unusable"}`}>
      <span className="certificate-card__headline">{certificateHeadline(certificate)}</span>
      <span className="rf-body certificate-card__line">{certificateSubtitle(certificate, t)}</span>
      <span className="certificate-card__meta">
        {marksSiteDefault && certificate.siteDefault && (
          <Badge variant="primary" className="certificate-card__store">
            {t("panel.certificate.siteDefault")}
          </Badge>
        )}
        {certificate.stores.map((store) => (
          <Badge key={storeLabel(store, t)} className="certificate-card__store">
            {storeLabel(store, t)}
          </Badge>
        ))}
        {certificate.status.kind === "valid" && (
          <span className="rf-body rf-text-muted certificate-card__expiry">
            {t("panel.certificate.expiresIn", {
              date: expiryMonthYear(certificate.status.notAfter),
            })}
          </span>
        )}
      </span>
      {!usable && (
        <span className="certificate-card__reason">
          <StatusIcon status={certificate.status} />
          <span className="rf-body">
            {shortStatusWarning(certificate.status, i18n.language, t)}
          </span>
        </span>
      )}
    </span>
  );
}

/** El rótulo de un almacén, del catálogo. */
export function storeLabel(store: Store, t: TFunction): string {
  if (isBrowserStoreMark(store)) {
    return browserStoreLabel(store);
  }
  switch (store) {
    case "dnie":
      return t("panel.certificate.stores.dnie");
    case "card":
      return t("status.storeBrands.card");
    case "sharedChromium":
      return t("status.storeBrands.sharedChromium");
    case "nssdb":
      return t("panel.certificate.stores.nssdb");
    case "installed":
      return t("panel.certificate.stores.installed");
    case "windows":
      return t("status.storeBrands.windows");
    case "macos":
      return t("status.storeBrands.macos");
  }
}

function StatusIcon({ status }: { status: Certificate["status"] }) {
  switch (status.kind) {
    case "expired":
    case "notYetValid":
      return <Icon name="outOfValidity" />;
    case "revoked":
      return <Icon name="revoked" />;
    default:
      return null;
  }
}

/** Por qué no se puede firmar con este certificado, en la frase corta de su fila. */
export function shortStatusWarning(
  status: Certificate["status"],
  locale: string,
  t: TFunction,
): string {
  switch (status.kind) {
    case "expired":
      return t("panel.certificate.expiredShort", {
        date: new Intl.DateTimeFormat(locale, { dateStyle: "long" }).format(status.notAfter * 1000),
      });
    case "notYetValid":
      return t("panel.certificate.notYetValidShort");
    case "revoked":
      return t("panel.certificate.revokedShort", { reason: status.reason });
    default:
      return t("panel.certificate.unreadableShort");
  }
}
