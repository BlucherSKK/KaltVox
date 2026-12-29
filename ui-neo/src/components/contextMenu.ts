// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api } from "../api";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";
import type { PlaylistMembership } from "../types";

export class ContextMenuComponent {
  private readonly store: NeoStore;
  private menuEl: HTMLDivElement | null = null;
  private submenuEl: HTMLDivElement | null = null;

  constructor(store: NeoStore) {
    this.store = store;
    window.addEventListener("mousedown", (ev) => {
      if (!this.store.contextMenu) return;
      const target = ev.target as Node;
      if (this.menuEl?.contains(target) || this.submenuEl?.contains(target)) return;
      this.store.setContextMenu(null);
    });
    window.addEventListener("resize", () => {
      if (this.store.contextMenu) this.store.setContextMenu(null);
    });
    window.addEventListener("blur", () => {
      if (this.store.contextMenu) this.store.setContextMenu(null);
    });
    window.addEventListener(
      "scroll",
      (ev) => {
        if (!this.store.contextMenu) return;
        const target = ev.target as Node | null;
        if (target && (this.menuEl?.contains(target) || this.submenuEl?.contains(target))) return;
        this.store.setContextMenu(null);
      },
      true
    );
  }

  sync(): void {
    this.clear();
    const state = this.store.contextMenu;
    if (!state) return;

    const menu = document.createElement("div");
    menu.className = "neo-ctx-menu";
    const kind = state.kind;

    const addHeader = (text: string) => {
      const h = document.createElement("div");
      h.className = "neo-ctx-header";
      h.textContent = text;
      menu.appendChild(h);
    };

    const addItem = (
      label: string,
      hasArrow: boolean,
      danger: boolean,
      onClick: () => void,
      onHover?: (el: HTMLDivElement) => void
    ) => {
      const el = document.createElement("div");
      el.className = `neo-ctx-item${danger ? " is-danger" : ""}`;
      el.innerHTML = `<span></span>${hasArrow ? iconSvg("right", "currentColor", 12) : ""}`;
      el.querySelector("span")!.textContent = label;
      el.addEventListener("click", (ev) => {
        ev.stopPropagation();
        onClick();
      });
      if (onHover) el.addEventListener("mouseenter", () => onHover(el));
      else el.addEventListener("mouseenter", () => this.hideSubmenu());
      menu.appendChild(el);
      return el;
    };

    if (kind.type === "libraryTracks") {
      if (kind.header) addHeader(kind.header);
      addItem(this.store.t("ctx_play"), false, false, () => {
        if (kind.singleLibraryTrack && kind.tracks.length === 1) {
          void api.playLibraryTrack(kind.playStart);
        } else {
          void api.playIndices(kind.tracks, kind.playStart);
        }
        this.store.setContextMenu(null);
      });
      const addBtn = addItem(
        this.store.t("ctx_add_to_playlist"),
        true,
        false,
        () => this.showSubmenu(addBtn, kind.tracks),
        (el) => this.showSubmenu(el, kind.tracks)
      );
      if (kind.singleLibraryTrack && kind.tracks.length === 1) {
        addItem(this.store.t("ctx_edit_metadata"), false, false, () => {
          this.store.setContextMenu(null);
          this.store.setModal({ type: "editMetadata", trackIndex: kind.tracks[0] });
        });
      }
    } else if (kind.type === "playlistTracks") {
      const sidebar = this.store.library.sidebar;
      const trackIndices = kind.rows
        .map((r) => sidebar[r])
        .filter((v): v is number => v !== undefined);
      if (kind.rows.length > 1) {
        addHeader(this.store.t("selected_tracks_count", { count: kind.rows.length }));
      }
      addItem(this.store.t("ctx_play"), false, false, () => {
        if (kind.rows.length === 1) void api.playRow(kind.clickedRow);
        else if (trackIndices.length > 0) void api.playIndices(trackIndices, trackIndices[0]);
        this.store.setContextMenu(null);
      });
      const addBtn = addItem(
        this.store.t("ctx_add_to_playlist"),
        true,
        false,
        () => this.showSubmenu(addBtn, trackIndices),
        (el) => this.showSubmenu(el, trackIndices)
      );
      if (kind.rows.length === 1 && trackIndices.length === 1) {
        addItem(this.store.t("ctx_edit_metadata"), false, false, () => {
          this.store.setContextMenu(null);
          this.store.setModal({ type: "editMetadata", trackIndex: trackIndices[0] });
        });
      }
      addItem(this.store.t("ctx_remove_from_playlist"), false, true, () => {
        void api.removeSidebarRows(kind.rows);
        this.store.chosenSelected.clear();
        this.store.chosenAnchor = null;
        this.store.setContextMenu(null);
      });
    } else if (kind.type === "playlistItem") {
      addItem(this.store.t("ctx_play"), false, false, () => {
        void api.playPlaylist(kind.playlistIndex);
        this.store.navigate({ kind: "playlist", index: kind.playlistIndex });
        this.store.setContextMenu(null);
      });
      addItem(this.store.t("delete"), false, true, () => {
        this.store.setContextMenu(null);
        this.store.setModal({
          type: "confirmDeletePlaylist",
          playlistIndex: kind.playlistIndex,
          playlistName: kind.playlistName,
        });
      });
    }

    document.body.appendChild(menu);
    this.menuEl = menu;

    const pad = 10;
    const rect = menu.getBoundingClientRect();
    const x = Math.min(Math.max(pad, state.x), Math.max(pad, window.innerWidth - rect.width - pad));
    const y = Math.min(Math.max(pad, state.y), Math.max(pad, window.innerHeight - rect.height - pad));
    menu.style.left = `${x}px`;
    menu.style.top = `${y}px`;
  }

  private showSubmenu(anchorEl: HTMLElement, trackIndices: number[]): void {
    this.hideSubmenu();
    const sub = document.createElement("div");
    sub.className = "neo-ctx-submenu";

    const playlists = this.store.library.playlists;
    if (playlists.length === 0) {
      const h = document.createElement("div");
      h.className = "neo-ctx-header";
      h.textContent = this.store.t("no_playlists");
      h.style.borderBottom = "none";
      sub.appendChild(h);
    } else {
      for (const p of playlists) {
        const row = buildCheckRow(
          p.name,
          null,
          this.store.playlistMembership(p.index, trackIndices),
          () => {
            void api.toggleTracksInPlaylist(p.index, trackIndices);
            const nextMembership =
              this.store.playlistMembership(p.index, trackIndices) === "all" ? "none" : "all";
            updateCheckRowVisual(row, nextMembership);
          }
        );
        sub.appendChild(row);
      }
    }

    document.body.appendChild(sub);
    this.submenuEl = sub;

    const menuRect = this.menuEl?.getBoundingClientRect();
    const anchorRect = anchorEl.getBoundingClientRect();
    const subRect = sub.getBoundingClientRect();
    const pad = 10;

    let sx = (menuRect ? menuRect.right : anchorRect.right) + 4;
    if (sx + subRect.width > window.innerWidth - pad) {
      sx = Math.max(pad, (menuRect ? menuRect.left : anchorRect.left) - subRect.width - 4);
    }
    const sy = Math.min(
      Math.max(pad, anchorRect.top - 4),
      Math.max(pad, window.innerHeight - subRect.height - pad)
    );
    sub.style.left = `${sx}px`;
    sub.style.top = `${sy}px`;
  }

  private hideSubmenu(): void {
    this.submenuEl?.remove();
    this.submenuEl = null;
  }

  private clear(): void {
    this.hideSubmenu();
    this.menuEl?.remove();
    this.menuEl = null;
  }
}

export function buildCheckRow(
  name: string,
  count: number | null,
  membership: PlaylistMembership,
  onClick: () => void
): HTMLDivElement {
  const row = document.createElement("div");
  row.className = "neo-check-row";

  const box = document.createElement("div");
  box.className = "neo-checkbox";
  const nameEl = document.createElement("span");
  nameEl.className = "neo-check-name";
  nameEl.textContent = name;
  row.append(box, nameEl);

  if (count !== null) {
    const countEl = document.createElement("span");
    countEl.className = "neo-check-count";
    countEl.textContent = String(count);
    row.appendChild(countEl);
  }

  updateCheckRowVisual(row, membership);
  row.addEventListener("click", (ev) => {
    ev.stopPropagation();
    onClick();
  });
  return row;
}

export function updateCheckRowVisual(row: HTMLDivElement, membership: PlaylistMembership): void {
  row.classList.toggle("is-all", membership === "all");
  row.classList.toggle("is-some", membership === "some");
  const box = row.querySelector<HTMLDivElement>(".neo-checkbox");
  if (!box) return;
  if (membership === "all") {
    box.innerHTML = iconSvg("check", "currentColor", 11);
  } else if (membership === "some") {
    box.innerHTML = `<svg viewBox="0 0 12 12" width="10" height="10"><line x1="2" y1="6" x2="10" y2="6" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>`;
  } else {
    box.innerHTML = "";
  }
}
