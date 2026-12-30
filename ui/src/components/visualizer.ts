// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { resolveClassicAccent } from "../accent";
import { api } from "../api";
import { BANDS, bandCenterHz, formatFreqLabel, formatFreqTooltip } from "../format";
import { findBlock } from "../layout";
import type { AppStore } from "../state";

export class VisualizerComponent {
  private readonly root: HTMLDivElement;
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly tooltip: HTMLDivElement;
  private readonly store: AppStore;
  private readonly levels = new Float32Array(BANDS);
  private lastFrame = 0;
  private rafId: number | null = null;
  private running = false;
  private fetching = false;
  private hoverBand: number | null = null;
  private hoverPos: [number, number] = [0, 0];

  constructor(store: AppStore) {
    this.store = store;

    this.root = document.createElement("div");
    this.root.className = "kv-viz";

    this.canvas = document.createElement("canvas");
    const ctx = this.canvas.getContext("2d");
    if (!ctx) throw new Error("2D canvas unavailable");
    this.ctx = ctx;
    this.root.appendChild(this.canvas);

    this.tooltip = document.createElement("div");
    this.tooltip.className = "kv-viz-tooltip";
    document.body.appendChild(this.tooltip);

    this.canvas.addEventListener("mousemove", (ev) => {
      const overlay =
        this.store.settingsOpen || this.store.modal !== null || this.store.contextMenu !== null;
      if (overlay) {
        this.hoverBand = null;
        this.tooltip.style.display = "none";
        return;
      }
      const rect = this.canvas.getBoundingClientRect();
      const showLabels = rect.height > 64;
      const barsBottom = showLabels ? rect.height - 18 : rect.height;
      const relX = ev.clientX - rect.left;
      const relY = ev.clientY - rect.top;
      if (relY < 0 || relY > barsBottom || relX < 0 || relX > rect.width) {
        this.hoverBand = null;
        this.tooltip.style.display = "none";
        return;
      }
      const gap = 4;
      const barW = Math.max(1, (rect.width - gap * (BANDS - 1)) / BANDS);
      const band = Math.min(BANDS - 1, Math.max(0, Math.floor(relX / (barW + gap))));
      this.hoverBand = band;
      this.hoverPos = [ev.clientX, ev.clientY];
      this.tooltip.textContent = formatFreqTooltip(bandCenterHz(band));
      this.tooltip.style.left = `${ev.clientX + 12}px`;
      this.tooltip.style.top = `${ev.clientY - 26}px`;
      this.tooltip.style.display = "block";
    });

    this.canvas.addEventListener("mouseleave", () => {
      this.hoverBand = null;
      this.tooltip.style.display = "none";
    });
  }

  get element(): HTMLElement {
    return this.root;
  }

  start(): void {
    if (this.running) return;
    this.running = true;
    this.lastFrame = performance.now();
    this.draw();
    this.rafId = requestAnimationFrame(this.tick);
  }

  stop(): void {
    this.running = false;
    this.tooltip.style.display = "none";
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  poke(): void {
    if (!this.running) {
      this.start();
    }
  }

  redraw(): void {
    this.draw();
  }

  destroy(): void {
    this.stop();
    this.tooltip.remove();
  }

  private tick = (): void => {
    if (!this.running) return;
    const now = performance.now();
    const dt = Math.min(0.1, Math.max(0.001, (now - this.lastFrame) / 1000));
    this.lastFrame = now;

    if (this.store.playback.playing && !this.fetching) {
      this.fetching = true;
      void api
        .getVisualizerLevels()
        .then((res) => {
          const attack = 1 - Math.exp(-dt / 0.028);
          const release = 1 - Math.exp(-dt / 0.16);
          for (let i = 0; i < BANDS; i++) {
            const tgt = res.playing ? res.levels[i] ?? 0 : 0;
            const cur = this.levels[i];
            const alpha = tgt > cur ? attack : release;
            const next = cur + (tgt - cur) * alpha;
            this.levels[i] = next < 0.0005 ? 0 : next;
          }
        })
        .catch(() => {})
        .finally(() => {
          this.fetching = false;
        });
    } else if (!this.store.playback.playing) {
      const release = 1 - Math.exp(-dt / 0.16);
      for (let i = 0; i < BANDS; i++) {
        const next = this.levels[i] * (1 - release);
        this.levels[i] = next < 0.0005 ? 0 : next;
      }
    }

    this.draw();

    const anyNonZero = this.levels.some((v) => v > 0);
    if (!this.store.playback.playing && !anyNonZero) {
      this.running = false;
      this.rafId = null;
      return;
    }
    this.rafId = requestAnimationFrame(this.tick);
  };

  private draw(): void {
    const rect = this.root.getBoundingClientRect();
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));
    const dpr = Math.min(3, Math.max(1, window.devicePixelRatio || 1));

    if (this.canvas.width !== Math.floor(w * dpr) || this.canvas.height !== Math.floor(h * dpr)) {
      this.canvas.width = Math.floor(w * dpr);
      this.canvas.height = Math.floor(h * dpr);
    }

    const ctx = this.ctx;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const winBlock = findBlock(this.store.config, "window");
    const accent = resolveClassicAccent(
      this.store.config.accentColor,
      winBlock?.props.accent
    ).accent;
    const trackBg = "#120e0b";
    const muted = "#a89880";
    const tickColor = "#6e6254";

    const showLabels = h > 64;
    const labelH = showLabels ? 18 : 0;
    const barsH = Math.max(8, h - labelH);
    const gap = 4;
    const barW = Math.max(1, (w - gap * (BANDS - 1)) / BANDS);
    const minH = Math.min(6, barsH);

    ctx.font = '10px "Inter", "Segoe UI", system-ui, sans-serif';
    ctx.textBaseline = "top";
    let lastRight = -Infinity;

    for (let i = 0; i < BANDS; i++) {
      const x = i * (barW + gap);
      ctx.fillStyle = trackBg;
      ctx.fillRect(x, 0, barW, barsH);

      const lvl = Math.min(1, Math.max(0, this.levels[i]));
      const fillH = minH + (barsH - minH) * lvl;
      ctx.fillStyle = accent;
      ctx.fillRect(x, barsH - fillH, barW, fillH);

      if (showLabels) {
        const cx = x + barW * 0.5;
        const label = formatFreqLabel(bandCenterHz(i));
        const textW = ctx.measureText(label).width;
        const left = cx - textW * 0.5;
        if (left >= -2 && left + textW <= w + 2 && (i === 0 || left >= lastRight + 4)) {
          ctx.fillStyle = tickColor;
          ctx.fillRect(Math.round(cx), barsH + 1, 1, 2);
          ctx.fillStyle = muted;
          ctx.fillText(label, left, barsH + 4);
          lastRight = left + textW;
        }
      }
    }

    if (
      this.hoverBand !== null &&
      (this.store.settingsOpen || this.store.modal !== null || this.store.contextMenu !== null)
    ) {
      this.tooltip.style.display = "none";
      this.hoverBand = null;
    } else if (this.hoverBand !== null) {
      this.tooltip.style.left = `${this.hoverPos[0] + 12}px`;
      this.tooltip.style.top = `${this.hoverPos[1] - 26}px`;
    }
  }
}
