//! La columna izquierda de un documento recién compartido: cuántas firmas van, hasta cuándo, cada persona y, al pie, el mensaje.

import { type PersonInColumn, RoundColumn } from "./RoundColumn";
import { RoundFreshness, type RoundFreshnessProps } from "./RoundFreshness";
import { RoundShareFoot } from "./RoundShareFoot";

interface RoundSharedColumnProps {
  organizer: string;
  signedAt: Date | null;
  guests: readonly string[];
  /** Hasta cuándo se puede firmar, en segundos desde 1970. */
  expiresAt: number;
  freshness: RoundFreshnessProps;
  copied: boolean;
  mailNotOpened: boolean;
  onCopy: () => void;
  onMail: () => void;
}

export function RoundSharedColumn({
  organizer,
  signedAt,
  guests,
  expiresAt,
  freshness,
  copied,
  mailNotOpened,
  onCopy,
  onMail,
}: RoundSharedColumnProps) {
  const people: PersonInColumn[] = [
    { name: organizer, you: true, state: "signed", signedAt },
    ...guests.map((name) => ({ name, state: "pending" as const, signedAt: null })),
  ];
  return (
    <RoundColumn people={people} expiresAt={expiresAt} waiting={<RoundFreshness {...freshness} />}>
      <RoundShareFoot
        leads
        copied={copied}
        mailNotOpened={mailNotOpened}
        onCopy={onCopy}
        onMail={onMail}
      />
    </RoundColumn>
  );
}
