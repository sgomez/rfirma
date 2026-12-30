import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { tauriWindowClosing } from "./tauriDesktop";

describe("the closing of the window over Tauri", () => {
  const asked = vi.fn();
  const wasDestroyed = () => asked.mock.calls.some(([command]) => command.endsWith("destroy"));

  beforeEach(() => {
    asked.mockReset();
    mockWindows("main");
    mockIPC((command) => asked(command), { shouldMockEvents: true });
  });
  afterEach(() => clearMocks());

  it.each([
    ["the first", [true, false]],
    ["the last", [false, true]],
  ])("does not destroy it when only %s of two listeners vetoes", async (_, answers) => {
    const closing = tauriWindowClosing();
    const vetoes = answers.map((answer) => vi.fn(() => answer));
    for (const veto of vetoes) closing.onRequested(veto);
    await vi.waitFor(async () => {
      await emit("tauri://close-requested");
      for (const veto of vetoes) expect(veto).toHaveBeenCalled();
    });

    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(wasDestroyed()).toBe(false);
  });

  it("destroys it when nobody vetoes, also after one has stopped listening", async () => {
    const closing = tauriWindowClosing();
    const stop = closing.onRequested(() => true);
    closing.onRequested(() => false);
    stop();

    await vi.waitFor(async () => {
      await emit("tauri://close-requested");
      expect(wasDestroyed()).toBe(true);
    });
  });
});
