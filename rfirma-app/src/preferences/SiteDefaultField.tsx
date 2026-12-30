//! El campo «Certificado por defecto en las sedes» de Preferencias: el selector de certificado sobre lo guardado, que se relee al abrirse y con cada listado.

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { CertificateSelect } from "../signing/CertificateSelect";
import type { SiteDefault, SiteDefaultStore } from "../signing/certificate";
import type { CertificateListing } from "../signing/useCertificateListing";

export interface SiteDefaultFieldProps {
  store: SiteDefaultStore;
  listing: CertificateListing;
  /** Guarda y, si el disco lo rechaza, deja el aviso de la sección. */
  onSave: (write: () => Promise<void>) => Promise<void>;
}

export function SiteDefaultField({ store, listing, onSave }: SiteDefaultFieldProps) {
  const { t } = useTranslation();
  const [saved, setSaved] = useState<SiteDefault | null>(null);
  const [writes, setWrites] = useState(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `writes` dispara la relectura tras guardar.
  useEffect(() => {
    if (listing.kind === "loading") return;
    let current = true;
    store.readSiteDefault().then(
      (read) => {
        if (current) setSaved(read);
      },
      () => {
        if (current) setSaved({ kind: "unset" });
      },
    );
    return () => {
      current = false;
    };
  }, [store, listing, writes]);

  const write = (change: () => Promise<void>) =>
    onSave(async () => {
      await change();
      setWrites((count) => count + 1);
    });

  return (
    <CertificateSelect
      label={t("preferences.siteDefault.label")}
      certificates={listing.kind === "listed" ? listing.certificates : []}
      chosen={saved?.kind === "found" ? saved.certificate : null}
      onChoose={(certificate) => void write(() => store.chooseSiteDefault(certificate.id))}
      none={{
        label: t("preferences.siteDefault.none"),
        onChoose: () => void write(() => store.forgetSiteDefault()),
      }}
      missing={saved?.kind === "notFound" ? t("preferences.siteDefault.unavailable") : undefined}
      searching={saved === null}
    />
  );
}
