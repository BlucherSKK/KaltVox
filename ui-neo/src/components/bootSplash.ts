// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import {
  asciiDonut,
  DONUT_BASE_FONT,
  DONUT_COLS,
  DONUT_MIN_FONT,
  DONUT_ROWS,
} from "../donut";

/** Full-window Neo background and spinning donut, shown while the library cache is read. */
export class BootSplash {
  readonly element: HTMLDivElement;
  private readonly wrap: HTMLDivElement;
  private readonly donutEl: HTMLPreElement;
  private rafId: number | null = null;
  private active = false;
  private leaving = false;
  private readonly startTime = performance.now();

  constructor(ambientRgb: [number, number, number]) {
    this.element = document.createElement("div");
    this.element.className = "neo-boot-splash";
    this.setAmbient(ambientRgb);

    const ambient = document.createElement("div");
    ambient.className = "neo-boot-splash-ambient";

    this.wrap = document.createElement("div");
    this.wrap.className = "neo-scan-donut-wrap";

    this.donutEl = document.createElement("pre");
    this.donutEl.className = "neo-scan-donut";
    this.wrap.appendChild(this.donutEl);

    this.element.append(ambient, this.wrap);
  }

  setAmbient(rgb: [number, number, number]): void {
    this.element.style.setProperty("--neo-ambient-rgb", `${rgb[0]}, ${rgb[1]}, ${rgb[2]}`);
  }

  start(): void {
    if (this.active) return;
    this.active = true;
    this.tick();
  }

  /** Fade the splash out so the shell underneath shows through, then remove it. */
  leave(): void {
    if (this.leaving) return;
    this.leaving = true;
    this.element.classList.add("is-leaving");

    const done = (): void => {
      this.stop();
      this.element.remove();
    };
    const timer = window.setTimeout(done, 700);
    this.element.addEventListener(
      "transitionend",
      (ev) => {
        if (ev.propertyName !== "opacity") return;
        window.clearTimeout(timer);
        done();
      },
      { once: true }
    );
  }

  private stop(): void {
    this.active = false;
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  private tick = (): void => {
    if (!this.active) return;
    const elapsed = (performance.now() - this.startTime) / 1000;
    const wrapW = this.wrap.clientWidth || 520;
    const wrapH = this.wrap.clientHeight || 320;
    const charWFactor = 0.62;
    const charHFactor = 1.05;
    const fitW = (wrapW - 12) / (DONUT_COLS * charWFactor);
    const fitH = (wrapH - 12) / (DONUT_ROWS * charHFactor);
    const fontSize = Math.min(DONUT_BASE_FONT + 4, Math.max(DONUT_MIN_FONT, Math.min(fitW, fitH)));
    this.donutEl.style.fontSize = `${fontSize.toFixed(1)}px`;
    this.donutEl.textContent = asciiDonut(elapsed, charHFactor / charWFactor);
    this.rafId = requestAnimationFrame(this.tick);
  };
}
