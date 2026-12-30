//! PROTOTIPO desechable: las historias de quien firma un PDF suyo y quiere que lo firmen más personas.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { Desk } from "./desk";
import { MARTA, NEW_ROUND } from "./model";
import { SIGNED, UNSIGNED } from "./own";

const meta = {
  title: "Prototipos/Firma conjunta/1 · Iniciar una firma conjunta",
  component: Desk,
  parameters: {
    layout: "centered",
    a11y: { config: { rules: [{ id: "aria-required-children", enabled: false }] } },
  },
  args: { owner: MARTA, own: SIGNED },
} satisfies Meta<typeof Desk>;

export default meta;
type Story = StoryObj<typeof meta>;

const names = ["Ana Ruiz", "Ana Ferrer", "Luis Peña"];

export const Start: Story = {
  name: "1 · Firmas tu PDF (empieza aquí)",
  args: { own: UNSIGNED },
};
export const JustSigned: Story = {
  name: "2 · Ya has firmado: sale «Iniciar firma conjunta…»",
  args: { ownProps: { justSigned: true } },
};
export const Names: Story = {
  name: "3 · Dices quién más firma",
  args: { ownProps: { draft: {} } },
};
export const Filled: Story = {
  name: "4 · Con los nombres puestos",
  args: { ownProps: { draft: { names } } },
};
export const Google: Story = {
  name: "5 · La primera vez, entras en Google",
  args: { ownProps: { draft: { names, sending: "google" } } },
};
export const Creating: Story = {
  name: "6 · Se crea el enlace",
  args: { ownProps: { draft: { names, sending: "creating" } } },
};
export const Created: Story = {
  name: "7 · Enlace creado",
  args: { own: null, docs: [{ round: NEW_ROUND, me: MARTA.id, organizes: true }], created: true },
};
export const Reopened: Story = { name: "Otro día: abres el PDF que ya firmaste" };
export const Closed: Story = {
  name: "El PDF no admite más firmas",
  args: { ownProps: { closed: true } },
};
export const Failed: Story = {
  name: "Problema · sin conexión",
  args: { ownProps: { draft: { names, sending: "failed" } } },
};
export const NotShareable: Story = {
  name: "Problema · la cuenta no deja compartir",
  args: { ownProps: { draft: { names, sending: "notShareable" } } },
};
