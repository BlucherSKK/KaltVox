// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api } from "../api";
import type { AppStore } from "../state";

export class PlaylistsTabComponent {
  private readonly root: HTMLDivElement;
  private readonly inputEl: HTMLInputElement;
  private readonly createBtn: HTMLButtonElement;
  private readonly listEl: HTMLDivElement;
  private readonly store: AppStore;

  constructor(store: AppStore) {
    this.store = store;

    this.root = document.createElement("div");
    this.root.style.display = "flex";
    this.root.style.flexDirection = "column";
    this.root.style.height = "100%";

    const form = document.createElement("div");
    form.className = "kv-pl-create";

    this.inputEl = document.createElement("input");
    this.inputEl.type = "text";
    this.inputEl.placeholder = store.t("new_playlist_placeholder");
    this.inputEl.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter") {
        void this.submit();
      }
    });

    const createBtn = document.createElement("button");
    this.createBtn = createBtn;
    createBtn.className = "kv-btn";
    createBtn.textContent = store.t("create");
    createBtn.addEventListener("click", () => void this.submit());

    form.append(this.inputEl, createBtn);

    this.listEl = document.createElement("div");
    this.listEl.className = "kv-scroll";

    this.root.append(form, this.listEl);
    this.render();
  }

  get element(): HTMLElement {
    return this.root;
  }

  render(): void {
    this.inputEl.placeholder = this.store.t("new_playlist_placeholder");
    this.createBtn.textContent = this.store.t("create");
    const playlists = this.store.library.playlists;
    const selected = this.store.library.selectedPlaylist;

    const frag = document.createDocumentFragment();
    if (playlists.length === 0) {
      const hint = document.createElement("div");
      hint.className = "kv-empty-hint";
      hint.textContent = this.store.t("no_playlists");
      frag.appendChild(hint);
    } else {
      for (const p of playlists) {
        const row = document.createElement("div");
        row.className = `kv-list-row${selected === p.index ? " is-selected" : ""}`;

        const nameEl = document.createElement("span");
        nameEl.className = "kv-list-row-name";
        nameEl.textContent = p.name;

        const countEl = document.createElement("span");
        countEl.className = "kv-list-row-count";
        countEl.textContent = String(p.entries.length);

        row.append(nameEl, countEl);
        row.addEventListener("click", () => {
          void api.selectPlaylist(p.index);
          this.store.setCenterTab("chosen");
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
    }

    this.listEl.innerHTML = "";
    this.listEl.appendChild(frag);
  }

  private async submit(): Promise<void> {
    const name = this.inputEl.value.trim();
    if (!name) return;
    try {
      await api.createPlaylist(name);
      this.inputEl.value = "";
      this.store.setCenterTab("chosen");
    } catch {
      // Status notice is pushed from backend actor thread.
    }
  }
}
