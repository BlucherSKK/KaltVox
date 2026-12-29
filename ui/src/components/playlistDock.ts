// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { formatDurationSpan } from "../format";
import { iconSvg } from "../icons";
import type { AppStore } from "../state";

export class PlaylistDockComponent {
  private readonly container: HTMLElement;
  private readonly store: AppStore;
  private lastSignature = "";

  constructor(container: HTMLElement, store: AppStore) {
    this.container = container;
    this.store = store;
    this.render(true);
  }

  render(force = false): void {
    const lang = this.store.config.resolvedLanguage;
    const sel = this.store.library.selectedPlaylist;
    const list = sel !== null ? this.store.library.playlists[sel] : undefined;
    if (!list) {
      const emptySig = `empty:${lang}`;
      if (!force && this.lastSignature === emptySig) return;
      this.lastSignature = emptySig;
      const empty = document.createElement("div");
      empty.className = "kv-pl-dock-empty";
      empty.textContent = this.store.t("choose_playlist");
      this.container.innerHTML = "";
      this.container.appendChild(empty);
      return;
    }

    const first4 = list.entries.slice(0, 4);
    const sig = `${lang}:${this.store.library.coverGeneration}:${sel}:${list.name}:${list.entries.length}:${first4.join(",")}`;
    if (!force && sig === this.lastSignature) return;
    this.lastSignature = sig;

    let totalSecs = 0;
    for (const idx of list.entries) {
      totalSecs += this.store.trackAt(idx)?.durationSecs ?? 0;
    }

    const availW = this.container.clientWidth || 252;
    const cell = Math.min(126, Math.max(40, (availW - 26) / 2));

    const root = document.createElement("div");
    root.className = "kv-pl-dock";

    const collage = document.createElement("div");
    collage.className = "kv-pl-collage";
    collage.style.width = `${cell * 2 + 6}px`;
    collage.style.height = `${cell * 2 + 6}px`;

    for (let slot = 0; slot < 4; slot++) {
      const box = document.createElement("div");
      box.className = "kv-pl-collage-cell";
      const trackIdx = first4[slot];
      if (trackIdx !== undefined) {
        const img = document.createElement("img");
        img.dataset.coverTrack = String(trackIdx);
        img.alt = "";
        img.style.visibility = "hidden";
        img.addEventListener("load", () => {
          img.style.visibility = "visible";
        });
        img.addEventListener("error", () => {
          img.style.visibility = "hidden";
        });
        img.src = coverUrl(
          trackIdx,
          this.store.library.coverGeneration,
          this.store.coverRev(trackIdx)
        );
        if (img.complete && img.naturalWidth > 0) {
          img.style.visibility = "visible";
        }
        box.appendChild(img);
      }
      collage.appendChild(box);
    }

    const nameEl = document.createElement("div");
    nameEl.className = "kv-pl-dock-name";
    nameEl.textContent = list.name;
    nameEl.title = list.name;

    const metaEl = document.createElement("div");
    metaEl.className = "kv-pl-dock-meta";
    const span = formatDurationSpan(
      totalSecs,
      (m) => this.store.t("duration_mins", { m }),
      (h, m) => this.store.t("duration_hours_mins", { h, m })
    );
    metaEl.textContent = `${this.store.t("playlist_tracks_count", { count: list.entries.length })}  ·  ${span}`;

    const actions = document.createElement("div");
    actions.className = "kv-pl-dock-actions";

    const pencilBtn = document.createElement("button");
    pencilBtn.className = "kv-icon-btn";
    pencilBtn.style.width = "30px";
    pencilBtn.style.height = "30px";
    pencilBtn.innerHTML = iconSvg("pencil", "#f3e6d0", 14);

    const playBtn = document.createElement("button");
    playBtn.className = "kv-icon-btn kv-icon-btn-accent";
    playBtn.style.width = "40px";
    playBtn.style.height = "40px";
    playBtn.innerHTML = iconSvg("play", "#1c1208", 18);
    playBtn.addEventListener("click", () => {
      this.store.setCenterTab("chosen");
      void api.playRow(0);
    });

    const moreBtn = document.createElement("button");
    moreBtn.className = "kv-icon-btn";
    moreBtn.style.width = "30px";
    moreBtn.style.height = "30px";
    moreBtn.innerHTML = iconSvg("more", "#f3e6d0", 14);
    moreBtn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      const rect = moreBtn.getBoundingClientRect();
      this.store.setContextMenu({
        x: rect.left,
        y: rect.bottom,
        kind: {
          type: "playlistItem",
          playlistIndex: list.index,
          playlistName: list.name,
        },
        submenuOpen: false,
      });
    });

    actions.append(pencilBtn, playBtn, moreBtn);
    root.append(collage, nameEl, metaEl, actions);

    this.container.innerHTML = "";
    this.container.appendChild(root);
  }

  refreshCovers(updatedIndices: Set<number>): void {
    const imgs = this.container.querySelectorAll<HTMLImageElement>("img[data-cover-track]");
    for (const img of imgs) {
      const idx = Number(img.dataset.coverTrack);
      if (!updatedIndices.has(idx)) continue;
      const nextSrc = coverUrl(idx, this.store.library.coverGeneration, this.store.coverRev(idx));
      if (img.src !== nextSrc) {
        img.style.visibility = "hidden";
        img.src = nextSrc;
      }
    }
  }
}
