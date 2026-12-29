// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import {
  asciiDonut,
  DONUT_BASE_FONT,
  DONUT_COLS,
  DONUT_MIN_FONT,
  DONUT_ROWS,
} from "../donut";
import type { AppStore } from "../state";

export class ScanViewComponent {
  private readonly root: HTMLDivElement;
  private readonly titleEl: HTMLDivElement;
  private readonly donutWrap: HTMLDivElement;
  private readonly donutEl: HTMLPreElement;
  private readonly barFill: HTMLDivElement;
  private readonly captionEl: HTMLDivElement;
  private readonly store: AppStore;
  private rafId: number | null = null;
  private active = false;
  private startTime = performance.now();

  constructor(store: AppStore) {
    this.store = store;

    this.root = document.createElement("div");
    this.root.className = "kv-scan";

    this.titleEl = document.createElement("div");
    this.titleEl.className = "kv-scan-title";

    this.donutWrap = document.createElement("div");
    this.donutWrap.className = "kv-scan-donut-wrap";

    this.donutEl = document.createElement("pre");
    this.donutEl.className = "kv-scan-donut";
    this.donutWrap.appendChild(this.donutEl);

    const bar = document.createElement("div");
    bar.className = "kv-scan-bar";
    this.barFill = document.createElement("div");
    this.barFill.className = "kv-scan-bar-fill";
    bar.appendChild(this.barFill);

    this.captionEl = document.createElement("div");
    this.captionEl.className = "kv-scan-caption";

    this.root.append(this.titleEl, this.donutWrap, bar, this.captionEl);
  }

  get element(): HTMLElement {
    return this.root;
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
      this.barFill.style.left = "1px";
      this.barFill.style.width = `calc(${(frac * 100).toFixed(2)}% - 2px)`;
    } else {
      const t = Math.sin(elapsed * 0.7) * 0.5 + 0.5;
      this.barFill.style.width = "25%";
      this.barFill.style.left = `${(t * 75).toFixed(2)}%`;
    }

    const wrapW = this.donutWrap.clientWidth || 320;
    const wrapH = this.donutWrap.clientHeight || 240;
    const charWFactor = 0.62;
    const charHFactor = 1.05;
    const fitW = (wrapW - 8) / (DONUT_COLS * charWFactor);
    const fitH = (wrapH - 8) / (DONUT_ROWS * charHFactor);
    const fontSize = Math.min(DONUT_BASE_FONT, Math.max(DONUT_MIN_FONT, Math.min(fitW, fitH)));
    this.donutEl.style.fontSize = `${fontSize.toFixed(1)}px`;
    const aspect = charHFactor / charWFactor;
    this.donutEl.textContent = asciiDonut(elapsed, aspect);

    this.rafId = requestAnimationFrame(this.tick);
  };
}
