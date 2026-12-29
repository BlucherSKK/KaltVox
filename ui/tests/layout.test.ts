// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  blockNumber,
  blockText,
  blockVisible,
  blockZIndex,
  parseLen,
  placeBlock,
  resolveEdges,
} from "../src/layout";
import type { BlockDto } from "../src/types";

function block(name: string, props: Record<string, string>): BlockDto {
  return { name, props };
}

describe("layout placement math", () => {
  it("parses auto, px, and percent lengths", () => {
    assert.deepEqual(parseLen(undefined), { kind: "auto" });
    assert.deepEqual(parseLen("auto"), { kind: "auto" });
    assert.deepEqual(parseLen("12"), { kind: "px", v: 12 });
    assert.deepEqual(parseLen("24px"), { kind: "px", v: 24 });
    assert.deepEqual(parseLen("50%"), { kind: "pct", v: 50 });
  });

  it("resolves CSS-style edge shorthand", () => {
    assert.deepEqual(resolveEdges(block("a", { padding: "8" }), "padding", 100), [8, 8, 8, 8]);
    assert.deepEqual(resolveEdges(block("a", { padding: "4 10" }), "padding", 100), [4, 10, 4, 10]);
    assert.deepEqual(resolveEdges(block("a", { padding: "2 6 8" }), "padding", 100), [2, 6, 8, 6]);
    assert.deepEqual(
      resolveEdges(block("a", { padding: "1 2 3 10%" }), "padding", 200),
      [1, 2, 3, 20]
    );
  });

  it("places XML blocks accurately using CSS anchors", () => {
    const titleBar = block("titleBar", { left: "0", top: "0", width: "100%", height: "36" });
    assert.deepEqual(placeBlock(titleBar, 1280, 760), { x: 0, y: 0, w: 1280, h: 36 });

    const tracks = block("tracksDok", { left: "284", top: "68", right: "292", bottom: "104" });
    assert.deepEqual(placeBlock(tracks, 1280, 760), { x: 284, y: 68, w: 704, h: 588 });

    const now = block("nowPlaying", { top: "44", right: "8", bottom: "104", width: "276" });
    assert.deepEqual(placeBlock(now, 1280, 760), { x: 996, y: 44, w: 276, h: 612 });

    const settings = block("settings", { left: "25%", top: "25%", width: "50%", height: "50%" });
    assert.deepEqual(placeBlock(settings, 1000, 500), { x: 250, y: 125, w: 500, h: 250 });
  });

  it("parses block metadata helpers", () => {
    const b = block("settings", {
      title: " Settings ",
      visible: "0",
      zIndex: "8",
      opacity: "0.75",
    });
    assert.equal(blockText(b, "title"), "Settings");
    assert.equal(blockVisible(b), false);
    assert.equal(blockVisible(block("other", {})), true);
    assert.equal(blockZIndex(b), 8);
    assert.equal(blockNumber(b, "opacity", 1), 0.75);
    assert.equal(blockNumber(b, "missing", 42), 42);
  });
});
