// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { applyClassicAccentVars } from "./accent";
import { lightenRgba, parseRgba, rgbaCss } from "./format";
import type { BlockDto, ConfigDto } from "./types";

type Len = { kind: "auto" } | { kind: "px"; v: number } | { kind: "pct"; v: number };

export interface PlacedRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface PanelHost {
  name: string;
  root: HTMLDivElement;
  header: HTMLDivElement | null;
  content: HTMLDivElement;
}

const DEFAULT_PANEL_BG: [number, number, number, number] = [0x3c, 0x34, 0x2c, 0xff];
const DEFAULT_TEXT: [number, number, number, number] = [0xf3, 0xe6, 0xd0, 0xff];
const DEFAULT_BORDER: [number, number, number, number] = [0x12, 0x0e, 0x0b, 0xff];
const DEFAULT_WINDOW_BG: [number, number, number, number] = [0x1e, 0x1a, 0x16, 0xff];

export function parseLen(raw: string | undefined): Len {
  if (!raw) return { kind: "auto" };
  const s = raw.trim();
  if (!s || s.toLowerCase() === "auto") return { kind: "auto" };
  if (s.endsWith("%")) {
    const v = parseFloat(s.slice(0, -1).trim());
    return Number.isFinite(v) ? { kind: "pct", v } : { kind: "auto" };
  }
  const num = s.endsWith("px") ? s.slice(0, -2).trim() : s;
  const v = parseFloat(num);
  return Number.isFinite(v) ? { kind: "px", v } : { kind: "auto" };
}

export function blockNumber(block: BlockDto, key: string, fallback: number): number {
  const raw = block.props[key];
  if (raw === undefined) return fallback;
  const v = parseFloat(raw.trim());
  return Number.isFinite(v) ? v : fallback;
}

export function blockVisible(block: BlockDto): boolean {
  const raw = block.props.visible?.trim().toLowerCase();
  if (!raw) return true;
  return !["0", "false", "no", "off", "hidden", "none"].includes(raw);
}

export function blockZIndex(block: BlockDto): number {
  const v = parseInt(block.props.zIndex?.trim() ?? "0", 10);
  return Number.isFinite(v) ? v : 0;
}

export function blockText(block: BlockDto, key: string): string {
  return block.props[key]?.trim() ?? "";
}

export function resolveEdges(
  block: BlockDto,
  key: string,
  parentW: number
): [number, number, number, number] {
  const raw = block.props[key] ?? "0";
  const parts = raw.trim().split(/\s+/).filter(Boolean).map(parseLen);
  const px = (l: Len) =>
    l.kind === "px" ? l.v : l.kind === "pct" ? (parentW * l.v) / 100 : 0;
  if (parts.length === 0) return [0, 0, 0, 0];
  if (parts.length === 1) {
    const v = px(parts[0]);
    return [v, v, v, v];
  }
  if (parts.length === 2) {
    const v = px(parts[0]);
    const h = px(parts[1]);
    return [v, h, v, h];
  }
  if (parts.length === 3) {
    const h = px(parts[1]);
    return [px(parts[0]), h, px(parts[2]), h];
  }
  return [px(parts[0]), px(parts[1]), px(parts[2]), px(parts[3])];
}

function solveAxis(start: Len, end: Len, size: Len, bound: number): [number, number] {
  const px = (l: Len): number | null =>
    l.kind === "auto" ? null : l.kind === "px" ? l.v : (bound * l.v) / 100;
  const s = px(start);
  const e = px(end);
  const sz = px(size);
  if (s !== null && e !== null && sz === null) return [s, Math.max(0, bound - s - e)];
  if (s !== null && sz !== null) return [s, Math.max(0, sz)];
  if (e !== null && sz !== null) return [Math.max(0, bound - e - sz), Math.max(0, sz)];
  if (s !== null) return [s, Math.max(0, bound - s)];
  if (e !== null) return [0, Math.max(0, bound - e)];
  if (sz !== null) return [0, Math.max(0, sz)];
  return [0, bound];
}

export function placeBlock(block: BlockDto, parentW: number, parentH: number): PlacedRect {
  const margin = resolveEdges(block, "margin", parentW);
  const boundW = Math.max(0, parentW - margin[3] - margin[1]);
  const boundH = Math.max(0, parentH - margin[0] - margin[2]);
  const [x, w] = solveAxis(
    parseLen(block.props.left),
    parseLen(block.props.right),
    parseLen(block.props.width),
    boundW
  );
  const [y, h] = solveAxis(
    parseLen(block.props.top),
    parseLen(block.props.bottom),
    parseLen(block.props.height),
    boundH
  );
  return { x: margin[3] + x, y: margin[0] + y, w, h };
}

export function findBlock(config: ConfigDto, name: string): BlockDto | undefined {
  return config.blocks.find((b) => b.name === name);
}

export function applyThemeVars(config: ConfigDto): void {
  const winBlock = findBlock(config, "window");
  const bg = parseRgba(winBlock?.props.background) ?? DEFAULT_WINDOW_BG;
  const text = parseRgba(winBlock?.props.color) ?? DEFAULT_TEXT;
  const root = document.documentElement.style;
  root.setProperty("--kv-bg", rgbaCss(bg));
  root.setProperty("--kv-text", rgbaCss(text));
  applyClassicAccentVars(config);
}

const PANEL_NAMES = [
  "titleBar",
  "playlistDok",
  "trackTabs",
  "tracksDok",
  "nowPlaying",
  "visualizer",
  "transport",
];

const DEFAULT_PANEL_TITLES: Record<string, { raw: string; key: string }> = {
  playlistDok: { raw: "Playlists", key: "panel_playlists" },
  tracksDok: { raw: "Tracks", key: "panel_tracks" },
  nowPlaying: { raw: "Now playing", key: "panel_now_playing" },
  visualizer: { raw: "Signal", key: "panel_signal" },
  settings: { raw: "Settings", key: "settings" },
};

export class LayoutManager {
  private readonly hosts = new Map<string, PanelHost>();
  private readonly container: HTMLElement;

  constructor(container: HTMLElement) {
    this.container = container;
  }

  getHost(name: string): PanelHost | undefined {
    return this.hosts.get(name);
  }

  apply(config: ConfigDto, t?: (key: string) => string): void {
    applyThemeVars(config);
    const viewW = window.innerWidth;
    const viewH = window.innerHeight;

    for (const name of PANEL_NAMES) {
      const block = findBlock(config, name);
      if (!block || !blockVisible(block)) {
        const existing = this.hosts.get(name);
        if (existing) existing.root.style.display = "none";
        continue;
      }

      let host = this.hosts.get(name);
      if (!host) {
        const root = document.createElement("div");
        root.className = "kv-panel";
        root.dataset.block = name;
        const content = document.createElement("div");
        content.className = "kv-panel-content";
        root.appendChild(content);
        this.container.appendChild(root);
        host = { name, root, header: null, content };
        this.hosts.set(name, host);
      }

      const placed = placeBlock(block, viewW, viewH);
      const opacity = Math.min(1, Math.max(0, blockNumber(block, "opacity", 1)));
      const bg = parseRgba(block.props.background) ?? DEFAULT_PANEL_BG;
      const text = parseRgba(block.props.color) ?? DEFAULT_TEXT;
      const borderPx = Math.max(0, blockNumber(block, "border", 0));
      const borderColor = parseRgba(block.props.borderColor) ?? DEFAULT_BORDER;
      const fontSize = Math.min(32, Math.max(10, blockNumber(block, "fontSize", 14)));
      const pad = resolveEdges(block, "padding", placed.w);
      const rawTitle = blockText(block, "title");
      const def = DEFAULT_PANEL_TITLES[name];
      const title =
        t && def && rawTitle.toLowerCase() === def.raw.toLowerCase() ? t(def.key) : rawTitle;
      const showHeader =
        name !== "titleBar" && name !== "tracksDok" && name !== "trackTabs" && title.length > 0;
      const headerH = showHeader
        ? Math.min(48, Math.max(16, blockNumber(block, "headerHeight", 24)))
        : 0;

      const s = host.root.style;
      s.display = "flex";
      s.left = `${placed.x}px`;
      s.top = `${placed.y}px`;
      s.width = `${placed.w}px`;
      s.height = `${placed.h}px`;
      s.zIndex = String(blockZIndex(block));
      s.background = rgbaCss(bg, name === "trackTabs" ? 1 : opacity);
      s.color = rgbaCss(text);
      s.fontSize = `${fontSize}px`;
      s.borderWidth = `${borderPx}px`;
      s.borderColor = borderPx > 0 ? rgbaCss(borderColor, opacity) : "transparent";
      s.opacity = opacity < 0.999 ? String(opacity) : "";

      if (showHeader) {
        const headerBg = parseRgba(block.props.headerBackground) ?? lightenRgba(bg, 18);
        const rawHeaderFg = block.props.headerColor?.trim().toLowerCase();
        const useAccentVar =
          !rawHeaderFg ||
          rawHeaderFg === "#ffb143" ||
          rawHeaderFg === "#ff9f1c" ||
          Boolean(config.accentColor && config.accentColor !== "default");
        const headerFgCss = useAccentVar
          ? "var(--kv-amber)"
          : rgbaCss(parseRgba(block.props.headerColor) ?? [0xff, 0xb1, 0x43, 0xff], 1);
        if (!host.header) {
          host.header = document.createElement("div");
          host.header.className = "kv-panel-header";
          host.root.insertBefore(host.header, host.content);
        }
        host.header.style.display = "flex";
        host.header.style.height = `${headerH}px`;
        host.header.style.background = rgbaCss(headerBg, 1);
        host.header.style.color = headerFgCss;
        host.header.style.borderBottomColor = rgbaCss(borderColor, 1);
        host.header.style.fontSize = `${Math.min(28, Math.max(11, fontSize - 1))}px`;
        host.header.textContent = title.toUpperCase();
      } else if (host.header) {
        host.header.style.display = "none";
      }

      const cs = host.content.style;
      cs.padding = `${pad[0]}px ${pad[1]}px ${pad[2]}px ${pad[3]}px`;
      if (name === "trackTabs") {
        host.root.style.overflow = "visible";
        cs.overflow = "visible";
      }
    }
  }
}
