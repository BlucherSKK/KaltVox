// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const DONUT_COLS = 52;
export const DONUT_ROWS = 26;
export const DONUT_BASE_FONT = 13;
export const DONUT_MIN_FONT = 4;

const SHADE = [".", ",", "-", "~", ":", ";", "=", "!", "*", "#", "$", "@"];
const TAU = Math.PI * 2;

export function asciiDonut(time: number, charAspect: number): string {
  const angleA = time * 1.4;
  const angleB = time * 0.9;
  const sinA = Math.sin(angleA);
  const cosA = Math.cos(angleA);
  const sinB = Math.sin(angleB);
  const cosB = Math.cos(angleB);

  const aspect = Number.isFinite(charAspect)
    ? Math.min(2.5, Math.max(1.2, charAspect))
    : 2.0;

  const cx = (DONUT_COLS - 1) * 0.5;
  const cy = (DONUT_ROWS - 1) * 0.5;
  const maxProj = 0.75;
  const maxScaleY = (cy - 1.5) / maxProj;
  const maxScaleX = (cx - 1.5) / maxProj;
  const scaleY = Math.min(maxScaleY, maxScaleX / aspect);
  const scaleX = scaleY * aspect;

  const cells: string[] = new Array(DONUT_COLS * DONUT_ROWS).fill(" ");
  const depth: Float32Array = new Float32Array(DONUT_COLS * DONUT_ROWS);

  for (let theta = 0; theta < TAU; theta += 0.09) {
    const sinT = Math.sin(theta);
    const cosT = Math.cos(theta);
    const height = cosT + 2.0;

    for (let phi = 0; phi < TAU; phi += 0.04) {
      const sinP = Math.sin(phi);
      const cosP = Math.cos(phi);
      const denom = sinP * height * sinA + sinT * cosA + 5.0;
      const dist = 1.0 / denom;
      const turn = sinP * height * cosA - sinT * sinA;

      const x = Math.round(cx + scaleX * dist * (cosP * height * cosB - turn * sinB));
      const y = Math.round(cy + scaleY * dist * (cosP * height * sinB + turn * cosB));
      if (x < 0 || x >= DONUT_COLS || y < 0 || y >= DONUT_ROWS) continue;

      const idx = y * DONUT_COLS + x;
      if (dist <= depth[idx]) continue;
      depth[idx] = dist;

      const light =
        8.0 *
        ((sinT * sinA - sinP * cosT * cosA) * cosB -
          sinP * cosT * sinA -
          sinT * cosA -
          cosP * cosT * sinB);
      const shadeIdx = Math.min(SHADE.length - 1, Math.max(0, Math.floor(light)));
      cells[idx] = SHADE[shadeIdx];
    }
  }

  const lines: string[] = new Array(DONUT_ROWS);
  for (let r = 0; r < DONUT_ROWS; r++) {
    lines[r] = cells.slice(r * DONUT_COLS, (r + 1) * DONUT_COLS).join("");
  }
  return lines.join("\n");
}
