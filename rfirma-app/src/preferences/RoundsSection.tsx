//! La sección «Firma conjunta» de Preferencias: la cuenta de Google de quien organiza y, plegado, su propio cliente de Google.

import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Admonition } from "../design-system/Admonition";
import { Badge } from "../design-system/Badge";
import { Button } from "../design-system/Button";
import { Dialog } from "../design-system/Dialog";
import { Icon } from "../design-system/icons";
import { Row } from "../design-system/Row";
import { ErrorNotice } from "../errors/ErrorNotice";
import { errorText } from "../errors/errorMessage";
import type { GoogleAccount, GoogleSession } from "../rounds/googleAccount";
import { isStillSharedByYou, type RememberedRound } from "../rounds/round";
import { Heading } from "./PreferencesSections";
import { type ClientChange, useGoogleSettings } from "./useGoogleSettings";

interface RoundsSectionProps {
  titleId: string;
  google: GoogleAccount;
  rounds: readonly RememberedRound[];
}

export function RoundsSection({ titleId, google, rounds }: RoundsSectionProps) {
  const { t } = useTranslation();
  const settings = useGoogleSettings(google);
  const [confirming, setConfirming] = useState<ClientChangeQuestion | null>(null);
  const ask = (change: ClientChange) => {
    const stillSharedCount = rounds.filter(isStillSharedByYou).length;
    const closesSession = settings.signedIn;
    if (closesSession || stillSharedCount > 0)
      setConfirming({ change, stillSharedCount, closesSession });
    else void settings.changeClient(change);
  };

  return (
    <>
      <Heading
        label="rounds"
        headingId={`${titleId}-heading-rounds`}
        action={<Badge>{t("rounds.experimental")}</Badge>}
      />
      <Account
        session={settings.session}
        email={settings.email}
        usable={settings.usable}
        waiting={settings.waiting}
        onSignIn={() => void settings.signIn()}
        onCancel={settings.cancelSignIn}
        onSignOut={() => void settings.signOut()}
      />
      {settings.session === "signedInUntilExit" && (
        <span className="rf-hint">{t("preferences.rounds.untilExit")}</span>
      )}
      {settings.failure && (
        <ErrorNotice
          situation={settings.failure.situation}
          technicalDetail={settings.failure.detail}
        />
      )}
      <hr className="rf-divider" />
      <OwnClient
        client={settings.client}
        unfolded={settings.unfolded}
        onToggle={settings.toggle}
        rejection={settings.rejection}
        onAsk={ask}
      />
      {confirming !== null && (
        <ClientChangeDialog
          {...confirming}
          onCancel={() => setConfirming(null)}
          onConfirm={() => {
            setConfirming(null);
            void settings.changeClient(confirming.change);
          }}
        />
      )}
    </>
  );
}

/** Lo que se pregunta, tal como estaba todo al pedir el cambio. */
interface ClientChangeQuestion {
  change: ClientChange;
  stillSharedCount: number;
  closesSession: boolean;
}

interface ClientChangeDialogProps extends ClientChangeQuestion {
  onCancel: () => void;
  onConfirm: () => void;
}

function ClientChangeDialog({
  change,
  stillSharedCount,
  closesSession,
  onCancel,
  onConfirm,
}: ClientChangeDialogProps) {
  const { t } = useTranslation();
  const accept = useRef<HTMLButtonElement>(null);
  const losesRounds = stillSharedCount > 0;
  const title = losesRounds
    ? t("preferences.rounds.changeClient")
    : t("preferences.rounds.closesSession");
  return (
    <Dialog label={title} className="preferences__confirm" onClose={onCancel} primary={accept}>
      <span className="rf-title">{title}</span>
      {losesRounds && (
        <span className="rf-body">
          {t("preferences.rounds.stillShared", { count: stillSharedCount })}
        </span>
      )}
      {losesRounds && closesSession && (
        <span className="rf-body">{t("preferences.rounds.alsoClosesSession")}</span>
      )}
      <Row className="preferences__confirm-actions">
        <Button variant="ghost" onClick={onCancel}>
          {t("actions.cancel")}
        </Button>
        <Button variant="primary" ref={accept} onClick={onConfirm}>
          {change === "choose" ? t("preferences.rounds.chooseFile") : t("actions.remove")}
        </Button>
      </Row>
    </Dialog>
  );
}

interface AccountProps {
  session: GoogleSession | null;
  email: string | null;
  usable: boolean;
  waiting: boolean;
  onSignIn: () => void;
  onCancel: () => void;
  onSignOut: () => void;
}

function Account({ session, email, usable, waiting, onSignIn, onCancel, onSignOut }: AccountProps) {
  const { t } = useTranslation();
  const signedIn = session === "signedIn" || session === "signedInUntilExit";
  const status = () => {
    if (session === null) return null;
    if (waiting) return t("rounds.signInToGoogle");
    if (signedIn) return email ?? t("preferences.rounds.signedIn");
    return usable ? t("preferences.rounds.signedOut") : t("preferences.rounds.needsOwnClient");
  };
  const button = () => {
    if (waiting) {
      return (
        <Button variant="secondary" onClick={onCancel}>
          {t("actions.cancel")}
        </Button>
      );
    }
    if (signedIn) {
      return (
        <Button variant="secondary" onClick={onSignOut}>
          {t("preferences.rounds.signOut")}
        </Button>
      );
    }
    return (
      <Button variant="secondary" disabled={session === null || !usable} onClick={onSignIn}>
        {t("preferences.rounds.signIn")}
      </Button>
    );
  };
  return (
    <div className="preferences__account">
      <div className="preferences__account-text">
        <span className="rf-prose preferences__account-title">
          {t("preferences.rounds.account")}
        </span>
        <span className="rf-body rf-text-muted" role="status">
          {status()}
        </span>
      </div>
      {button()}
    </div>
  );
}

interface OwnClientProps {
  client: string | null;
  unfolded: boolean;
  onToggle: () => void;
  /** La situación por la que no se ha admitido el fichero elegido. */
  rejection: string | null;
  onAsk: (change: ClientChange) => void;
}

function OwnClient({ client, unfolded, onToggle, rejection, onAsk }: OwnClientProps) {
  const { t } = useTranslation();
  return (
    <>
      <Button
        variant="ghost"
        className="preferences__unfold"
        aria-expanded={unfolded}
        onClick={onToggle}
      >
        <Icon name={unfolded ? "expanded" : "collapsed"} />
        {t("preferences.rounds.ownClient")}
      </Button>
      {unfolded && (
        <div className="preferences__client">
          {client === null ? (
            <>
              <span className="rf-body rf-text-muted">{t("preferences.rounds.clientFile")}</span>
              <Button
                variant="secondary"
                className="preferences__choose-client"
                onClick={() => onAsk("choose")}
              >
                {t("preferences.rounds.chooseFile")}
              </Button>
            </>
          ) : (
            <Row gap="xs" className="preferences__client-in-use">
              <span className="preferences__client-text">
                <span className="rf-caption rf-text-muted">{t("preferences.rounds.inUse")}</span>
                <span className="rf-body">{client}</span>
              </span>
              <Button variant="ghost" onClick={() => onAsk("choose")}>
                {t("preferences.rounds.change")}
              </Button>
              <Button variant="ghost" onClick={() => onAsk("remove")}>
                {t("actions.remove")}
              </Button>
            </Row>
          )}
          {rejection !== null && <Admonition tone="error" title={errorText(rejection, t).title} />}
        </div>
      )}
    </>
  );
}
