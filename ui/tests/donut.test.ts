// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { asciiDonut, DONUT_COLS, DONUT_ROWS } from "../src/donut";

describe("asciiDonut", () => {
  it("keeps fixed dimensions and blank borders without clipping", () => {
    for (const aspect of [1.5, 1.94, 2.0, 2.4]) {
      for (let step = 0; step < 24; step++) {
        const t = step * 0.25;
        const frame = asciiDonut(t, aspect);
        const lines = frame.split("\n");
        assert.equal(lines.length, DONUT_ROWS);

        let nonSpace = 0;
        for (let r = 0; r < lines.length; r++) {
          const line = lines[r];
          assert.equal(line.length, DONUT_COLS);
          if (r === 0 || r === DONUT_ROWS - 1) {
            assert.equal(line.trim(), "");
          }
          assert.equal(line[0], " ");
          assert.equal(line[DONUT_COLS - 1], " ");
          nonSpace += line.trim().length;
        }
        assert.ok(nonSpace > 0);
      }
    }
  });
});
