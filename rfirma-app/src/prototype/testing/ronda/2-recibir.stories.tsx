//! PROTOTIPO desechable: las historias de quien recibe un enlace y firma.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { Desk } from "./desk";
import {
  ANA_RUIZ,
  BUSY_ROUND,
  CONCHI,
  FULL_ROUND,
  HALF_ROUND,
  LINK,
  NICKNAME_ROUND,
  signedAt,
  withState,
} from "./model";

const meta = {
  title: "Prototipos/Firma conjunta/2 · Te llega un enlace",
  component: Desk,
  parameters: {
    layout: "centered",
    a11y: { config: { rules: [{ id: "aria-required-children", enabled: false }] } },
  },
  args: { owner: ANA_RUIZ },
} satisfies Meta<typeof Desk>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Start: Story = { name: "1 · Abres rFirma (empieza aquí)" };
export const Link: Story = { name: "2 · Pegas el mensaje", args: { link: {} } };
export const Document: Story = {
  name: "3 · Ves el documento",
  args: { docs: [{ round: HALF_ROUND, me: null, organizes: false }] },
};
export const Turn: Story = {
  name: "4 · Esperas turno",
  args: {
    docs: [{ round: HALF_ROUND, me: null, organizes: false }],
    phase: { kind: "turn", seconds: 18 },
  },
};
export const Pin: Story = {
  name: "5 · Pones el PIN",
  args: { docs: [{ round: HALF_ROUND, me: null, organizes: false }], phase: { kind: "pin" } },
};
export const Sending: Story = {
  name: "6 · Se envía la firma",
  args: {
    docs: [{ round: HALF_ROUND, me: null, organizes: false }],
    phase: { kind: "publishing", seconds: 12 },
  },
};
export const Signed: Story = {
  name: "7 · Has firmado, faltan otros",
  args: {
    docs: [
      {
        round: withState(HALF_ROUND, ANA_RUIZ.id, signedAt("11:20")),
        me: ANA_RUIZ.id,
        organizes: false,
      },
    ],
  },
};
export const Later: Story = {
  name: "8 · Vuelves otro día: está en «Firmas conjuntas»",
  args: { docs: [{ round: FULL_ROUND, me: ANA_RUIZ.id, organizes: false }], open: [] },
};
export const Complete: Story = {
  name: "9 · Han firmado todos",
  args: { docs: [{ round: FULL_ROUND, me: ANA_RUIZ.id, organizes: false }] },
};
export const Unknown: Story = {
  name: "Tu certificado no coincide con ningún nombre",
  args: { owner: CONCHI, docs: [{ round: NICKNAME_ROUND, me: null, organizes: false }] },
};
export const Cut: Story = {
  name: "Problema · el enlace está cortado",
  args: { link: { text: LINK.slice(0, 52), state: "incomplete" } },
};
export const NoLink: Story = {
  name: "Problema · lo pegado no lleva enlace",
  args: { link: { text: "¿Has podido firmar ya?", state: "none" } },
};
export const Gone: Story = {
  name: "Problema · el enlace ya no funciona",
  args: { link: { text: LINK, state: "gone" } },
};
export const OfflineLink: Story = {
  name: "Problema · sin conexión al abrir",
  args: { link: { text: LINK, state: "offline" } },
};
export const Busy: Story = {
  name: "Problema · otra persona está firmando",
  args: {
    docs: [{ round: BUSY_ROUND, me: null, organizes: false }],
    phase: { kind: "busy", seconds: 600 },
  },
};
export const NotCounted: Story = {
  name: "Problema · hay que volver a firmar",
  args: {
    docs: [{ round: HALF_ROUND, me: null, organizes: false }],
    phase: { kind: "notCounted", who: "Luis Peña" },
  },
};
export const OfflineTurn: Story = {
  name: "Problema · sin conexión al firmar",
  args: {
    docs: [{ round: HALF_ROUND, me: null, organizes: false }],
    phase: { kind: "offlineTurn" },
  },
};
export const OfflineSending: Story = {
  name: "Problema · sin conexión al enviar la firma",
  args: {
    docs: [{ round: HALF_ROUND, me: null, organizes: false }],
    phase: { kind: "offlinePublishing" },
  },
};
export const Stopped: Story = {
  name: "Problema · han dejado de compartirlo",
  args: { docs: [{ round: { ...HALF_ROUND, life: "cancelled" }, me: null, organizes: false }] },
};
export const Expired: Story = {
  name: "Problema · ha caducado",
  args: { docs: [{ round: { ...HALF_ROUND, life: "expired" }, me: null, organizes: false }] },
};
