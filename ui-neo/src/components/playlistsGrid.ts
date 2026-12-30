// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { mountCollage } from "../coverArt";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";

export class PlaylistsGridComponent {
  readonly element: HTMLDivElement;
  private readonly store: NeoStore;
  private readonly titleEl: HTMLDivElement;
  private readonly inputEl: HTMLInputElement;
  private readonly createBtn: HTMLButtonElement;
  private readonly gridWrap: HTMLDivElement;

  constructor(store: NeoStore) {
    this.store = store;

    this.element = document.createElement("div");
    this.element.className = "neo-scroll";

    const head = document.createElement("div");
    head.className = "neo-section-head";
    this.titleEl = document.createElement("div");
    this.titleEl.className = "neo-section-title";
    head.appendChild(this.titleEl);

    const form = document.createElement("div");
    form.className = "neo-pl-form";
    this.inputEl = document.createElement("input");
    this.inputEl.type = "text";
    this.inputEl.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter") void this.submit();
    });
    this.createBtn = document.createElement("button");
    this.createBtn.type = "button";
    this.createBtn.className = "neo-btn neo-btn-primary";
    this.createBtn.addEventListener("click", () => void this.submit());
    form.append(this.inputEl, this.createBtn);

    this.gridWrap = document.createElement("div");
    this.element.append(head, form, this.gridWrap);
    this.render();
  }

  render(): void {
    this.titleEl.textContent = this.store.t("tab_playlists");
    this.inputEl.placeholder = this.store.t("new_playlist_placeholder");
    this.createBtn.textContent = this.store.t("create");

    const q = this.store.searchQuery.trim().toLowerCase();
    const lists = this.store.library.playlists.filter((p) =>
      q ? p.name.toLowerCase().includes(q) : true
    );

    if (lists.length === 0) {
      this.gridWrap.innerHTML = "";
      const empty = document.createElement("div");
      empty.className = "neo-empty-inline";
      empty.textContent = this.store.t("no_playlists");
      this.gridWrap.appendChild(empty);
      return;
    }

    const grid = document.createElement("div");
    grid.className = "neo-card-grid";
    const coverGen = this.store.library.coverGeneration;

    for (const p of lists) {
      const card = document.createElement("div");
      card.className = "neo-card";

      const art = document.createElement("div");
      art.className = "neo-card-art";
      mountCollage(
        art,
        p.entries,
        coverGen,
        (tIdx) => this.store.coverRev(tIdx),
        p.name,
        40,
        undefined,
        this.store.config.thumbBlur
      );

      const playFab = document.createElement("button");
      playFab.type = "button";
      playFab.className = "neo-card-play";
      playFab.title = this.store.t("ctx_play");
      playFab.innerHTML = iconSvg("play", "currentColor", 18);
      playFab.addEventListener("click", (ev) => {
        ev.stopPropagation();
        void api.playPlaylist(p.index);
        this.store.navigate({ kind: "playlist", index: p.index });
      });
      art.appendChild(playFab);

      const title = document.createElement("div");
      title.className = "neo-card-title";
      title.textContent = p.name;
      title.title = p.name;

      const sub = document.createElement("div");
      sub.className = "neo-card-sub";
      sub.textContent = this.store.t("playlist_tracks_count", { count: p.entries.length });

      card.append(art, title, sub);
      card.addEventListener("click", () => {
        void api.selectPlaylist(p.index);
        this.store.navigate({ kind: "playlist", index: p.index });
      });
      card.addEventListener("contextmenu", (ev) => {
        ev.preventDefault();
        this.store.setContextMenu({
          x: ev.clientX,
          y: ev.clientY,
          kind: {
            type: "playlistItem",
            playlistIndex: p.index,
            playlistName: p.name,
          },
          submenuOpen: false,
        });
      });
      grid.appendChild(card);
    }

    this.gridWrap.innerHTML = "";
    this.gridWrap.appendChild(grid);
  }

  refreshCovers(updatedIndices: Set<number>): void {
    const imgs = this.gridWrap.querySelectorAll<HTMLImageElement>("img[data-cover-track]");
    for (const img of imgs) {
      const idx = Number(img.dataset.coverTrack);
      if (!updatedIndices.has(idx)) continue;
      const nextSrc = coverUrl(idx, this.store.library.coverGeneration, this.store.coverRev(idx));
      if (img.src !== nextSrc) {
        img.classList.remove("is-loaded");
        img.previousElementSibling?.classList.remove("is-hidden");
        img.src = nextSrc;
      }
    }
  }

  private async submit(): Promise<void> {
    const name = this.inputEl.value.trim();
    if (!name) return;
    this.store.pendingPlaylistName = name;
    try {
      await api.createPlaylist(name);
      this.inputEl.value = "";
    } catch {
      this.store.pendingPlaylistName = null;
    }
  }
}
