import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { RememberedRound } from "./rounds/round";
import {
  CONTRACT,
  center,
  luisSigns,
  MINUTES,
  SIGNED,
  sharedOf,
  startListing as start,
  tab,
} from "./rounds/testing/listing";
import { aRememberedRound } from "./rounds/testing/remembered";
import { openPdf } from "./testing/harness";

describe("when a joint signing gets its last signature", () => {
  const LEASE = aRememberedRound("Contrato.pdf", { missing: 1 });
  const complete = (round: RememberedRound): RememberedRound => ({
    ...round,
    status: "signedByAll",
    missing: 0,
    news: true,
  });
  const completedOf = ({ id, documentName }: RememberedRound) => ({ id, documentName });
  const textOf = (name: string) => `Ya han firmado todos ${name}. Guarda tu copia.`;
  const DONE = textOf("Contrato.pdf");

  it("tells it to a guest, and «Ver» takes to the document with the PDF to save", async () => {
    const { user, change, openAgain } = start([LEASE]);
    await openPdf(user);
    await tab("otro.pdf");
    await change([complete(LEASE)], [], [completedOf(LEASE)]);
    expect(await screen.findByRole("status")).toHaveTextContent(DONE);
    const round = sharedOf(LEASE);
    openAgain.mockResolvedValue({
      ...round,
      signers: round.signers.map((signer) => ({ ...signer, state: "signed" })),
    });

    await user.click(screen.getByRole("button", { name: "Ver" }));

    await tab("Contrato.pdf");
    expect(await screen.findByRole("button", { name: "Guardar PDF firmado…" })).toBeInTheDocument();
    expect(screen.queryByText(DONE)).not.toBeInTheDocument();
  });

  it("says nothing of the one in front", async () => {
    const { user, change } = start([LEASE, MINUTES]);
    await user.click(within(await center()).getByRole("button", { name: /^Contrato/ }));
    await tab("Contrato.pdf");

    await change(
      [complete(LEASE), complete(MINUTES)],
      [],
      [completedOf(LEASE), completedOf(MINUTES)],
    );

    expect(await screen.findByText(textOf("Acta.pdf"))).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Descartar" }));
    expect(screen.queryByText(DONE)).not.toBeInTheDocument();
  });

  it("takes the place of who had signed that one, and not of who signed others", async () => {
    const minutes = { ...MINUTES, yours: true };
    const { user, change } = start([CONTRACT, minutes]);
    await center();
    await change(
      [CONTRACT, minutes],
      [luisSigns, { id: minutes.id, documentName: "Acta.pdf", name: "Ana Ruiz" }],
    );
    expect(await screen.findByText(SIGNED)).toBeInTheDocument();

    await change([complete(CONTRACT), minutes], [], [completedOf(CONTRACT)]);

    expect(await screen.findByText("Ana Ruiz ha firmado Acta.pdf")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Descartar" }));
    expect(screen.getByText(DONE)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Descartar" }));
    expect(screen.queryByText(/ha firmado|han firmado/)).not.toBeInTheDocument();
  });

  it("tells two of them, one after the other", async () => {
    const { user, change } = start([LEASE, MINUTES]);
    await center();
    await change(
      [complete(LEASE), complete(MINUTES)],
      [],
      [completedOf(LEASE), completedOf(MINUTES)],
    );
    expect(await screen.findByText(DONE)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Descartar" }));

    expect(screen.getByText(textOf("Acta.pdf"))).toBeInTheDocument();
  });

  it("stops telling it once it is removed from the list", async () => {
    const { user, change } = start([LEASE]);
    await center();
    await change([complete(LEASE)], [], [completedOf(LEASE)]);
    expect(await screen.findByText(DONE)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Quitar Contrato.pdf de la lista" }));

    await waitFor(() => expect(screen.queryByText(DONE)).not.toBeInTheDocument());
  });

  it.each([
    ["who signed", CONTRACT, [luisSigns], [], SIGNED],
    ["that it is complete", LEASE, [], [completedOf(LEASE)], DONE],
  ])("stops telling %s once it is no longer shared", async (_, round, signed, completed, text) => {
    const { change } = start([round]);
    await center();
    await change([round], signed, completed);
    expect(await screen.findByText(text)).toBeInTheDocument();

    await change([{ ...round, status: "noLongerShared" }]);

    await waitFor(() => expect(screen.queryByText(text)).not.toBeInTheDocument());
  });
});
