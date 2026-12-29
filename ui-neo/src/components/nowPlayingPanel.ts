// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { resolveNeoAccent } from "../accent";
import { coverUrl } from "../api";
import {
  authorLine,
  coverColor,
  hexToRgb,
  parseMetaBadges,
  sampleCoverRgb,
} from "../format";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";
import { VisualizerComponent } from "./visualizer";

export class NowPlayingPanelComponent {
  readonly element: HTMLElement;
  private readonly store: NeoStore;
  private readonly headTitleEl: HTMLDivElement;
  private readonly closeBtn: HTMLButtonElement;
  private readonly bodyEl: HTMLDivElement;
  private readonly artEl: HTMLDivElement;
  private readonly imgEl: HTMLImageElement;
  private readonly fallbackEl: HTMLDivElement;
  private readonly trackEl: HTMLDivElement;
  private readonly artistEl: HTMLDivElement;
  private readonly albumEl: HTMLDivElement;
  private readonly addBtn: HTMLButtonElement;
  private readonly editBtn: HTMLButtonElement;
  private readonly badgesEl: HTMLDivElement;
  private readonly vizTitleEl: HTMLSpanElement;
  private readonly vizOpenBtn: HTMLButtonElement;
  private readonly miniViz: VisualizerComponent;
  private currentTrackIdx: number | null = null;
  private currentCoverGen = -1;
  private currentRev = -1;

  constructor(store: NeoStore) {
    this.store = store;

    this.element = document.createElement("aside");
    this.element.className = "neo-right-panel";

    const head = document.createElement("div");
    head.className = "neo-rp-head";
    this.headTitleEl = document.createElement("div");
    this.headTitleEl.className = "neo-rp-title";
    this.closeBtn = document.createElement("button");
    this.closeBtn.type = "button";
    this.closeBtn.className = "neo-icon-btn";
    this.closeBtn.innerHTML = iconSvg("close", "currentColor", 14);
    this.closeBtn.addEventListener("click", () => this.store.toggleRightPanel());
    head.append(this.headTitleEl, this.closeBtn);

    this.bodyEl = document.createElement("div");
    this.bodyEl.className = "neo-rp-body";

    this.artEl = document.createElement("div");
    this.artEl.className = "neo-rp-art";
    this.imgEl = document.createElement("img");
    this.imgEl.className = "neo-fade-in-img";
    this.imgEl.alt = "";
    this.imgEl.style.display = "none";

    this.fallbackEl = document.createElement("div");
    this.fallbackEl.className = "neo-rp-art-fallback";
    this.fallbackEl.innerHTML = iconSvg("musicNote", "currentColor", 48);

    this.imgEl.addEventListener("load", () => {
      this.imgEl.style.display = "block";
      this.imgEl.classList.add("is-loaded");
      this.fallbackEl.style.display = "none";
      const sampled = sampleCoverRgb(this.imgEl);
      if (sampled && this.store.route.kind === "library") {
        this.store.setAmbientRgb(sampled);
      }
    });
    this.imgEl.addEventListener("error", () => {
      this.imgEl.style.display = "none";
      this.imgEl.classList.remove("is-loaded");
      this.fallbackEl.style.display = "flex";
    });
    this.artEl.append(this.imgEl, this.fallbackEl);

    const info = document.createElement("div");
    info.className = "neo-rp-info";
    const textWrap = document.createElement("div");
    textWrap.className = "neo-rp-text";
    this.trackEl = document.createElement("div");
    this.trackEl.className = "neo-rp-track";
    this.artistEl = document.createElement("div");
    this.artistEl.className = "neo-rp-artist";
    this.albumEl = document.createElement("div");
    this.albumEl.className = "neo-rp-album";
    textWrap.append(this.trackEl, this.artistEl, this.albumEl);

    const actions = document.createElement("div");
    actions.className = "neo-rp-actions";
    this.addBtn = document.createElement("button");
    this.addBtn.type = "button";
    this.addBtn.className = "neo-icon-btn";
    this.addBtn.innerHTML = iconSvg("plus", "currentColor", 16);
    this.addBtn.addEventListener("click", () => {
      const idx = this.store.playback.playingIndex;
      const track = idx !== null ? this.store.trackAt(idx) : undefined;
      if (!track || idx === null) return;
      this.store.setModal({ type: "pickPlaylist", tracks: [idx], title: track.title });
    });

    this.editBtn = document.createElement("button");
    this.editBtn.type = "button";
    this.editBtn.className = "neo-icon-btn";
    this.editBtn.innerHTML = iconSvg("edit", "currentColor", 15);
    this.editBtn.addEventListener("click", () => {
      const idx = this.store.playback.playingIndex;
      if (idx !== null) {
        this.store.setModal({ type: "editMetadata", trackIndex: idx });
      }
    });
    actions.append(this.addBtn, this.editBtn);
    info.append(textWrap, actions);

    this.badgesEl = document.createElement("div");
    this.badgesEl.className = "neo-rp-badges";

    const vizCard = document.createElement("div");
    vizCard.className = "neo-rp-viz-card";
    const vizHead = document.createElement("div");
    vizHead.className = "neo-rp-viz-head";
    this.vizTitleEl = document.createElement("span");
    this.vizOpenBtn = document.createElement("button");
    this.vizOpenBtn.type = "button";
    this.vizOpenBtn.className = "neo-icon-btn";
    this.vizOpenBtn.style.width = "24px";
    this.vizOpenBtn.style.height = "24px";
    this.vizOpenBtn.innerHTML = iconSvg("visualizer", "currentColor", 14);
    this.vizOpenBtn.addEventListener("click", () => this.store.navigate({ kind: "signal" }));
    vizHead.append(this.vizTitleEl, this.vizOpenBtn);

    const vizBox = document.createElement("div");
    vizBox.className = "neo-rp-viz-box";
    this.miniViz = new VisualizerComponent(store, true);
    vizBox.appendChild(this.miniViz.element);
    vizCard.append(vizHead, vizBox);

    this.bodyEl.append(this.artEl, info, this.badgesEl, vizCard);
    this.element.append(head, this.bodyEl);
    this.render(true);
  }

  render(forceCover = false): void {
    this.element.classList.toggle("is-closed", !this.store.rightPanelOpen);
    this.headTitleEl.textContent = this.store.t("panel_now_playing");
    this.closeBtn.title = this.store.t("window_close");
    this.addBtn.title = this.store.t("ctx_add_to_playlist");
    this.editBtn.title = this.store.t("ctx_edit_metadata");
    this.vizTitleEl.textContent = this.store.t("panel_signal");
    this.vizOpenBtn.title = this.store.t("tab_visualizer");

    if (this.store.rightPanelOpen) {
      this.miniViz.poke();
    } else {
      this.miniViz.stop();
    }

    const idx = this.store.playback.playingIndex;
    const track = idx !== null ? this.store.trackAt(idx) : undefined;
    this.addBtn.disabled = !track;
    this.editBtn.disabled = !track;
    const inAnyPlaylist =
      idx !== null && this.store.library.playlists.some((pl) => pl.entries.includes(idx));
    this.addBtn.classList.toggle("is-active", inAnyPlaylist);

    if (!this.store.playback.libraryReady && !track) {
      this.trackEl.innerHTML = `<div class="neo-skeleton" style="height:20px;width:78%"></div>`;
      this.artistEl.innerHTML = `<div class="neo-skeleton" style="height:14px;width:54%;margin-top:6px"></div>`;
      this.albumEl.textContent = "";
      this.badgesEl.innerHTML = "";
      this.fallbackEl.style.background = "#202020";
      this.fallbackEl.style.display = "flex";
      this.imgEl.style.display = "none";
      return;
    }

    this.trackEl.textContent = track ? track.title : this.store.t("nothing_playing");
    this.trackEl.title = track ? track.title : "";
    this.artistEl.textContent = track ? authorLine(track.artist, this.store.t("unknown_artist")) : "";
    this.albumEl.textContent = track ? track.album : "";

    this.badgesEl.innerHTML = "";
    if (track && track.metaLine) {
      for (const b of parseMetaBadges(track.metaLine)) {
        const span = document.createElement("span");
        span.className = "neo-badge";
        span.textContent = b;
        this.badgesEl.appendChild(span);
      }
    }

    const coverGen = this.store.library.coverGeneration;
    const rev = idx !== null ? this.store.coverRev(idx) : 0;
    if (!track) {
      this.fallbackEl.style.background = "";
    }
    if (
      !forceCover &&
      idx === this.currentTrackIdx &&
      coverGen === this.currentCoverGen &&
      rev === this.currentRev
    ) {
      return;
    }
    this.currentTrackIdx = idx;
    this.currentCoverGen = coverGen;
    this.currentRev = rev;

    const accentPreset = resolveNeoAccent(this.store.config.accentColor);
    if (track && idx !== null) {
      const bgHex = coverColor(track.path);
      this.fallbackEl.style.background = `linear-gradient(145deg, ${bgHex} 0%, #141414 100%)`;
      const nextSrc = coverUrl(idx, coverGen, rev);
      if (this.imgEl.src !== nextSrc) {
        this.imgEl.classList.remove("is-loaded");
        this.imgEl.style.display = "none";
        this.fallbackEl.style.display = "flex";
        this.imgEl.src = nextSrc;
      } else if (this.imgEl.complete && this.imgEl.naturalWidth > 0) {
        this.imgEl.style.display = "block";
        this.imgEl.classList.add("is-loaded");
        this.fallbackEl.style.display = "none";
      }
      if (this.store.route.kind === "library") {
        this.store.setAmbientRgb(hexToRgb(bgHex));
      }
    } else {
      this.imgEl.removeAttribute("src");
      this.imgEl.style.display = "none";
      this.imgEl.classList.remove("is-loaded");
      this.fallbackEl.style.display = "flex";
      if (this.store.route.kind === "library") {
        this.store.setAmbientRgb(accentPreset.ambientRgb);
      }
    }
  }

  redrawViz(): void {
    this.miniViz.redraw();
  }

  refreshCovers(updatedIndices: Set<number>): void {
    if (this.currentTrackIdx === null) return;
    if (!updatedIndices.has(this.currentTrackIdx) && this.imgEl.style.display === "block") return;
    this.render(true);
  }
}
