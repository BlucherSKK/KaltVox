// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import type { ConfigDto } from "./types";

export type AccentPresetId =
  | "green"
  | "orange"
  | "blue"
  | "purple"
  | "rose"
  | "cyan"
  | "gold";

export interface NeoAccentPreset {
  id: AccentPresetId;
  labelKey: string;
  accent: string;
  dim: string;
  dark: string;
  hover: string;
  light: string;
  rgb: [number, number, number];
  ambientRgb: [number, number, number];
  ink: string;
}

export const NEO_ACCENT_PRESETS: NeoAccentPreset[] = [
  {
    id: "green",
    labelKey: "accent_green",
    accent: "#1ed760",
    dim: "#1db954",
    dark: "#0d5430",
    hover: "#3be477",
    light: "#79f5a4",
    rgb: [30, 215, 96],
    ambientRgb: [30, 122, 72],
    ink: "#000000",
  },
  {
    id: "orange",
    labelKey: "accent_orange",
    accent: "#ff9f1c",
    dim: "#e0870e",
    dark: "#693b06",
    hover: "#ffb54d",
    light: "#ffd08a",
    rgb: [255, 159, 28],
    ambientRgb: [148, 86, 22],
    ink: "#000000",
  },
  {
    id: "blue",
    labelKey: "accent_blue",
    accent: "#4da3ff",
    dim: "#3585db",
    dark: "#163b69",
    hover: "#70b7ff",
    light: "#a8d3ff",
    rgb: [77, 163, 255],
    ambientRgb: [42, 88, 148],
    ink: "#000000",
  },
  {
    id: "purple",
    labelKey: "accent_purple",
    accent: "#b084ff",
    dim: "#9262eb",
    dark: "#3b216b",
    hover: "#c4a3ff",
    light: "#decaff",
    rgb: [176, 132, 255],
    ambientRgb: [92, 62, 148],
    ink: "#000000",
  },
  {
    id: "rose",
    labelKey: "accent_rose",
    accent: "#ff5c8a",
    dim: "#e03e6d",
    dark: "#691930",
    hover: "#ff80a4",
    light: "#ffb0c6",
    rgb: [255, 92, 138],
    ambientRgb: [145, 48, 76],
    ink: "#000000",
  },
  {
    id: "cyan",
    labelKey: "accent_cyan",
    accent: "#29d3e0",
    dim: "#1cb2be",
    dark: "#0d5157",
    hover: "#55e0ea",
    light: "#99eef4",
    rgb: [41, 211, 224],
    ambientRgb: [28, 114, 122],
    ink: "#000000",
  },
  {
    id: "gold",
    labelKey: "accent_gold",
    accent: "#f5c542",
    dim: "#d9aa2b",
    dark: "#5e4810",
    hover: "#ffd45e",
    light: "#ffe599",
    rgb: [245, 197, 66],
    ambientRgb: [132, 102, 28],
    ink: "#000000",
  },
];

function clamp255(n: number): number {
  return Math.min(255, Math.max(0, Math.round(n)));
}

function rgbToHex(r: number, g: number, b: number): string {
  return (
    "#" +
    [r, g, b].map((c) => clamp255(c).toString(16).padStart(2, "0")).join("")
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

function parseHex6(raw: string): [number, number, number] | null {
  if (!/^#[0-9a-f]{6}$/i.test(raw)) return null;
  const r = parseInt(raw.slice(1, 3), 16);
  const g = parseInt(raw.slice(3, 5), 16);
  const b = parseInt(raw.slice(5, 7), 16);
  return [r, g, b];
}

export function resolveNeoAccent(accentColor: string | null | undefined): NeoAccentPreset {
  const norm = accentColor?.trim().toLowerCase() ?? "";
  if (norm && norm !== "default" && norm !== "auto") {
    const preset = NEO_ACCENT_PRESETS.find((p) => p.id === norm);
    if (preset) return preset;
    const rgb = parseHex6(norm);
    if (rgb) {
      const dim = mixRgb(rgb, [0, 0, 0], 0.14);
      const dark = mixRgb(rgb, [0, 0, 0], 0.62);
      const hover = mixRgb(rgb, [255, 255, 255], 0.16);
      const light = mixRgb(rgb, [255, 255, 255], 0.42);
      const ambient = mixRgb(rgb, [18, 18, 18], 0.46);
      const lum = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]) / 255;
      return {
        id: "green",
        labelKey: "accent_default",
        accent: rgbToHex(rgb[0], rgb[1], rgb[2]),
        dim: rgbToHex(dim[0], dim[1], dim[2]),
        dark: rgbToHex(dark[0], dark[1], dark[2]),
        hover: rgbToHex(hover[0], hover[1], hover[2]),
        light: rgbToHex(light[0], light[1], light[2]),
        rgb,
        ambientRgb: ambient,
        ink: lum > 0.36 ? "#000000" : "#ffffff",
      };
    }
  }
  return NEO_ACCENT_PRESETS[0];
}

export function applyNeoAccentVars(config: Pick<ConfigDto, "accentColor">): NeoAccentPreset {
  const resolved = resolveNeoAccent(config.accentColor);
  const root = document.documentElement.style;
  root.setProperty("--neo-accent", resolved.accent);
  root.setProperty("--neo-accent-dim", resolved.dim);
  root.setProperty("--neo-accent-dark", resolved.dark);
  root.setProperty("--neo-accent-hover", resolved.hover);
  root.setProperty("--neo-accent-light", resolved.light);
  root.setProperty("--neo-accent-rgb", `${resolved.rgb[0]}, ${resolved.rgb[1]}, ${resolved.rgb[2]}`);
  root.setProperty(
    "--neo-accent-glow",
    `rgba(${resolved.rgb[0]}, ${resolved.rgb[1]}, ${resolved.rgb[2]}, 0.28)`
  );
  root.setProperty("--neo-accent-ink", resolved.ink);
  return resolved;
}
