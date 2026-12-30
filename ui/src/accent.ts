// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { parseRgba, rgbaCss } from "./format";
import type { BlockDto, ConfigDto } from "./types";

export type AccentPresetId =
  | "orange"
  | "green"
  | "blue"
  | "purple"
  | "rose"
  | "cyan"
  | "gold";

export interface ClassicAccentPreset {
  id: AccentPresetId;
  labelKey: string;
  accent: string;
  amber: string;
  rgb: [number, number, number];
  rowActive: string;
  darkInk: string;
}

export const CLASSIC_ACCENT_PRESETS: ClassicAccentPreset[] = [
  {
    id: "orange",
    labelKey: "accent_orange",
    accent: "#ff9f1c",
    amber: "#ffb143",
    rgb: [255, 159, 28],
    rowActive: "#5c4324",
    darkInk: "#1c1208",
  },
  {
    id: "green",
    labelKey: "accent_green",
    accent: "#1ed760",
    amber: "#57e98a",
    rgb: [30, 215, 96],
    rowActive: "#1f472d",
    darkInk: "#071a0e",
  },
  {
    id: "blue",
    labelKey: "accent_blue",
    accent: "#4da3ff",
    amber: "#7abaff",
    rgb: [77, 163, 255],
    rowActive: "#223b57",
    darkInk: "#081421",
  },
  {
    id: "purple",
    labelKey: "accent_purple",
    accent: "#a875ff",
    amber: "#c29cff",
    rgb: [168, 117, 255],
    rowActive: "#3b2c57",
    darkInk: "#160a26",
  },
  {
    id: "rose",
    labelKey: "accent_rose",
    accent: "#ff5c8a",
    amber: "#ff86a8",
    rgb: [255, 92, 138],
    rowActive: "#572435",
    darkInk: "#210710",
  },
  {
    id: "cyan",
    labelKey: "accent_cyan",
    accent: "#29d3e0",
    amber: "#66e2eb",
    rgb: [41, 211, 224],
    rowActive: "#194347",
    darkInk: "#061b1d",
  },
  {
    id: "gold",
    labelKey: "accent_gold",
    accent: "#f5c542",
    amber: "#ffd76e",
    rgb: [245, 197, 66],
    rowActive: "#524520",
    darkInk: "#1d1605",
  },
];

function clamp255(n: number): number {
  return Math.min(255, Math.max(0, Math.round(n)));
}

function rgbToHex(r: number, g: number, b: number): string {
  return (
    "#" +
    [r, g, b]
      .map((c) => clamp255(c).toString(16).padStart(2, "0"))
      .join("")
  );
}

function mixRgb(
  a: [number, number, number],
  b: [number, number, number],
  t: number
): [number, number, number] {
  return [
    clamp255(a[0] + (b[0] - a[0]) * t),
    clamp255(a[1] + (b[1] - a[1]) * t),
    clamp255(a[2] + (b[2] - a[2]) * t),
  ];
}

function inkFor(rgb: [number, number, number]): string {
  const lum = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]) / 255;
  return lum > 0.42 ? "#15110c" : "#f7efe2";
}

function fromRgb(rgb: [number, number, number]): ClassicAccentPreset {
  const light = mixRgb(rgb, [255, 255, 255], 0.18);
  const rowActive = mixRgb([48, 42, 36], rgb, 0.28);
  return {
    id: "orange",
    labelKey: "accent_default",
    accent: rgbToHex(rgb[0], rgb[1], rgb[2]),
    amber: rgbToHex(light[0], light[1], light[2]),
    rgb,
    rowActive: rgbToHex(rowActive[0], rowActive[1], rowActive[2]),
    darkInk: inkFor(rgb),
  };
}

export function resolveClassicAccent(
  accentColor: string | null | undefined,
  fallbackHex?: string | null
): ClassicAccentPreset {
  const norm = accentColor?.trim().toLowerCase() ?? "";
  if (norm && norm !== "default" && norm !== "auto") {
    const preset = CLASSIC_ACCENT_PRESETS.find((p) => p.id === norm);
    if (preset) return preset;
    if (/^#[0-9a-f]{6}$/.test(norm)) {
      const parsed = parseRgba(norm);
      if (parsed) return fromRgb([parsed[0], parsed[1], parsed[2]]);
    }
  }
  if (fallbackHex) {
    const parsed = parseRgba(fallbackHex);
    if (parsed) {
      const hex = rgbToHex(parsed[0], parsed[1], parsed[2]).toLowerCase();
      const match = CLASSIC_ACCENT_PRESETS.find((p) => p.accent === hex);
      if (match) return match;
      return fromRgb([parsed[0], parsed[1], parsed[2]]);
    }
  }
  return CLASSIC_ACCENT_PRESETS[0];
}

export function applyClassicAccentVars(config: ConfigDto): ClassicAccentPreset {
  const winBlock: BlockDto | undefined = config.blocks.find((b) => b.name === "window");
  const resolved = resolveClassicAccent(config.accentColor, winBlock?.props.accent);
  const root = document.documentElement.style;
  root.setProperty("--kv-accent", resolved.accent);
  root.setProperty("--kv-amber", resolved.amber);
  root.setProperty("--kv-accent-rgb", `${resolved.rgb[0]}, ${resolved.rgb[1]}, ${resolved.rgb[2]}`);
  root.setProperty("--kv-row-active", resolved.rowActive);
  root.setProperty("--kv-dark-ink", resolved.darkInk);
  const bg = parseRgba(winBlock?.props.background);
  if (bg) root.setProperty("--kv-bg", rgbaCss(bg));
  return resolved;
}
