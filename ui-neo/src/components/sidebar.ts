// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { mountCollage } from "../coverArt";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";

export class SidebarComponent {
  readonly element: HTMLElement;
  private readonly store: NeoStore;
  private readonly titleTextEl: HTMLSpanElement;
  private readonly addBtn: HTMLButtonElement;
  private readonly createWrap: HTMLDivElement;
  private readonly createInput: HTMLInputElement;
  private readonly createBtn: HTMLButtonElement;
  private readonly listEl: HTMLDivElement;
  private createOpen = false;
  private lastSig = "";

  constructor(store: NeoStore) {
    this.store = store;

    const root = document.createElement("aside");
    root.className = "neo-sidebar";
    this.element = root;

    const head = document.createElement("div");
    head.className = "neo-sidebar-head";

    const titleBtn = document.createElement("button");
    titleBtn.type = "button";
    titleBtn.className = "neo-sidebar-title-btn";
    titleBtn.innerHTML = iconSvg("library", "currentColor", 20);
    this.titleTextEl = document.createElement("span");
    this.titleTextEl.className = "neo-sidebar-title-text";
    titleBtn.appendChild(this.titleTextEl);
    titleBtn.addEventListener("click", () => this.store.toggleSidebar());

    this.addBtn = document.createElement("button");
    this.addBtn.type = "button";
    this.addBtn.className = "neo-icon-btn neo-sidebar-add-btn";
    this.addBtn.innerHTML = iconSvg("plus", "currentColor", 16);
    this.addBtn.addEventListener("click", () => {
      this.createOpen = !this.createOpen;
      this.createWrap.classList.toggle("is-open", this.createOpen);
      if (this.createOpen) {
        setTimeout(() => this.createInput.focus(), 60);
      }
    });

    head.append(titleBtn, this.addBtn);

    this.createWrap = document.createElement("div");
    this.createWrap.className = "neo-sidebar-create";

    this.createInput = document.createElement("input");
    this.createInput.type = "text";
    this.createInput.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter") void this.submitPlaylist();
      if (ev.key === "Escape") {
        this.createOpen = false;
        this.createWrap.classList.remove("is-open");
      }
    });

    this.createBtn = document.createElement("button");
    this.createBtn.type = "button";
    this.createBtn.className = "neo-btn neo-btn-primary";
    this.createBtn.addEventListener("click", () => void this.submitPlaylist());
    this.createWrap.append(this.createInput, this.createBtn);

    this.listEl = document.createElement("div");
    this.listEl.className = "neo-sidebar-list";

    root.append(head, this.createWrap, this.listEl);
    this.render(true);
  }

  private async submitPlaylist(): Promise<void> {
    const name = this.createInput.value.trim();
    if (!name) return;
    this.store.pendingPlaylistName = name;
    try {
      await api.createPlaylist(name);
      this.createInput.value = "";
      this.createOpen = false;
      this.createWrap.classList.remove("is-open");
    } catch {
      this.store.pendingPlaylistName = null;
    }
  }

  render(force = false): void {
    this.element.classList.toggle("is-collapsed", this.store.sidebarCollapsed);
    this.titleTextEl.textContent = this.store.t("tab_playlists");
    this.addBtn.title = this.store.t("new_playlist_placeholder");
    this.createInput.placeholder = this.store.t("new_playlist_placeholder");
    this.createBtn.textContent = this.store.t("create");

    const route = this.store.route;
    const lang = this.store.config.resolvedLanguage;
    const ready = this.store.playback.libraryReady;
    const playingIdx = this.store.playback.playingIndex;
    const playing = this.store.playback.playing;
    const plSig = this.store.library.playlists
      .map((p) => `${p.index}:${p.name}:${p.entries.length}:${p.entries.slice(0, 4).join(",")}`)
      .join("|");
    const routeSig =
      route.kind === "playlist"
        ? `pl:${route.index}`
        : route.kind === "album"
          ? `al:${route.artist}:${route.album}`
          : route.kind;
    const blur = this.store.config.thumbBlur;
    const sig = `${lang}:${ready}:${routeSig}:${this.store.library.coverGeneration}:${this.store.library.tracks.length}:${playingIdx}:${playing}:${blur}:${plSig}`;
    if (!force && sig === this.lastSig) return;
    this.lastSig = sig;

    const frag = document.createDocumentFragment();

    // Pinned All Tracks item
    const allRow = document.createElement("div");
    allRow.className = `neo-lib-item${route.kind === "library" ? " is-active" : ""}`;
    allRow.title = this.store.t("tab_library");
    const allArt = document.createElement("div");
    allArt.className = "neo-lib-art neo-lib-art-all";
    allArt.innerHTML = iconSvg("musicNote", "currentColor", 20);
    const allText = document.createElement("div");
    allText.className = "neo-lib-item-text";
    const allName = document.createElement("div");
    allName.className = "neo-lib-item-name";
    allName.textContent = this.store.t("tab_library");
    const allSub = document.createElement("div");
    allSub.className = "neo-lib-item-sub";
    allSub.textContent = this.store.t("playlist_tracks_count", {
      count: this.store.library.tracks.length,
    });
    allText.append(allName, allSub);
    allRow.append(allArt, allText);
    allRow.addEventListener("click", () => this.store.navigate({ kind: "library" }));
    frag.appendChild(allRow);

    if (!ready) {
      for (let i = 0; i < 6; i++) {
        const sk = document.createElement("div");
        sk.className = "neo-lib-item";
        sk.style.pointerEvents = "none";
        sk.innerHTML =
          `<div class="neo-lib-art neo-skeleton"></div>` +
          `<div class="neo-lib-item-text" style="gap:6px">` +
          `<div class="neo-skeleton" style="height:12px;width:${60 + (i % 3) * 14}%"></div>` +
          `<div class="neo-skeleton" style="height:10px;width:42%"></div>` +
          `</div>`;
        frag.appendChild(sk);
      }
      this.listEl.innerHTML = "";
      this.listEl.appendChild(frag);
      return;
    }

    const coverGen = this.store.library.coverGeneration;
    for (const p of this.store.library.playlists) {
      const active = route.kind === "playlist" && route.index === p.index;
      const isPlayingHere =
        playingIdx !== null && p.entries.includes(playingIdx) && playing;
      const row = document.createElement("div");
      row.className = `neo-lib-item${active ? " is-active" : ""}${isPlayingHere ? " is-playing" : ""}`;
      row.title = p.name;

      const art = document.createElement("div");
      art.className = "neo-lib-art";
      mountCollage(
        art,
        p.entries,
        coverGen,
        (tIdx) => this.store.coverRev(tIdx),
        p.name,
        18,
        undefined,
        this.store.config.thumbBlur
      );

      const text = document.createElement("div");
      text.className = "neo-lib-item-text";
      const name = document.createElement("div");
      name.className = "neo-lib-item-name";
      name.textContent = p.name;
      const sub = document.createElement("div");
      sub.className = "neo-lib-item-sub";
      sub.textContent = this.store.t("playlist_tracks_count", { count: p.entries.length });
      text.append(name, sub);

      row.append(art, text);
      if (isPlayingHere) {
        const eq = document.createElement("div");
        eq.className = "neo-lib-item-eq";
        eq.innerHTML = `<span class="neo-eq"><i></i><i></i><i></i></span>`;
        row.appendChild(eq);
      }

      row.addEventListener("click", () => {
        void api.selectPlaylist(p.index);
        this.store.navigate({ kind: "playlist", index: p.index });
      });
      row.addEventListener("contextmenu", (ev) => {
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
      frag.appendChild(row);
    }

    this.listEl.innerHTML = "";
    this.listEl.appendChild(frag);
  }

  refreshCovers(updatedIndices: Set<number>): void {
    const imgs = this.listEl.querySelectorAll<HTMLImageElement>("img[data-cover-track]");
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
}
