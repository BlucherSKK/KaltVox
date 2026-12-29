// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { resolveNeoAccent } from "../accent";
import { api } from "../api";
import { BANDS, bandCenterHz, formatFreqLabel, formatFreqTooltip } from "../format";
import type { NeoStore } from "../state";

export class VisualizerComponent {
  readonly element: HTMLDivElement;
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly tooltip: HTMLDivElement;
  private readonly store: NeoStore;
  private readonly compact: boolean;
  private readonly levels = new Float32Array(BANDS);
  private readonly peaks = new Float32Array(BANDS);
  private lastFrame = 0;
  private rafId: number | null = null;
  private running = false;
  private fetching = false;
  private hoverBand: number | null = null;
  private hoverPos: [number, number] = [0, 0];
  private resizeObserver: ResizeObserver | null = null;

  constructor(store: NeoStore, compact = false) {
    this.store = store;
    this.compact = compact;

    this.element = document.createElement("div");
    this.element.className = "neo-viz";

    this.canvas = document.createElement("canvas");
    const ctx = this.canvas.getContext("2d");
    if (!ctx) throw new Error("2D canvas unavailable");
    this.ctx = ctx;
    this.element.appendChild(this.canvas);

    this.tooltip = document.createElement("div");
    this.tooltip.className = "neo-viz-tooltip";
    document.body.appendChild(this.tooltip);

    this.canvas.addEventListener("mousemove", (ev) => {
      if (this.compact) return;
      const overlay =
        this.store.settingsOpen || this.store.modal !== null || this.store.contextMenu !== null;
      if (overlay) {
        this.hoverBand = null;
        this.tooltip.style.display = "none";
        return;
      }
      const rect = this.canvas.getBoundingClientRect();
      const showLabels = rect.height > 84;
      const barsBottom = showLabels ? rect.height - 20 : rect.height;
      const relX = ev.clientX - rect.left;
      const relY = ev.clientY - rect.top;
      if (relY < 0 || relY > barsBottom || relX < 0 || relX > rect.width) {
        this.hoverBand = null;
        this.tooltip.style.display = "none";
        return;
      }
      const gap = 5;
      const barW = Math.max(1, (rect.width - gap * (BANDS - 1)) / BANDS);
      const band = Math.min(BANDS - 1, Math.max(0, Math.floor(relX / (barW + gap))));
      this.hoverBand = band;
      this.hoverPos = [ev.clientX, ev.clientY];
      this.tooltip.textContent = formatFreqTooltip(bandCenterHz(band));
      this.tooltip.style.left = `${ev.clientX + 12}px`;
      this.tooltip.style.top = `${ev.clientY - 30}px`;
      this.tooltip.style.display = "block";
    });

    this.canvas.addEventListener("mouseleave", () => {
      this.hoverBand = null;
      this.tooltip.style.display = "none";
    });

    if (typeof ResizeObserver !== "undefined") {
      this.resizeObserver = new ResizeObserver(() => {
        this.draw();
      });
      this.resizeObserver.observe(this.element);
    }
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
    if (!this.running) this.start();
  }

  redraw(): void {
    this.draw();
  }

  destroy(): void {
    this.stop();
    this.resizeObserver?.disconnect();
    this.resizeObserver = null;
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
          const attack = 1 - Math.exp(-dt / 0.025);
          const release = 1 - Math.exp(-dt / 0.15);
          const peakDrop = dt * 0.48;
          for (let i = 0; i < BANDS; i++) {
            const tgt = res.playing ? res.levels[i] ?? 0 : 0;
            const cur = this.levels[i];
            const alpha = tgt > cur ? attack : release;
            const next = cur + (tgt - cur) * alpha;
            this.levels[i] = next < 0.0005 ? 0 : next;
            if (this.levels[i] >= this.peaks[i]) {
              this.peaks[i] = this.levels[i];
            } else {
              this.peaks[i] = Math.max(0, this.peaks[i] - peakDrop);
            }
          }
        })
        .catch(() => {})
        .finally(() => {
          this.fetching = false;
        });
    } else if (!this.store.playback.playing) {
      const release = 1 - Math.exp(-dt / 0.15);
      const peakDrop = dt * 0.55;
      for (let i = 0; i < BANDS; i++) {
        const next = this.levels[i] * (1 - release);
        this.levels[i] = next < 0.0005 ? 0 : next;
        this.peaks[i] = Math.max(this.levels[i], this.peaks[i] - peakDrop);
      }
    }

    this.draw();

    const anyNonZero = this.levels.some((v) => v > 0) || this.peaks.some((v) => v > 0.002);
    if (!this.store.playback.playing && !anyNonZero) {
      this.running = false;
      this.rafId = null;
      return;
    }
    this.rafId = requestAnimationFrame(this.tick);
  };

  /** Compact view under the track draws half the bands, pairing neighbours. */
  private barValue(src: Float32Array, bar: number): number {
    if (!this.compact) return src[bar] ?? 0;
    const a = src[bar * 2] ?? 0;
    const b = src[bar * 2 + 1] ?? 0;
    return Math.max(a, b);
  }

  private draw(): void {
    const rect = this.element.getBoundingClientRect();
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

    const showLabels = !this.compact && h > 84;
    const labelH = showLabels ? 20 : 0;
    const barsH = Math.max(8, h - labelH);
    const gap = this.compact ? 2 : 5;
    const bars = this.compact ? BANDS / 2 : BANDS;
    const barW = Math.max(1, (w - gap * (bars - 1)) / bars);
    const minH = Math.min(this.compact ? 3 : 5, barsH);
    const radius = Math.min(barW * 0.5, this.compact ? 2 : 4);

    const accentPreset = resolveNeoAccent(this.store.config.accentColor);
    const grad = ctx.createLinearGradient(0, barsH, 0, 0);
    grad.addColorStop(0, accentPreset.dark);
    grad.addColorStop(0.55, accentPreset.accent);
    grad.addColorStop(1, accentPreset.light);

    ctx.font = '10px "Inter", "Cantarell", system-ui, sans-serif';
    ctx.textBaseline = "top";
    let lastRight = -Infinity;

    for (let i = 0; i < bars; i++) {
      const x = i * (barW + gap);
      ctx.fillStyle = "rgba(255, 255, 255, 0.05)";
      roundBar(ctx, x, 0, barW, barsH, radius);
      ctx.fill();

      const lvl = Math.min(1, Math.max(0, this.barValue(this.levels, i)));
      const fillH = minH + (barsH - minH) * lvl;
      ctx.fillStyle = grad;
      roundBar(ctx, x, barsH - fillH, barW, fillH, radius);
      ctx.fill();

      const pk = Math.min(1, Math.max(0, this.barValue(this.peaks, i)));
      if (pk > 0.03) {
        const pkY = Math.max(0, barsH - (minH + (barsH - minH) * pk) - 2);
        ctx.fillStyle = "rgba(255, 255, 255, 0.72)";
        ctx.fillRect(x, pkY, barW, this.compact ? 1.5 : 2);
      }

      if (showLabels) {
        const cx = x + barW * 0.5;
        const label = formatFreqLabel(bandCenterHz(i));
        const textW = ctx.measureText(label).width;
        const left = cx - textW * 0.5;
        if (left >= -2 && left + textW <= w + 2 && (i === 0 || left >= lastRight + 6)) {
          ctx.fillStyle = "rgba(255, 255, 255, 0.45)";
          ctx.fillText(label, left, barsH + 5);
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
      this.tooltip.style.top = `${this.hoverPos[1] - 30}px`;
    }
  }
}

function roundBar(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number
): void {
  const rad = Math.min(r, w * 0.5, h * 0.5);
  ctx.beginPath();
  ctx.moveTo(x + rad, y);
  ctx.lineTo(x + w - rad, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + rad);
  ctx.lineTo(x + w, y + h);
  ctx.lineTo(x, y + h);
  ctx.lineTo(x, y + rad);
  ctx.quadraticCurveTo(x, y, x + rad, y);
  ctx.closePath();
}
