//! La columna izquierda de una firma conjunta que se inicia: primero los nombres y, creado el enlace, cómo va y el mensaje.

import { namesIn } from "./names";
import { RoundDraftColumn } from "./RoundDraftColumn";
import { RoundDraftFoot } from "./RoundDraftFoot";
import { RoundSharedColumn } from "./RoundSharedColumn";
import { MAX_SIGNERS } from "./round";
import type { StartedRound, StartingRound } from "./useStartingRound";

interface StartingRoundColumnProps {
  round: StartedRound;
  actions: StartingRound;
  now: Date;
  onOpenPreferences: () => void;
  onOpenHelp: () => void;
}

export function StartingRoundColumn({
  round: { source, fields, stage, copied, mailNotOpened },
  actions,
  now,
  onOpenPreferences,
  onOpenHelp,
}: StartingRoundColumnProps) {
  const { organizer, signedAt } = source;
  const guests = namesIn(fields);
  const mostGuests = organizer === null ? MAX_SIGNERS : MAX_SIGNERS - 1;
  if (stage.kind === "created")
    return (
      <RoundSharedColumn
        organizer={organizer}
        signedAt={signedAt}
        guests={guests}
        expiresAt={stage.round.expiresAt}
        freshness={{
          freshness: stage.freshness,
          now,
          onUpdate: () => void actions.updateCreated(),
        }}
        copied={copied}
        mailNotOpened={mailNotOpened}
        onCopy={() => void actions.copyMessage()}
        onMail={() => void actions.mailMessage()}
      />
    );
  return (
    <RoundDraftColumn
      organizer={organizer}
      signedAt={signedAt}
      fields={fields}
      locked={stage.kind !== "writing"}
      onChange={actions.write}
    >
      <RoundDraftFoot
        stage={stage}
        ready={guests.length > 0 && guests.length <= mostGuests && !actions.creating}
        onCreate={actions.create}
        onBack={actions.backToNames}
        onCancel={actions.leave}
        onOpenPreferences={onOpenPreferences}
        onOpenHelp={onOpenHelp}
        largest={source.largest}
      />
    </RoundDraftColumn>
  );
}
