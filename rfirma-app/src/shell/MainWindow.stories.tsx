//! Las historias de la ventana principal: sin documentos, con la franja de versión nueva, con el aviso, con la barra de título nativa y con los slots en caja gris.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";
import { DocumentTabs } from "../documents/DocumentTabs";
import { storyRecents } from "../documents/testing/fixtures";
import { NewVersionStrip } from "../updates/NewVersionStrip";
import { DocumentViewer } from "../viewer/DocumentViewer";
import { MainWindow } from "./MainWindow";

const noTabs = (
  <DocumentTabs
    tabs={[]}
    activeId={null}
    recents={storyRecents}
    onActivate={fn()}
    onClose={fn()}
    onOpen={fn()}
    onSelectRecent={fn()}
    onClearRecents={fn()}
  />
);

const emptyViewer = <DocumentViewer pdf={null} placement={null} onOpen={fn()} />;

const meta = {
  title: "Pantallas/Ventana principal/MainWindow",
  component: MainWindow,
  parameters: {
    docs: {
      description: {
        component: [
          "El marco de la ventana principal: la cabecera, el hueco de la franja de notificación y, debajo, el visor y el panel.",
          "Úsalo para componer cualquier situación de la ventana principal: todas son combinaciones del contenido de sus regiones, no pantallas distintas.",
          "No ocultes el panel con CSS: pásale `null`. No añadas navegación ni pantallas: el recorrido entero ocurre aquí.",
        ].join("\n\n"),
      },
    },
    layout: "centered",
  },
  decorators: [
    (Story) => (
      <div
        style={{
          width: 800,
          height: 640,
          position: "relative",
          transform: "translateZ(0)",
          overflow: "hidden",
          border: "1px solid var(--rf-border-subtle)",
          borderRadius: "var(--rf-radius-lg)",
          boxShadow: "var(--rf-shadow-elevated)",
        }}
      >
        <Story />
      </div>
    ),
  ],
  args: {
    menuAnchor: "header",
    onOpenPreferences: fn(),
    onOpenAbout: fn(),
    onOpenStatus: fn(),
    onOpenHelp: fn(),
    tabs: noTabs,
    viewer: emptyViewer,
    panel: null,
  },
} satisfies Meta<typeof MainWindow>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Empty: Story = {};

export const WithAttention: Story = { args: { hasAttention: true } };

export const NewVersionInstallable: Story = {
  args: {
    notification: (
      <NewVersionStrip
        newVersion={{ version: "0.4.1", installable: true }}
        onOpen={fn()}
        onDismiss={fn()}
      />
    ),
  },
};

export const NewVersionNotInstallable: Story = {
  args: {
    notification: (
      <NewVersionStrip
        newVersion={{ version: "0.4.1", installable: false }}
        onOpen={fn()}
        onDismiss={fn()}
      />
    ),
  },
};

export const NativeTitlebar: Story = { args: { menuAnchor: "titlebar" } };

const greyBox = (label: string) => (
  <div
    style={{
      height: "100%",
      display: "grid",
      placeItems: "center",
      background: "var(--rf-bg)",
      color: "var(--rf-text-muted)",
      border: "1px dashed var(--rf-border-subtle)",
    }}
  >
    {label}
  </div>
);

export const GreySlots: Story = {
  args: {
    tabs: greyBox("Pestañas"),
    viewer: greyBox("Visor"),
    panel: greyBox("Panel"),
  },
};
