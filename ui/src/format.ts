// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const BANDS = 32;
export const FREQ_MIN = 32.0;
export const FREQ_MAX = 16000.0;

export function clock(secs: number): string {
  const s = Math.max(0, Math.floor(Number.isFinite(secs) ? secs : 0));
  if (s >= 3600) {
    const h = Math.floor(s / 3600);
    const m = Math.floor((s / 60) % 60);
    const rem = s % 60;
    return `${h}:${String(m).padStart(2, "0")}:${String(rem).padStart(2, "0")}`;
  }
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${m}:${String(rem).padStart(2, "0")}`;
}

export function formatDurationSpan(
  seconds: number,
  formatMins: (m: number) => string,
  formatHoursMins: (h: number, m: number) => string
): string {
  const totalMin = Math.floor(Math.max(0, seconds) / 60);
  const hours = Math.floor(totalMin / 60);
  const minutes = totalMin % 60;
  if (hours === 0) {
    return formatMins(minutes);
  }
  return formatHoursMins(hours, minutes);
}

export function ruSpan(seconds: number): string {
  return formatDurationSpan(
    seconds,
    (m) => `${m} минуты`,
    (h, m) => `${h} час ${m} минуты`
  );
}

export function formatBytes(
  bytes: number,
  units: { b: string; kb: string; mb: string } = { b: "B", kb: "KB", mb: "MB" }
): string {
  if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(2)} ${units.mb}`;
  }
  if (bytes >= 1024) {
    return `${(bytes / 1024).toFixed(1)} ${units.kb}`;
  }
  return `${bytes} ${units.b}`;
}

export function formatBlur(value: number): string {
  const rounded = Math.round(value * 10) / 10;
  if (Math.abs(rounded - Math.round(rounded)) < 0.01) {
    return String(Math.round(rounded));
  }
  return rounded.toFixed(1);
}

export function bandCenterHz(band: number): number {
  const t = Math.min(Math.max(band, 0), BANDS - 1) / (BANDS - 1);
  return FREQ_MIN * Math.pow(FREQ_MAX / FREQ_MIN, t);
}

export function formatFreqLabel(hz: number): string {
  if (hz < 1000) {
    return String(Math.round(hz));
  }
  if (hz < 9950) {
    const k = Math.round(hz / 100) / 10;
    return `${k.toFixed(1).replace(/\.0$/, "")}k`;
  }
  return `${Math.round(hz / 1000)}k`;
}

export function formatFreqTooltip(hz: number): string {
  if (hz < 1000) {
    return `${Math.round(hz)} Hz`;
  }
  const k = Math.round(hz / 100) / 10;
  return `${k.toFixed(1).replace(/\.0$/, "")} kHz`;
}

export function authorLine(artist: string, unknownLabel = "Неизвестен"): string {
  return artist.trim().length === 0 ? unknownLabel : artist;
}

export function albumKey(artist: string, album: string): string {
  return `${artist}\0${album}`;
}

const COVER_COLORS = [
  "#e07a5f",
  "#e6b15a",
  "#81b29a",
  "#5b8def",
  "#9b7ede",
  "#e56b6f",
  "#6cb6c9",
  "#c4a484",
];

export function coverColor(key: string): string {
  let hash = 2166136261 >>> 0;
  for (let i = 0; i < key.length; i++) {
    const code = key.charCodeAt(i);
    if (code < 0x80) {
      hash ^= code;
      hash = Math.imul(hash, 16777619) >>> 0;
    } else {
      const encoded = new TextEncoder().encode(key[i]);
      for (const byte of encoded) {
        hash ^= byte;
        hash = Math.imul(hash, 16777619) >>> 0;
      }
    }
  }
  return COVER_COLORS[hash % COVER_COLORS.length];
}

export function parseRgba(raw: string | undefined): [number, number, number, number] | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  if (trimmed.toLowerCase() === "transparent") return [0, 0, 0, 0];
  if (trimmed.startsWith("#")) {
    const hex = trimmed.slice(1).trim();
    if (hex.length === 3 || hex.length === 4) {
      const r = parseInt(hex[0], 16) * 17;
      const g = parseInt(hex[1], 16) * 17;
      const b = parseInt(hex[2], 16) * 17;
      const a = hex.length === 4 ? parseInt(hex[3], 16) * 17 : 255;
      if ([r, g, b, a].some(Number.isNaN)) return null;
      return [r, g, b, a];
    }
    if (hex.length === 6 || hex.length === 8) {
      const r = parseInt(hex.slice(0, 2), 16);
      const g = parseInt(hex.slice(2, 4), 16);
      const b = parseInt(hex.slice(4, 6), 16);
      const a = hex.length === 8 ? parseInt(hex.slice(6, 8), 16) : 255;
      if ([r, g, b, a].some(Number.isNaN)) return null;
      return [r, g, b, a];
    }
    return null;
  }
  const lower = trimmed.toLowerCase();
  const isRgba = lower.startsWith("rgba(") && lower.endsWith(")");
  const isRgb = lower.startsWith("rgb(") && lower.endsWith(")");
  if (isRgba || isRgb) {
    const parts = lower.slice(isRgba ? 5 : 4, -1).split(",").map((s) => s.trim());
    if ((isRgba && parts.length !== 4) || (isRgb && parts.length !== 3)) return null;
    const ch = (s: string) =>
      s.endsWith("%")
        ? Math.min(255, Math.max(0, Math.round((parseFloat(s) / 100) * 255)))
        : Math.min(255, Math.max(0, Math.round(parseFloat(s))));
    const r = ch(parts[0]);
    const g = ch(parts[1]);
    const b = ch(parts[2]);
    let a = 255;
    if (isRgba) {
      const rawA = parts[3];
      if (rawA.endsWith("%")) {
        a = Math.min(255, Math.max(0, Math.round((parseFloat(rawA) / 100) * 255)));
      } else {
        const val = parseFloat(rawA);
        a = val <= 1 ? Math.min(255, Math.max(0, Math.round(val * 255))) : Math.min(255, Math.max(0, Math.round(val)));
      }
    }
    if ([r, g, b, a].some(Number.isNaN)) return null;
    return [r, g, b, a];
  }
  return null;
}

export function rgbaCss(c: [number, number, number, number], opacity = 1): string {
  const alpha = (c[3] / 255) * Math.min(1, Math.max(0, opacity));
  return `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${alpha.toFixed(4)})`;
}

export function lightenRgba(
  c: [number, number, number, number],
  amount: number
): [number, number, number, number] {
  return [
    Math.min(255, c[0] + amount),
    Math.min(255, c[1] + amount),
    Math.min(255, c[2] + amount),
    c[3],
  ];
}
