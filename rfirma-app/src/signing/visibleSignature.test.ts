import { describe, expect, it } from "vitest";
import {
  DEFAULT_VISIBLE_SIGNATURE,
  emptyBoxFor,
  type PhrasePart,
  rubricGapFor,
  type VisibleSignature,
  visibleSignatureFrom,
} from "./visibleSignature";

const complete: VisibleSignature = { ...DEFAULT_VISIBLE_SIGNATURE, enabled: true };

describe("visibleSignatureFrom", () => {
  it("starts off, with the model and rubric flag a previous session left", () => {
    expect(visibleSignatureFrom({ content: { model: "rubricOnly" }, withRubric: true })).toEqual({
      enabled: false,
      withRubric: true,
      content: { model: "rubricOnly" },
    });
  });

  it("falls back to Completa when a first run remembers nothing", () => {
    expect(visibleSignatureFrom({ content: null, withRubric: false })).toEqual(
      DEFAULT_VISIBLE_SIGNATURE,
    );
  });
});

describe("el hueco de la rúbrica", () => {
  it("puts the gap beside the text when the rubric is on but not loaded", () => {
    expect(rubricGapFor({ ...complete, withRubric: true }, false)).toBe("beside");
  });

  it("fills the box when the model is rubric only and nothing is loaded", () => {
    const rubricOnly: VisibleSignature = {
      ...complete,
      withRubric: true,
      content: { model: "rubricOnly" },
    };
    expect(rubricGapFor(rubricOnly, false)).toBe("fill");
  });

  it("draws no gap once the rubric is loaded", () => {
    expect(rubricGapFor({ ...complete, withRubric: true }, true)).toBeNull();
  });

  it("draws no gap when the rubric is off", () => {
    expect(rubricGapFor(complete, false)).toBeNull();
  });
});

describe("el recuadro vacío", () => {
  const custom = (phrase: PhrasePart[], withRubric = false): VisibleSignature => ({
    ...complete,
    withRubric,
    content: { model: "custom", phrase },
  });

  it("misses the rubric when the model is rubric only and nothing is loaded", () => {
    const rubricOnly: VisibleSignature = {
      ...complete,
      withRubric: true,
      content: { model: "rubricOnly" },
    };
    expect(emptyBoxFor(rubricOnly, false)).toBe("missingRubric");
    expect(emptyBoxFor(rubricOnly, true)).toBeNull();
  });

  it.each([
    ["no parts", []],
    ["only spaces", [{ text: " \u00a0" }]],
  ])("misses the phrase when it has %s", (_, phrase) => {
    expect(emptyBoxFor(custom(phrase), false)).toBe("missingPhrase");
    expect(emptyBoxFor(custom(phrase, true), false)).toBe("missingPhrase");
  });

  it("misses the phrase when the loaded rubric is switched off", () => {
    expect(emptyBoxFor(custom([]), true)).toBe("missingPhrase");
  });

  it("lets the phrase be empty beside a loaded rubric", () => {
    expect(emptyBoxFor(custom([], true), true)).toBeNull();
  });

  it("is not empty with a single datum or with the complete model", () => {
    expect(emptyBoxFor(custom([{ datum: "signer" }]), false)).toBeNull();
    expect(emptyBoxFor({ ...complete, withRubric: true }, false)).toBeNull();
  });
});
