//! PROTOTIPO desechable: la firma conjunta de principio a fin, cambiando de equipo.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { Computers } from "./computers";

const meta = {
  title: "Prototipos/Firma conjunta/0 · De principio a fin",
  component: Computers,
  parameters: {
    layout: "centered",
    a11y: { config: { rules: [{ id: "aria-required-children", enabled: false }] } },
  },
} satisfies Meta<typeof Computers>;

export default meta;

export const Computer: StoryObj<typeof meta> = { name: "Con el equipo de cada persona" };
