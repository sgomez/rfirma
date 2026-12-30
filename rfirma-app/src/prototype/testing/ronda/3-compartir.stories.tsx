//! PROTOTIPO desechable: las historias de quien comparte el documento y sigue las firmas.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { Desk } from "./desk";
import { CROWDED_ROUND, FULL_ROUND, HALF_ROUND, KNOWN, MARTA, NEW_ROUND } from "./model";

const meta = {
  title: "Prototipos/Firma conjunta/3 · Lo compartes tú",
  component: Desk,
  parameters: {
    layout: "centered",
    a11y: { config: { rules: [{ id: "aria-required-children", enabled: false }] } },
  },
  args: { owner: MARTA, docs: [{ round: NEW_ROUND, me: MARTA.id, organizes: true }] },
} satisfies Meta<typeof Desk>;

export default meta;
type Story = StoryObj<typeof meta>;

export const JustShared: Story = { name: "1 · Has firmado y mandas el enlace" };
export const Waiting: Story = {
  name: "2 · Van firmando",
  args: { docs: [{ round: HALF_ROUND, me: MARTA.id, organizes: true }] },
};
export const Complete: Story = {
  name: "3 · Han firmado todos",
  args: { docs: [{ round: FULL_ROUND, me: MARTA.id, organizes: true }] },
};
export const Saved: Story = {
  name: "4 · Guardado",
  args: { docs: [{ round: FULL_ROUND, me: MARTA.id, organizes: true }], saved: true },
};
export const Stopping: Story = {
  name: "Dejar de compartir",
  args: { docs: [{ round: HALF_ROUND, me: MARTA.id, organizes: true }], stopping: true },
};
export const Expired: Story = {
  name: "Ha caducado",
  args: { docs: [{ round: { ...HALF_ROUND, life: "expired" }, me: MARTA.id, organizes: true }] },
};
export const Crowded: Story = {
  name: "Con diez personas",
  args: { docs: [{ round: CROWDED_ROUND, me: MARTA.id, organizes: true }] },
};
export const TwoTabs: Story = {
  name: "Dos documentos: el tuyo y uno que te mandan",
  args: { docs: KNOWN.slice(0, 2), open: ["contrato", "acta"] },
};
