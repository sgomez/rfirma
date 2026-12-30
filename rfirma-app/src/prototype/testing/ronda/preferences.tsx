//! PROTOTIPO desechable: la sección «Firma conjunta» de Preferencias, con la sesión de Google y el cliente propio plegado.

import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { fn } from "storybook/test";
import { Admonition } from "../../../design-system/Admonition";
import { Button } from "../../../design-system/Button";
import { Dialog } from "../../../design-system/Dialog";
import { Icon } from "../../../design-system/icons";
import "../../../preferences/PreferencesView.css";
import { Experimental, muted, RoundWindow } from "./pieces";

export interface RoundPreferencesProps {
  signedIn?: boolean;
  /** El identificador del cliente propio, si lo hay. */
  ownClient?: string | null;
  /** Una compilación sin cliente de rFirma solo crea rondas con el propio. */
  builtInClient?: boolean;
  /** Lo que se acaba de elegir no vale. */
  rejected?: boolean;
  /** No hay llavero: la sesión dura lo que dura rFirma. */
  withoutKeyring?: boolean;
  unfolded?: boolean;
}

const CLIENT = "000000000000-ejemplo.apps.googleusercontent.com";
type Confirming = "add" | "remove" | null;

export function RoundPreferences({
  signedIn: initiallySignedIn = false,
  ownClient: initialClient = null,
  builtInClient = true,
  rejected: initiallyRejected = false,
  withoutKeyring = false,
  unfolded: initiallyUnfolded,
}: RoundPreferencesProps) {
  const { t } = useTranslation();
  const [signedIn, setSignedIn] = useState(initiallySignedIn);
  const [client, setClient] = useState(initialClient);
  const [rejected, setRejected] = useState(initiallyRejected);
  const [unfolded, setUnfolded] = useState(
    initiallyUnfolded ?? (initialClient !== null || !builtInClient || initiallyRejected),
  );
  const [confirming, setConfirming] = useState<Confirming>(null);
  const accept = useRef<HTMLButtonElement>(null);
  const usable = builtInClient || client !== null;

  const apply = (change: Confirming) => {
    setConfirming(null);
    setSignedIn(false);
    setRejected(false);
    setClient(change === "add" ? CLIENT : null);
  };
  const ask = (change: Confirming) => (signedIn ? setConfirming(change) : apply(change));

  const sections = [
    t("preferences.sections.general"),
    t("preferences.sections.signing"),
    t("preferences.sections.certificates"),
    "Firma conjunta",
    t("preferences.sections.appearance"),
  ];

  return (
    <RoundWindow
      view={
        <section className="preferences" aria-label={t("preferences.title")}>
          <nav className="preferences__index" aria-label={t("preferences.sections.label")}>
            <p className="rf-title">{t("preferences.title")}</p>
            <div className="preferences__tablist" role="tablist" aria-orientation="vertical">
              {sections.map((section) => {
                const current = section === "Firma conjunta";
                return (
                  <Button
                    key={section}
                    role="tab"
                    aria-selected={current}
                    tabIndex={current ? 0 : -1}
                    className={
                      current
                        ? "preferences__section preferences__section--current"
                        : `preferences__section ${muted}`
                    }
                  >
                    {section}
                  </Button>
                );
              })}
            </div>
          </nav>
          <div className="preferences__content" role="tabpanel" aria-label="Firma conjunta">
            <div className="preferences__column">
              <div className="preferences__section-body">
                <div className="rf-row preferences__heading-row">
                  <p className="rf-label preferences__heading">Firma conjunta</p>
                  <Experimental />
                </div>
                <hr className="rf-divider" />

                <div className="ronda-between">
                  <div className="ronda-block">
                    <span className="rf-prose" style={{ fontWeight: 700 }}>
                      Cuenta de Google
                    </span>
                    <span className={`rf-body ${muted}`}>
                      {signedIn
                        ? "marta@example.com"
                        : usable
                          ? "Sin iniciar sesión"
                          : "Esta versión necesita un cliente propio."}
                    </span>
                  </div>
                  {signedIn ? (
                    <Button variant="secondary" onClick={() => setSignedIn(false)}>
                      Cerrar sesión
                    </Button>
                  ) : (
                    <Button
                      variant="secondary"
                      disabled={!usable}
                      onClick={() => setSignedIn(true)}
                    >
                      Iniciar sesión…
                    </Button>
                  )}
                </div>
                {signedIn && withoutKeyring && (
                  <span className="rf-hint">La sesión se cerrará al salir de rFirma.</span>
                )}

                <hr className="rf-divider" />
                <div>
                  <Button
                    variant="ghost"
                    aria-expanded={unfolded}
                    onClick={() => setUnfolded(!unfolded)}
                  >
                    <Icon name={unfolded ? "expanded" : "collapsed"} />
                    Usar mi propio cliente de Google
                  </Button>
                </div>
                {unfolded && (
                  <div className="ronda-block ronda-block--loose ronda-indent">
                    {client === null ? (
                      <>
                        <span className={`rf-body ${muted}`}>
                          El JSON de un cliente de «aplicación de escritorio».
                        </span>
                        <div>
                          <Button variant="secondary" onClick={() => ask("add")}>
                            Elegir fichero…
                          </Button>
                        </div>
                      </>
                    ) : (
                      <div className="ronda-as">
                        <span className="ronda-person__text">
                          <span className={`rf-caption ${muted}`}>Cliente en uso</span>
                          <span className="rf-body">{client}</span>
                        </span>
                        <Button variant="ghost" onClick={() => ask("add")}>
                          Cambiar…
                        </Button>
                        <Button variant="ghost" onClick={() => ask("remove")}>
                          Quitar
                        </Button>
                      </div>
                    )}
                    {rejected && (
                      <Admonition
                        tone="error"
                        title="El fichero no es de una «aplicación de escritorio»"
                      />
                    )}
                  </div>
                )}
              </div>
            </div>
          </div>
          <div className="preferences__footer">
            <Button variant="primary" onClick={fn()}>
              {t("actions.close")}
            </Button>
          </div>
        </section>
      }
    >
      {confirming !== null && (
        <Dialog
          label="Se cerrará la sesión de Google"
          className="ronda-dialog ronda-dialog--narrow"
          onClose={() => setConfirming(null)}
          primary={accept}
        >
          <span className="rf-title">Se cerrará la sesión de Google</span>
          <div className="ronda-dialog__actions">
            <Button variant="ghost" onClick={() => setConfirming(null)}>
              Cancelar
            </Button>
            <Button variant="primary" ref={accept} onClick={() => apply(confirming)}>
              {confirming === "add" ? "Elegir fichero…" : "Quitar"}
            </Button>
          </div>
        </Dialog>
      )}
    </RoundWindow>
  );
}
