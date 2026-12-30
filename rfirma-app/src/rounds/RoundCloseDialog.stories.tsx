//! Las historias de la pregunta al cerrar mientras se firma un documento compartido.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";
import { RoundCloseDialog } from "./RoundCloseDialog";

const meta = {
  title: "Pantallas/Firma/Firma conjunta/Cerrar mientras se firma",
  component: RoundCloseDialog,
  parameters: {
    docs: {
      description: {
        component:
          "Al cerrar la pestaña o la ventana con el turno pedido o tomado: esperando se puede cancelar; después, solo cerrar al terminar.",
      },
    },
  },
  args: { step: "waitingForTurn", onClose: fn(), onKeepSigning: fn() },
} satisfies Meta<typeof RoundCloseDialog>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Waiting: Story = { name: "Preparando la firma" };

export const Sending: Story = { name: "Firmando o enviando", args: { step: "sending" } };
