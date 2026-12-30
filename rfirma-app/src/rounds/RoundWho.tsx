//! El desplegable «¿Quién eres?» de un documento compartido, sobre el panel de firma: quienes faltan por firmar, y nada si solo falta una persona.

import { useTranslation } from "react-i18next";
import { Combobox } from "../design-system/Combobox";
import { choicesIn, isOnlyOneLeft, meIn, type RoundInHand } from "./roundInHand";
import "../signing/CertificateSelect.css";

interface RoundWhoProps {
  inHand: RoundInHand;
  onChoose: (signer: number) => void;
}

export function RoundWho({ inHand, onChoose }: RoundWhoProps) {
  const { t } = useTranslation();
  const { round, identified, step } = inHand;
  if (identified === null || isOnlyOneLeft(round)) return null;
  const me = meIn(inHand);
  const options = choicesIn(round).map((position) => {
    const name = round.signers[position]?.name ?? "";
    return { id: String(position), item: { position, name }, keywords: [name], title: name };
  });
  return (
    <div className={step === null ? undefined : "panel__controls--dim"}>
      <Combobox
        label={t("rounds.whoAreYou")}
        options={options}
        value={me === null ? null : String(me)}
        onChange={({ position }) => onChoose(position)}
        renderOption={({ name }) => (
          <span className="rf-body certificate-select__ellipsis">{name}</span>
        )}
        searchPlaceholder={t("rounds.searchYourName")}
        emptyMessage={t("rounds.noNameMatches")}
        countLabel={(shown, total) => t("panel.certificate.matches", { shown, total })}
        disabled={step !== null}
      >
        {me === null ? (
          <span className="rf-text-muted certificate-select__unchosen">
            {t("rounds.chooseYourName")}
          </span>
        ) : (
          <span className="certificate-select__chosen">{round.signers[me]?.name}</span>
        )}
      </Combobox>
    </div>
  );
}
