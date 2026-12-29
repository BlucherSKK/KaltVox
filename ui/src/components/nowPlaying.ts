// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { coverColor } from "../format";
import { iconSvg } from "../icons";
import type { AppStore } from "../state";

export class NowPlayingComponent {
  private readonly container: HTMLElement;
  private readonly store: AppStore;
  private readonly artEl: HTMLDivElement;
  private readonly imgEl: HTMLImageElement;
  private readonly swatchEl: HTMLDivElement;
  private readonly titleEl: HTMLDivElement;
  private readonly metaEl: HTMLDivElement;
  private readonly addBtn: HTMLButtonElement;
  private currentTrackIdx: number | null = null;
  private currentCoverGen = -1;
  private currentRev = -1;

  constructor(container: HTMLElement, store: AppStore) {
    this.container = container;
    this.store = store;

    const root = document.createElement("div");
    root.className = "kv-np";

    this.artEl = document.createElement("div");
    this.artEl.className = "kv-np-art";

    this.imgEl = document.createElement("img");
    this.imgEl.alt = "";
    this.imgEl.style.display = "none";

    this.swatchEl = document.createElement("div");
    this.swatchEl.className = "kv-np-swatch";

    this.imgEl.addEventListener("load", () => {
      this.imgEl.style.display = "block";
      this.swatchEl.style.display = "none";
    });
    this.imgEl.addEventListener("error", () => {
      this.imgEl.style.display = "none";
      this.swatchEl.style.display = "block";
    });

    this.artEl.append(this.imgEl, this.swatchEl);

    this.titleEl = document.createElement("div");
    this.titleEl.className = "kv-np-title";

    this.metaEl = document.createElement("div");
    this.metaEl.className = "kv-np-meta";

    const addBtn = document.createElement("button");
    this.addBtn = addBtn;
    addBtn.className = "kv-icon-btn kv-np-add";
    addBtn.style.width = "28px";
    addBtn.style.height = "28px";
    addBtn.title = store.t("add_to_selected_playlist");
    addBtn.innerHTML = iconSvg("plus", "#f3e6d0", 14);
    addBtn.addEventListener("click", () => void api.addPlaying());

    root.append(this.artEl, this.titleEl, this.metaEl, addBtn);
    this.container.innerHTML = "";
    this.container.appendChild(root);

    this.resize();
    this.render(true);
  }

  resize(): void {
    const availW = this.container.clientWidth || 260;
    const side = Math.min(240, Math.max(80, availW - 16));
    this.artEl.style.width = `${side}px`;
    this.artEl.style.height = `${side}px`;
  }

  render(forceCover = false): void {
    this.addBtn.title = this.store.t("add_to_selected_playlist");
    const idx = this.store.playback.playingIndex;
    const track = idx !== null ? this.store.trackAt(idx) : undefined;
    const title = track ? track.title : this.store.t("nothing_playing");
    const meta = track ? track.metaLine : "";
    this.titleEl.textContent = title;
    this.titleEl.title = title;
    this.metaEl.textContent = meta;

    const coverGen = this.store.library.coverGeneration;
    const rev = idx !== null ? this.store.coverRev(idx) : 0;

    if (!forceCover && idx === this.currentTrackIdx && coverGen === this.currentCoverGen && rev === this.currentRev) {
      return;
    }

    this.currentTrackIdx = idx;
    this.currentCoverGen = coverGen;
    this.currentRev = rev;

    this.swatchEl.style.background = track ? coverColor(track.path) : "#e07a5f";
    if (track && idx !== null) {
      const nextSrc = coverUrl(idx, coverGen, rev);
      if (this.imgEl.src !== nextSrc) {
        this.imgEl.style.display = "none";
        this.swatchEl.style.display = "block";
        this.imgEl.src = nextSrc;
      } else if (this.imgEl.complete && this.imgEl.naturalWidth > 0) {
        this.imgEl.style.display = "block";
        this.swatchEl.style.display = "none";
      }
    } else {
      this.imgEl.removeAttribute("src");
      this.imgEl.style.display = "none";
      this.swatchEl.style.display = "block";
    }
  }

  refreshCovers(updatedIndices: Set<number>): void {
    if (this.currentTrackIdx === null) return;
    if (!updatedIndices.has(this.currentTrackIdx) && this.imgEl.style.display === "block") return;
    this.render(true);
  }
}
