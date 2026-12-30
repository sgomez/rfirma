//! PROTOTIPO desechable: dónde se encuentran las firmas conjuntas, en el menú «Abrir» y en la ventana sin nada abierto.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { KNOWN } from "../ronda/model";
import { Places } from "./window";

const meta = {
  title: "Prototipos/Firma conjunta/5 · Encuentras las que tienes en marcha",
  component: Places,
  parameters: {
    layout: "centered",
    a11y: { config: { rules: [{ id: "aria-required-children", enabled: false }] } },
  },
  args: { docs: KNOWN.slice(0, 3) },
} satisfies Meta<typeof Places>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Afternoon: Story = {
  name: "1 · Vuelves por la tarde",
  args: { news: ["contrato"] },
};
export const Listing: Story = {
  name: "2 · Miras cómo van",
  args: { news: ["contrato"], open: ["own"] },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Más formas de abrir" }));
  },
};
export const Closing: Story = {
  name: "3 · Con uno abierto: cierra la pestaña y búscalo",
  args: { open: ["contrato"] },
};
export const Meanwhile: Story = {
  name: "4 · Alguien firma mientras haces otra cosa",
  args: {
    open: ["own"],
    news: ["contrato"],
    toast: { id: "contrato", text: "Luis Peña ha firmado Contrato de arrendamiento.pdf" },
  },
};
export const Bare: Story = {
  name: "5 · Sin bienvenida ni recientes",
  args: { bare: true, news: ["contrato"] },
};
export const Every: Story = {
  name: "6 · Todos los estados",
  args: { docs: KNOWN },
};
export const Unused: Story = {
  name: "7 · Si nunca usas la firma conjunta",
  args: { docs: [] },
};
