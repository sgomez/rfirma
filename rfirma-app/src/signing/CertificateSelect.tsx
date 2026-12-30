//! El selector de certificado: el `Combobox` con la tarjeta de certificado por opción, primer bloque del panel de firma y el mismo en la sede.

import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { Combobox, type ComboboxOption } from "../design-system/Combobox";
import { Icon } from "../design-system/icons";
import { CertificateCard, shortStatusWarning, storeLabel } from "./CertificateCard";
import type { Certificate } from "./certificate";
import {
  certificateCompactSubtitle,
  certificateHeadline,
  groupCertificates,
  isUsable,
} from "./certificate";
import "./CertificateSelect.css";

interface CertificateSelectProps {
  certificates: readonly Certificate[];
  /** El elegido, o `null` mientras no hay ninguno. */
  chosen: Certificate | null;
  onChoose: (certificate: Certificate) => void;
  /** El alto máximo de la lista abierta, en px; la ventana lo recorta si no cabe. */
  listMaxHeight?: number;
  /** Hacia dónde se despliega la lista: arriba cuando la caja vive al pie de la ventana. */
  opens?: "down" | "up";
  /** La lista abierta señala el certificado por defecto en las sedes. */
  marksSiteDefault?: boolean;
  /** Una nota al pie de la lista abierta. */
  footer?: string;
  /** Poder no elegir ninguno: una primera opción sobre los certificados, con su texto. */
  none?: { label: string; onChoose: () => void };
  /** Hay uno guardado que no se encuentra: la caja lo dice y no marca ninguna opción. */
  missing?: string;
  /** El rótulo de la caja, si no es el del panel de firma. */
  label?: string;
  /** Mientras se listan los certificados: la caja lo dice y no se abre. */
  searching?: boolean;
  /** Sin ninguno que elegir: la caja se queda en su sitio, desactivada, y lo dice. */
  absent?: "empty" | "failed";
  disabled?: boolean;
  defaultOpen?: boolean;
}

const NONE_ID = "none";

/** Con qué certificado se firma: la caja de dos líneas que al abrirse es un buscador (docs/design/panel-de-firma.md). */
export function CertificateSelect({
  certificates,
  chosen,
  onChoose,
  label,
  none,
  missing,
  listMaxHeight = 480,
  opens = "down",
  footer,
  marksSiteDefault,
  searching = false,
  absent,
  disabled = false,
  defaultOpen = false,
}: CertificateSelectProps) {
  const { t, i18n } = useTranslation();
  const grouped = groupCertificates(certificates);
  const noneId = none && missing === undefined ? NONE_ID : null;
  const availableLabel = t("panel.certificate.groups.available");
  const unusableLabel = t("panel.certificate.groups.cannotUse");

  const optionOf = (
    certificate: Certificate,
    group: string,
  ): ComboboxOption<Certificate | null> => {
    const usable = isUsable(certificate.status);
    return {
      id: certificate.id,
      item: certificate,
      keywords: keywordsOf(certificate, t),
      group,
      disabled: !usable,
      title: usable
        ? rowTooltip(certificate, i18n.language, t)
        : shortStatusWarning(certificate.status, i18n.language, t),
    };
  };
  const options: ComboboxOption<Certificate | null>[] = [
    ...(none ? [{ id: NONE_ID, item: null, keywords: [none.label] }] : []),
    ...grouped.available.map((certificate) => optionOf(certificate, availableLabel)),
    ...grouped.unusable.map((certificate) => optionOf(certificate, unusableLabel)),
  ];

  return (
    <Combobox
      label={label ?? t("panel.certificate.title")}
      options={options}
      value={chosen?.id ?? noneId}
      onChange={(certificate) => (certificate === null ? none?.onChoose() : onChoose(certificate))}
      renderOption={(certificate) =>
        certificate === null ? (
          <span className="certificate-select__unchosen">{none?.label}</span>
        ) : (
          <CertificateCard certificate={certificate} marksSiteDefault={marksSiteDefault} />
        )
      }
      searchPlaceholder={t("panel.certificate.search")}
      emptyMessage={t("panel.certificate.noMatch")}
      countLabel={(shown, total) => t("panel.certificate.matches", { shown, total })}
      listMaxHeight={listMaxHeight}
      opens={opens}
      footer={footer}
      alwaysGroupHeaders
      disabled={searching || absent !== undefined || disabled}
      defaultOpen={defaultOpen}
    >
      {closedBox(searching, absent, chosen, missing ?? none?.label, t)}
    </Combobox>
  );
}

function closedBox(
  searching: boolean,
  absent: "empty" | "failed" | undefined,
  chosen: Certificate | null,
  unchosenLabel: string | undefined,
  t: TFunction,
) {
  if (searching) {
    return (
      <>
        <span className="certificate-select__spinner">
          <Icon name="loading" size={16} />
        </span>
        <span className="rf-text-muted certificate-select__unchosen">
          {t("panel.certificate.loading")}
        </span>
      </>
    );
  }
  if (absent !== undefined) {
    return (
      <span className="rf-text-muted certificate-select__unchosen">
        {t(absent === "empty" ? "panel.certificate.empty.title" : "panel.certificate.failed.title")}
      </span>
    );
  }
  if (chosen === null && unchosenLabel !== undefined) {
    return <span className="certificate-select__unchosen">{unchosenLabel}</span>;
  }
  if (chosen === null) {
    return (
      <span className="rf-text-muted certificate-select__unchosen">
        {t("panel.certificate.chooseOne")}
      </span>
    );
  }
  return (
    <span className="certificate-select__text">
      <span className="certificate-select__chosen">{certificateHeadline(chosen)}</span>
      <span className="rf-body rf-text-muted certificate-select__ellipsis">
        {certificateCompactSubtitle(chosen, t)}
      </span>
    </span>
  );
}

function keywordsOf(certificate: Certificate, t: TFunction): string[] {
  return [
    certificate.holderName,
    certificate.entityName ?? "",
    certificate.organizationIdentifier ?? "",
    certificate.idNumber,
    certificate.issuer,
    ...certificate.stores.map((store) => storeLabel(store, t)),
    certificate.capacity === "personal" ? t("panel.certificate.personalKeyword") : "",
  ];
}

function rowTooltip(certificate: Certificate, locale: string, t: TFunction): string {
  const issuer = t("panel.certificate.issuer", { issuer: certificate.issuer });
  const stores = certificate.stores;
  if (stores.length < 2) return issuer;
  const names = new Intl.ListFormat(locale, { type: "conjunction" }).format(
    stores.map((store) => storeLabel(store, t)),
  );
  return `${issuer} · ${t("panel.certificate.sameCertificateIn", { stores: names })}`;
}
