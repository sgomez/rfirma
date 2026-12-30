//! PROTOTIPO desechable: la aplicación al estilo de VS Code, con un icono y un listado por tipo de firma.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { KNOWN } from "../ronda/model";
import { Workbench } from "./workbench";

const meta = {
  title: "Prototipos/Dónde se ven las firmas conjuntas/B · Estilo VS Code",
  component: Workbench,
  parameters: {
    layout: "centered",
    a11y: { config: { rules: [{ id: "aria-required-children", enabled: false }] } },
  },
  args: { docs: KNOWN.slice(0, 3) },
} satisfies Meta<typeof Workbench>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Afternoon: Story = {
  name: "1 · Vuelves por la tarde",
  args: { listing: "joint", news: ["contrato"] },
};
export const SigningOne: Story = { name: "2 · Firmas un PDF suelto", args: { open: ["own"] } };
export const BatchReview: Story = {
  name: "3 · En lote: revisas la carpeta",
  args: { open: ["batch"] },
};
export const BatchSigning: Story = {
  name: "4 · En lote: se están firmando",
  args: { open: ["batch"], batch: "signing" },
};
export const BatchResult: Story = {
  name: "5 · En lote: el resultado",
  args: { open: ["batch"], batch: "result" },
};
export const JointListing: Story = {
  name: "6 · El listado de conjuntas, con varias pestañas",
  args: { open: ["contrato", "acta", "own"], listing: "joint" },
};
export const JointDocument: Story = {
  name: "7 · Una conjunta: quién ha firmado",
  args: { open: ["contrato", "acta", "own"] },
};
export const Meanwhile: Story = {
  name: "8 · Alguien firma mientras haces otra cosa",
  args: { open: ["batch", "own"], news: ["contrato"] },
};
export const Unused: Story = { name: "9 · Abres rFirma sin firmas conjuntas", args: { docs: [] } };
