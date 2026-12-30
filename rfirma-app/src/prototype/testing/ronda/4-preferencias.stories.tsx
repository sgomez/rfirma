//! PROTOTIPO desechable: las historias de la sección «Firma conjunta» de Preferencias.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { RoundPreferences } from "./preferences";

const CLIENT = "000000000000-ejemplo.apps.googleusercontent.com";

const meta = {
  title: "Prototipos/Firma conjunta/4 · Preferencias",
  component: RoundPreferences,
  parameters: {
    layout: "centered",
    a11y: { config: { rules: [{ id: "aria-required-children", enabled: false }] } },
  },
} satisfies Meta<typeof RoundPreferences>;

export default meta;
type Story = StoryObj<typeof meta>;

export const SignedOut: Story = { name: "Sin sesión" };
export const SignedIn: Story = { name: "Con sesión", args: { signedIn: true } };
export const WithoutKeyring: Story = {
  name: "Con sesión, sin llavero",
  args: { signedIn: true, withoutKeyring: true },
};
export const Unfolded: Story = {
  name: "Cliente propio, desplegado",
  args: { signedIn: true, unfolded: true },
};
export const OwnClient: Story = {
  name: "Cliente propio puesto",
  args: { signedIn: true, ownClient: CLIENT },
};
export const Rejected: Story = {
  name: "Cliente propio, fichero rechazado",
  args: { rejected: true },
};
export const WithoutBuiltInClient: Story = {
  name: "Compilación sin cliente de rFirma",
  args: { builtInClient: false },
};
