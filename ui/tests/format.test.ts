// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  albumKey,
  authorLine,
  BANDS,
  bandCenterHz,
  clock,
  coverColor,
  formatBlur,
  formatBytes,
  formatDurationSpan,
  formatFreqLabel,
  formatFreqTooltip,
  FREQ_MAX,
  FREQ_MIN,
  lightenRgba,
  parseRgba,
  rgbaCss,
  ruSpan,
} from "../src/format";

describe("format helpers", () => {
  it("formats clock durations", () => {
    assert.equal(clock(0), "0:00");
    assert.equal(clock(-5), "0:00");
    assert.equal(clock(65), "1:05");
    assert.equal(clock(3661), "1:01:01");
  });

  it("formats playlist spans and byte sizes with localized units", () => {
    assert.equal(ruSpan(180), "3 минуты");
    assert.equal(ruSpan(3780), "1 час 3 минуты");
    assert.equal(
      formatDurationSpan(3780, (m) => `${m} min`, (h, m) => `${h} h ${m} min`),
      "1 h 3 min"
    );
    assert.equal(formatBytes(512), "512 B");
    assert.equal(formatBytes(2048), "2.0 KB");
    assert.equal(formatBytes(2 * 1024 * 1024), "2.00 MB");
    assert.equal(formatBytes(512, { b: "Б", kb: "КБ", mb: "МБ" }), "512 Б");
    assert.equal(formatBytes(2048, { b: "Б", kb: "КБ", mb: "МБ" }), "2.0 КБ");
    assert.equal(formatBytes(2 * 1024 * 1024, { b: "Б", kb: "КБ", mb: "МБ" }), "2.00 МБ");
  });

  it("formats thumbnail blur values", () => {
    assert.equal(formatBlur(0), "0");
    assert.equal(formatBlur(0.5), "0.5");
    assert.equal(formatBlur(2.0), "2");
    assert.equal(formatBlur(1.24), "1.2");
  });

  it("computes monotonic spectrum band frequencies", () => {
    assert.ok(Math.abs(bandCenterHz(0) - FREQ_MIN) < 0.01);
    assert.ok(Math.abs(bandCenterHz(BANDS - 1) - FREQ_MAX) < 0.5);
    for (let i = 1; i < BANDS; i++) {
      assert.ok(bandCenterHz(i) > bandCenterHz(i - 1));
    }
    assert.equal(formatFreqLabel(440), "440");
    assert.equal(formatFreqLabel(1000), "1k");
    assert.equal(formatFreqLabel(16000), "16k");
    assert.equal(formatFreqTooltip(250), "250 Hz");
    assert.equal(formatFreqTooltip(2500), "2.5 kHz");
  });

  it("handles author labels, album keys, and deterministic cover colors", () => {
    assert.equal(authorLine("  "), "Неизвестен");
    assert.equal(authorLine("  ", "Unknown"), "Unknown");
    assert.equal(authorLine("Ost+Front"), "Ost+Front");
    assert.equal(albumKey("A", "B"), "A\0B");
    assert.equal(coverColor("/music/track.flac"), coverColor("/music/track.flac"));
    assert.match(coverColor("/music/track.flac"), /^#[0-9a-f]{6}$/);
  });

  it("parses hex, rgb, rgba, and transparent colors", () => {
    assert.deepEqual(parseRgba("transparent"), [0, 0, 0, 0]);
    assert.deepEqual(parseRgba("#f90"), [255, 153, 0, 255]);
    assert.deepEqual(parseRgba("#f908"), [255, 153, 0, 136]);
    assert.deepEqual(parseRgba("#1e1a16"), [0x1e, 0x1a, 0x16, 255]);
    assert.deepEqual(parseRgba("#1e1a1680"), [0x1e, 0x1a, 0x16, 128]);
    assert.deepEqual(parseRgba("rgb(10, 20, 30)"), [10, 20, 30, 255]);
    assert.deepEqual(parseRgba("rgba(10, 20, 30, 0.5)"), [10, 20, 30, 128]);
    assert.equal(parseRgba("not-a-color"), null);
    assert.equal(rgbaCss([10, 20, 30, 255], 0.5), "rgba(10, 20, 30, 0.5000)");
    assert.deepEqual(lightenRgba([250, 10, 20, 255], 15), [255, 25, 35, 255]);
  });
});
