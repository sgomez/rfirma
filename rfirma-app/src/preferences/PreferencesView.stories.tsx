//! Las historias de Preferencias: una por sección del índice y por variante de lo que enseña cada una.

import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn, userEvent, within } from "storybook/test";
import { type GoogleSession, inMemoryGoogleAccount, OWN_CLIENT } from "../rounds/googleAccount";
import { STORY_REMEMBERED } from "../rounds/testing/remembered";
import { inMemorySiteDefault, type SiteDefault } from "../signing/certificate";
import { PreferencesView } from "./PreferencesView";
import { anInstalledCertificate, defaults, IN_2020 } from "./testing/fixtures";

const aSiteDefault = (saved?: SiteDefault) => ({
  store: inMemorySiteDefault(saved),
  listing: { kind: "listed" as const, certificates: [anInstalledCertificate()] },
});

const meta = {
  title: "Pantallas/Preferencias",
  component: PreferencesView,
  parameters: { layout: "centered" },
  decorators: [
    (Story) => (
      <div
        style={{
          width: 800,
          height: 640,
          display: "flex",
          flexDirection: "column",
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
    preferences: defaults,
    installedCertificates: [],
    siteDefault: aSiteDefault(),
    onChooseDestination: fn(async () => {}),
    onChange: fn(async () => {}),
    onForgetActivity: fn(async () => {}),
    onInstallCertificate: fn(async () => true),
    onRemoveCertificate: fn(async () => {}),
    onEmptyStore: fn(async () => {}),
    googleAccount: inMemoryGoogleAccount(),
    rounds: [],
    onClose: fn(),
  },
} satisfies Meta<typeof PreferencesView>;

export default meta;

type Story = StoryObj<typeof meta>;

export const General: Story = { name: "1 · General" };

export const GeneralWithActivityOff: Story = {
  name: "1 · General, sin recordar la actividad",
  args: { preferences: { ...defaults, rememberActivity: false, notifyNewVersion: false } },
};

export const SigningWithoutOriginalFolder: Story = {
  name: "2 · Firma, solo la carpeta",
  args: { initialSection: "signing" },
};

export const SigningNextToTheOriginal: Story = {
  name: "2 · Firma, junto al original",
  args: {
    initialSection: "signing",
    preferences: {
      ...defaults,
      offersOriginalFolder: true,
      destinationMode: "next_to_the_original",
    },
  },
};

export const SigningInTheDestinationFolder: Story = {
  name: "2 · Firma, en la carpeta de destino",
  args: {
    initialSection: "signing",
    preferences: {
      ...defaults,
      offersOriginalFolder: true,
      destinationMode: "in_the_destination_folder",
    },
  },
};

export const SigningAllowingSha1: Story = {
  name: "2 · Firma, con SHA-1 permitido",
  args: { initialSection: "signing", preferences: { ...defaults, allowSha1: true } },
};

export const SigningWithADefaultCertificate: Story = {
  name: "2 · Firma, con certificado por defecto",
  args: {
    initialSection: "signing",
    siteDefault: aSiteDefault({ kind: "found", certificate: anInstalledCertificate() }),
  },
};

export const SigningWithAnUnavailableDefaultCertificate: Story = {
  name: "2 · Firma, con certificado por defecto no disponible",
  args: { initialSection: "signing", siteDefault: aSiteDefault({ kind: "notFound" }) },
};

export const NoCertificates: Story = {
  name: "3 · Certificados, ninguno",
  args: { initialSection: "certificates" },
};

export const CertificatesInstalled: Story = {
  name: "3 · Certificados, instalados",
  args: {
    initialSection: "certificates",
    installedCertificates: [
      anInstalledCertificate(),
      anInstalledCertificate({
        id: "2a01",
        entityName: "Analytical Engines S.L.",
        capacity: "representative",
        organizationIdentifier: "VATES-B00000000",
      }),
      anInstalledCertificate({
        id: "2a02",
        holderName: "Charles Babbage",
        givenName: "Charles",
        surname: "Babbage",
        status: { kind: "expired", notAfter: IN_2020 },
      }),
    ],
  },
};

/** Pulsa el botón con ese nombre en cuanto aparece. */
async function press(canvasElement: HTMLElement, name: string) {
  await userEvent.click(await within(canvasElement).findByRole("button", { name }));
}

const rounds = (googleAccount = inMemoryGoogleAccount()): Story["args"] => ({
  initialSection: "rounds",
  googleAccount,
});

export const RoundsSignedOut: Story = { name: "4 · Firma conjunta, sin sesión", args: rounds() };

export const RoundsSignedIn: Story = {
  name: "4 · Firma conjunta, con sesión",
  args: rounds(inMemoryGoogleAccount("signedIn")),
};

export const RoundsWithoutKeyring: Story = {
  name: "4 · Firma conjunta, con sesión y sin llavero",
  args: rounds(inMemoryGoogleAccount("signedInUntilExit")),
};

export const RoundsOwnClientUnfolded: Story = {
  name: "4 · Firma conjunta, cliente propio desplegado",
  args: rounds(inMemoryGoogleAccount("signedIn")),
  play: async ({ canvasElement }) => press(canvasElement, "Usar mi propio cliente de Google"),
};

export const RoundsWithOwnClient: Story = {
  name: "4 · Firma conjunta, cliente propio puesto",
  args: rounds(inMemoryGoogleAccount("signedIn", {}, OWN_CLIENT)),
};

const askingToChangeClient = (session: GoogleSession): Partial<Story> => ({
  args: { ...rounds(inMemoryGoogleAccount(session, {}, OWN_CLIENT)), rounds: STORY_REMEMBERED },
  play: async ({ canvasElement }) => press(canvasElement, "Cambiar…"),
});

export const RoundsChangingClientSignedOut: Story = {
  name: "4 · Firma conjunta, cambiar de cliente con una sin dejar de compartir",
  ...askingToChangeClient("signedOut"),
};

export const RoundsChangingClientSignedIn: Story = {
  name: "4 · Firma conjunta, cambiar de cliente con una sin dejar de compartir y con sesión",
  ...askingToChangeClient("signedIn"),
};

export const RoundsClientRejected: Story = {
  name: "4 · Firma conjunta, fichero rechazado",
  args: rounds(
    inMemoryGoogleAccount("signedOut", {
      chooseOwnClient: () => Promise.reject({ situation: "googleClientNotDesktop", detail: "web" }),
    }),
  ),
  play: async ({ canvasElement }) => {
    await press(canvasElement, "Usar mi propio cliente de Google");
    await press(canvasElement, "Elegir fichero…");
  },
};

export const RoundsWithoutBuiltInClient: Story = {
  name: "4 · Firma conjunta, compilación sin cliente",
  args: rounds(inMemoryGoogleAccount("noClient")),
};

export const Appearance: Story = {
  name: "5 · Apariencia",
  args: { initialSection: "appearance" },
};
