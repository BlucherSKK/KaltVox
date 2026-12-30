// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api } from "../api";
import { clock } from "../format";
import { iconSvg } from "../icons";
import type { AppStore } from "../state";

export class TransportComponent {
  private readonly store: AppStore;
  private readonly prevBtn: HTMLButtonElement;
  private readonly playBtn: HTMLButtonElement;
  private readonly nextBtn: HTMLButtonElement;
  private readonly volLabel: HTMLDivElement;
  private readonly remainEl: HTMLDivElement;
  private readonly totalEl: HTMLDivElement;
  private readonly seekBar: HTMLDivElement;
  private readonly seekFill: HTMLDivElement;
  private readonly volBar: HTMLDivElement;
  private readonly volFill: HTMLDivElement;
  private readonly volPctEl: HTMLDivElement;
  private draggingSeek = false;
  private draggingVol = false;
  private seekPreviewFrac = 0;
  private volPreview = 0.8;
  private lastPlaying: boolean | null = null;

  constructor(container: HTMLElement, store: AppStore) {
    this.store = store;

    const root = document.createElement("div");
    root.className = "kv-transport";

    const btns = document.createElement("div");
    btns.className = "kv-tr-buttons";

    const prevBtn = makeTrBtn("prev", "#f3e6d0", () => void api.prevTrack());
    this.prevBtn = prevBtn;
    this.playBtn = makeTrBtn("play", "var(--kv-accent)", () => void api.togglePlay());
    const nextBtn = makeTrBtn("next", "#f3e6d0", () => void api.nextTrack());
    this.nextBtn = nextBtn;
    btns.append(prevBtn, this.playBtn, nextBtn);

    const seekGroup = document.createElement("div");
    seekGroup.className = "kv-tr-seek-group";

    this.remainEl = document.createElement("div");
    this.remainEl.className = "kv-tr-time kv-tr-time-left";

    this.seekBar = document.createElement("div");
    this.seekBar.className = "kv-meter";
    this.seekBar.style.flex = "1 1 auto";
    this.seekBar.style.maxWidth = "620px";
    this.seekBar.style.minWidth = "48px";
    this.seekFill = document.createElement("div");
    this.seekFill.className = "kv-meter-fill";
    this.seekBar.appendChild(this.seekFill);

    this.totalEl = document.createElement("div");
    this.totalEl.className = "kv-tr-time kv-tr-time-right";
    seekGroup.append(this.remainEl, this.seekBar, this.totalEl);

    const volGroup = document.createElement("div");
    volGroup.className = "kv-tr-vol-group";

    const volLabel = document.createElement("div");
    this.volLabel = volLabel;
    volLabel.className = "kv-tr-vol-label";
    volLabel.textContent = store.t("volume_short");

    this.volBar = document.createElement("div");
    this.volBar.className = "kv-meter";
    this.volBar.style.width = "110px";
    this.volFill = document.createElement("div");
    this.volFill.className = "kv-meter-fill";
    this.volBar.appendChild(this.volFill);

    this.volPctEl = document.createElement("div");
    this.volPctEl.className = "kv-tr-vol-pct";
    volGroup.append(volLabel, this.volBar, this.volPctEl);

    root.append(btns, seekGroup, volGroup);
    container.innerHTML = "";
    container.appendChild(root);

    this.bindMeter(
      this.seekBar,
      (frac) => {
        this.draggingSeek = true;
        this.seekPreviewFrac = frac;
        this.seekFill.style.width = `${(frac * 100).toFixed(2)}%`;
        void api.seekFrac(frac);
      },
      () => {
        this.draggingSeek = false;
      }
    );

    this.bindMeter(
      this.volBar,
      (frac) => {
        this.draggingVol = true;
        this.volPreview = frac;
        this.volFill.style.width = `${(frac * 100).toFixed(2)}%`;
        this.volPctEl.textContent = `${Math.round(frac * 100)}%`;
        void api.previewVolume(frac);
      },
      () => {
        this.draggingVol = false;
        void api.commitVolume();
      }
    );

    this.render();
  }

  render(): void {
    this.prevBtn.title = this.store.t("tray_prev");
    this.playBtn.title = this.store.t("tray_play_pause");
    this.nextBtn.title = this.store.t("tray_next");
    this.volLabel.textContent = this.store.t("volume_short");
    const p = this.store.playback;
    if (this.lastPlaying !== p.playing) {
      this.lastPlaying = p.playing;
      this.playBtn.innerHTML = iconSvg(p.playing ? "pause" : "play", "var(--kv-accent)", 16);
    }

    const dur = p.durationSecs > 0 ? p.durationSecs : 0;
    const pos = this.draggingSeek ? this.seekPreviewFrac * dur : p.positionSecs;
    const remain = dur > 0 ? Math.max(0, dur - pos) : 0;
    const frac = dur > 0 ? Math.min(1, Math.max(0, pos / dur)) : 0;

    this.remainEl.textContent = `-${clock(remain)}`;
    this.totalEl.textContent = clock(dur);
    if (!this.draggingSeek) {
      this.seekFill.style.width = `${(frac * 100).toFixed(2)}%`;
    }

    const vol = this.draggingVol ? this.volPreview : p.volume;
    if (!this.draggingVol) {
      this.volFill.style.width = `${(Math.min(1, Math.max(0, vol)) * 100).toFixed(2)}%`;
      this.volPctEl.textContent = `${Math.round(vol * 100)}%`;
    }
  }

  private bindMeter(
    el: HTMLDivElement,
    onChange: (frac: number) => void,
    onEnd: () => void
  ): void {
    const fracFromEvent = (ev: PointerEvent) => {
      const rect = el.getBoundingClientRect();
      return Math.min(1, Math.max(0, (ev.clientX - rect.left) / Math.max(1, rect.width)));
    };
    el.addEventListener("pointerdown", (ev) => {
      if (ev.button !== 0) return;
      ev.preventDefault();
      el.setPointerCapture(ev.pointerId);
      onChange(fracFromEvent(ev));
    });
    el.addEventListener("pointermove", (ev) => {
      if (!el.hasPointerCapture(ev.pointerId)) return;
      onChange(fracFromEvent(ev));
    });
    el.addEventListener("pointerup", (ev) => {
      if (!el.hasPointerCapture(ev.pointerId)) return;
      el.releasePointerCapture(ev.pointerId);
      onEnd();
    });
    el.addEventListener("pointercancel", (ev) => {
      if (!el.hasPointerCapture(ev.pointerId)) return;
      el.releasePointerCapture(ev.pointerId);
      onEnd();
    });
  }
}

function makeTrBtn(
  icon: "prev" | "play" | "pause" | "next",
  color: string,
  onClick: () => void
): HTMLButtonElement {
  const btn = document.createElement("button");
  btn.className = "kv-icon-btn";
  btn.style.width = "32px";
  btn.style.height = "32px";
  btn.innerHTML = iconSvg(icon, color, 16);
  btn.addEventListener("click", onClick);
  return btn;
}
