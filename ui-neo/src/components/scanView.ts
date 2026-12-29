// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import {
  asciiDonut,
  DONUT_BASE_FONT,
  DONUT_COLS,
  DONUT_MIN_FONT,
  DONUT_ROWS,
} from "../donut";
import type { NeoStore } from "../state";

export class ScanViewComponent {
  readonly element: HTMLDivElement;
  private readonly titleEl: HTMLDivElement;
  private readonly donutWrap: HTMLDivElement;
  private readonly donutEl: HTMLPreElement;
  private readonly barFill: HTMLDivElement;
  private readonly captionEl: HTMLDivElement;
  private readonly store: NeoStore;
  private rafId: number | null = null;
  private active = false;
  private startTime = performance.now();

  constructor(store: NeoStore) {
    this.store = store;

    this.element = document.createElement("div");
    this.element.className = "neo-scan";

    this.titleEl = document.createElement("div");
    this.titleEl.className = "neo-scan-title";

    this.donutWrap = document.createElement("div");
    this.donutWrap.className = "neo-scan-donut-wrap";

    this.donutEl = document.createElement("pre");
    this.donutEl.className = "neo-scan-donut";
    this.donutWrap.appendChild(this.donutEl);

    const bar = document.createElement("div");
    bar.className = "neo-scan-bar";
    this.barFill = document.createElement("div");
    this.barFill.className = "neo-scan-bar-fill";
    bar.appendChild(this.barFill);

    this.captionEl = document.createElement("div");
    this.captionEl.className = "neo-scan-caption";

    this.element.append(this.titleEl, this.donutWrap, bar, this.captionEl);
  }

  start(): void {
    if (this.active) return;
    this.active = true;
    this.startTime = performance.now();
    this.tick();
  }

  stop(): void {
    this.active = false;
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  private tick = (): void => {
    if (!this.active) return;
    const elapsed = (performance.now() - this.startTime) / 1000;
    const mode = this.store.config.donutTestMode;

    let topLabel = this.store.t("reading_cache");
    let progress: [number, number] | null = null;

    if (mode === "scan") {
      topLabel = this.store.t("scanning");
      progress = [Math.floor(elapsed * 40) % 401, 400];
    } else if (mode === "cache") {
      topLabel = this.store.t("reading_cache");
      progress = null;
    } else {
      const sp = this.store.playback.scanProgress;
      if (sp && sp[1] > 0) {
        topLabel = this.store.t("scanning");
        progress = sp;
      }
    }

    this.titleEl.textContent = topLabel;
    this.captionEl.textContent = progress
      ? this.store.t("scan_progress", { done: progress[0], total: progress[1] })
      : this.store.t("reading_cache");

    if (progress) {
      const frac = Math.min(1, Math.max(0, progress[0] / progress[1]));
      this.barFill.style.left = "0%";
      this.barFill.style.width = `${(frac * 100).toFixed(2)}%`;
    } else {
      const t = Math.sin(elapsed * 0.9) * 0.5 + 0.5;
      this.barFill.style.width = "28%";
      this.barFill.style.left = `${(t * 72).toFixed(2)}%`;
    }

    const wrapW = this.donutWrap.clientWidth || 360;
    const wrapH = this.donutWrap.clientHeight || 260;
    const charWFactor = 0.62;
    const charHFactor = 1.05;
    const fitW = (wrapW - 12) / (DONUT_COLS * charWFactor);
    const fitH = (wrapH - 12) / (DONUT_ROWS * charHFactor);
    const fontSize = Math.min(DONUT_BASE_FONT + 2, Math.max(DONUT_MIN_FONT, Math.min(fitW, fitH)));
    this.donutEl.style.fontSize = `${fontSize.toFixed(1)}px`;
    this.donutEl.textContent = asciiDonut(elapsed, charHFactor / charWFactor);

    this.rafId = requestAnimationFrame(this.tick);
  };
}
