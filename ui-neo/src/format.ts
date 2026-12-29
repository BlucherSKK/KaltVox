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
  if (hz < 1000) return String(Math.round(hz));
  if (hz < 9950) {
    const k = Math.round(hz / 100) / 10;
    return `${k.toFixed(1).replace(/\.0$/, "")}k`;
  }
  return `${Math.round(hz / 1000)}k`;
}

export function formatFreqTooltip(hz: number): string {
  if (hz < 1000) return `${Math.round(hz)} Hz`;
  const k = Math.round(hz / 100) / 10;
  return `${k.toFixed(1).replace(/\.0$/, "")} kHz`;
}

export function authorLine(artist: string, unknownLabel = "Неизвестен"): string {
  return artist.trim().length === 0 ? unknownLabel : artist;
}

export function albumKey(artist: string, album: string): string {
  return `${artist}\0${album}`;
}

export function parseMetaBadges(metaLine: string): string[] {
  if (!metaLine) return [];
  return metaLine
    .split("·")
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
}

const COVER_COLORS = [
  "#1d6f42",
  "#2e5e8a",
  "#7b3f61",
  "#8c4a27",
  "#3b4d71",
  "#5a3d7a",
  "#2d6a6a",
  "#6e473b",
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

export function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length === 6) {
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    if (!Number.isNaN(r) && !Number.isNaN(g) && !Number.isNaN(b)) {
      return [r, g, b];
    }
  }
  return [30, 122, 72];
}

let sampleCanvas: HTMLCanvasElement | null = null;

export function sampleCoverRgb(img: HTMLImageElement): [number, number, number] | null {
  if (!img.complete || img.naturalWidth === 0 || img.naturalHeight === 0) {
    return null;
  }
  try {
    if (!sampleCanvas) {
      sampleCanvas = document.createElement("canvas");
      sampleCanvas.width = 16;
      sampleCanvas.height = 16;
    }
    const ctx = sampleCanvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return null;
    ctx.clearRect(0, 0, 16, 16);
    ctx.drawImage(img, 0, 0, 16, 16);
    const data = ctx.getImageData(0, 0, 16, 16).data;
    let sumR = 0;
    let sumG = 0;
    let sumB = 0;
    let weightSum = 0;
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i];
      const g = data[i + 1];
      const b = data[i + 2];
      const a = data[i + 3];
      if (a < 180) continue;
      const max = Math.max(r, g, b);
      const min = Math.min(r, g, b);
      const sat = max === 0 ? 0 : (max - min) / max;
      const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
      // Favor saturated mid-tone pixels for a rich ambient glow.
      const weight = 0.2 + sat * 2.2 + (1 - Math.abs(lum - 0.45)) * 0.6;
      sumR += r * weight;
      sumG += g * weight;
      sumB += b * weight;
      weightSum += weight;
    }
    if (weightSum <= 0) return null;
    let r = sumR / weightSum;
    let g = sumG / weightSum;
    let b = sumB / weightSum;
    // Clamp luminance so gradient never washes out white typography.
    const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
    if (lum > 0.55) {
      const scale = 0.5 / lum;
      r *= scale;
      g *= scale;
      b *= scale;
    } else if (lum < 0.16) {
      const lift = lum > 0.01 ? 0.22 / lum : 1;
      r = Math.min(180, r * lift + 18);
      g = Math.min(180, g * lift + 26);
      b = Math.min(180, b * lift + 22);
    }
    return [
      Math.max(0, Math.min(255, Math.round(r))),
      Math.max(0, Math.min(255, Math.round(g))),
      Math.max(0, Math.min(255, Math.round(b))),
    ];
  } catch {
    return null;
  }
}

export function escapeHtml(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
