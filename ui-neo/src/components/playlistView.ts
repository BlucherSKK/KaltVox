// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { mountCollage, mountTrackCover } from "../coverArt";
import {
  authorLine,
  clock,
  coverColor,
  formatDurationSpan,
  hexToRgb,
  sampleCoverRgb,
} from "../format";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";

const OVERSCAN = 14;

interface PlaylistRowItem {
  origRow: number;
  trackIdx: number;
}

export class PlaylistViewComponent {
  readonly element: HTMLDivElement;
  private readonly headerHost: HTMLDivElement;
  private readonly spacer: HTMLDivElement;
  private readonly store: NeoStore;
  private rowH = 54;
  private thumbSize = 40;
  private thumbBlur = 0.5;
  private renderedRange: [number, number] = [0, 0];
  private scrollRaf: number | null = null;
  private dropLineEl: HTMLDivElement | null = null;
  private dragBadgeEl: HTMLDivElement | null = null;
  private pendingPointer: {
    row: number;
    title: string;
    startX: number;
    startY: number;
    started: boolean;
  } | null = null;
  private lastPlaylistId: number | null = null;
  private activePlaylistIndex: number | null = null;
  private items: PlaylistRowItem[] = [];

  constructor(store: NeoStore) {
    this.store = store;
    this.element = document.createElement("div");
    this.element.className = "neo-scroll";
    this.headerHost = document.createElement("div");
    this.spacer = document.createElement("div");
    this.spacer.className = "neo-vspacer";
    this.element.append(this.headerHost, this.spacer);

    this.element.addEventListener("scroll", () => {
      if (this.scrollRaf !== null) return;
      this.scrollRaf = requestAnimationFrame(() => {
        this.scrollRaf = null;
        this.renderVisible(false);
      });
    });

    window.addEventListener("pointermove", this.onPointerMove);
    window.addEventListener("pointerup", this.onPointerUp);
  }

  rebuild(): void {
    this.thumbSize = Math.min(96, Math.max(20, this.store.config.thumbSize));
    this.thumbBlur = Math.min(8, Math.max(0, this.store.config.thumbBlur));
    this.rowH = Math.max(52, this.thumbSize + 14);

    const route = this.store.route;
    const plIndex = route.kind === "playlist" ? route.index : this.store.library.selectedPlaylist;
    this.activePlaylistIndex = plIndex;

    if (plIndex !== null && this.store.library.selectedPlaylist !== plIndex) {
      void api.selectPlaylist(plIndex);
    }

    if (this.lastPlaylistId !== plIndex) {
      this.lastPlaylistId = plIndex;
      this.element.scrollTop = 0;
    }

    const list = plIndex !== null ? this.store.library.playlists[plIndex] : undefined;
    if (!list) {
      this.items = [];
      this.headerHost.innerHTML = "";
      this.spacer.style.height = "100%";
      this.spacer.innerHTML = `<div class="neo-empty-state"><div class="neo-empty-sub">${escapeMini(this.store.t("choose_playlist"))}</div></div>`;
      this.renderedRange = [0, 0];
      return;
    }

    const coverGen = this.store.library.coverGeneration;
    this.headerHost.innerHTML = "";
    this.headerHost.append(
      this.buildHero(list.index, list.name, list.entries, coverGen),
      this.buildColsHeader()
    );

    const q = this.store.searchQuery.trim().toLowerCase();
    const filtered: PlaylistRowItem[] = [];
    for (let row = 0; row < list.entries.length; row++) {
      const trackIdx = list.entries[row];
      if (q) {
        const track = this.store.trackAt(trackIdx);
        if (!track) continue;
        const artist = authorLine(track.artist, this.store.t("unknown_artist")).toLowerCase();
        if (
          !track.title.toLowerCase().includes(q) &&
          !artist.includes(q) &&
          !track.album.toLowerCase().includes(q)
        ) {
          continue;
        }
      }
      filtered.push({ origRow: row, trackIdx });
    }
    this.items = filtered;

    const totalH = Math.max(80, filtered.length * this.rowH + 28);
    this.spacer.style.height = `${totalH}px`;
    this.renderVisible(true);
  }

  refreshStates(): void {
    const playingIdx = this.store.playback.playingIndex;
    const playing = this.store.playback.playing;
    const draggedSet = new Set(this.store.playlistDrag?.rows ?? []);
    const nodes = this.spacer.querySelectorAll<HTMLDivElement>(".neo-track-row[data-row]");
    for (const el of nodes) {
      const origRow = Number(el.dataset.row);
      const trackIdx = Number(el.dataset.trackIndex);
      const isPlaying = trackIdx === playingIdx;
      el.classList.toggle("is-playing", isPlaying);
      el.classList.toggle("is-selected", this.store.chosenSelected.has(origRow));
      el.classList.toggle("is-dragged", draggedSet.has(origRow));
      const numBox = el.querySelector<HTMLSpanElement>(".neo-row-num-slot");
      if (numBox) {
        if (isPlaying) {
          numBox.innerHTML = `<span class="neo-eq${playing ? "" : " is-paused"}"><i></i><i></i><i></i></span>`;
        } else {
          numBox.innerHTML = `<span class="neo-row-num">${origRow + 1}</span>`;
        }
      }
    }
    this.syncDragOverlay();
  }

  refreshCovers(updatedIndices: Set<number>): void {
    const imgs = this.element.querySelectorAll<HTMLImageElement>("img[data-cover-track]");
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

  cancelDrag(): void {
    this.pendingPointer = null;
    if (this.store.playlistDrag) {
      this.store.setPlaylistDrag(null);
    }
    this.hideDragOverlay();
  }

  renderVisible(force: boolean): void {
    const plIndex = this.activePlaylistIndex;
    const list = plIndex !== null ? this.store.library.playlists[plIndex] : undefined;
    if (!list) return;

    const len = this.items.length;
    if (len === 0) {
      this.spacer.innerHTML = `<div class="neo-empty-inline">${escapeMini(
        this.store.searchQuery.trim() ? this.store.t("no_playlists") : this.store.t("choose_playlist")
      )}</div>`;
      this.renderedRange = [0, 0];
      return;
    }

    const listScrollTop = Math.max(0, this.element.scrollTop - this.spacer.offsetTop);
    const viewH = this.element.clientHeight || 540;
    const start = Math.max(0, Math.floor(listScrollTop / this.rowH) - OVERSCAN);
    const end = Math.min(len, Math.ceil((listScrollTop + viewH) / this.rowH) + OVERSCAN);

    if (!force && start === this.renderedRange[0] && end === this.renderedRange[1]) {
      return;
    }
    this.renderedRange = [start, end];

    const frag = document.createDocumentFragment();
    const coverGen = this.store.library.coverGeneration;
    const playingIdx = this.store.playback.playingIndex;
    const playing = this.store.playback.playing;
    const draggedSet = new Set(this.store.playlistDrag?.rows ?? []);
    const artSide = Math.max(24, Math.min(this.thumbSize, this.rowH - 12));
    const searchActive = this.store.searchQuery.trim().length > 0;
    const allEntriesLen = list.entries.length;

    for (let i = start; i < end; i++) {
      const { origRow, trackIdx } = this.items[i];
      const track = this.store.trackAt(trackIdx);
      if (!track) continue;

      const wrap = document.createElement("div");
      wrap.className = "neo-vrow";
      wrap.style.top = `${i * this.rowH}px`;
      wrap.style.height = `${this.rowH}px`;

      const el = document.createElement("div");
      const isPlaying = playingIdx === trackIdx;
      el.className = `neo-track-row${isPlaying ? " is-playing" : ""}${this.store.chosenSelected.has(origRow) ? " is-selected" : ""}${draggedSet.has(origRow) ? " is-dragged" : ""}`;
      el.dataset.row = String(origRow);
      el.dataset.trackIndex = String(trackIdx);

      const idxEl = document.createElement("div");
      idxEl.className = "neo-row-idx";
      const numSlot = document.createElement("span");
      numSlot.className = "neo-row-num-slot";
      numSlot.innerHTML = isPlaying
        ? `<span class="neo-eq${playing ? "" : " is-paused"}"><i></i><i></i><i></i></span>`
        : `<span class="neo-row-num">${origRow + 1}</span>`;
      const playIcon = document.createElement("span");
      playIcon.className = "neo-row-play";
      playIcon.innerHTML = iconSvg("play", "currentColor", 13);
      idxEl.append(numSlot, playIcon);

      const thumb = document.createElement("div");
      thumb.className = "neo-thumb";
      thumb.style.width = `${artSide}px`;
      thumb.style.height = `${artSide}px`;
      mountTrackCover(thumb, {
        trackIdx,
        coverGen,
        rev: this.store.coverRev(trackIdx),
        fallbackKey: track.path,
        iconSize: Math.max(12, Math.round(artSide * 0.45)),
        blurPx: this.thumbBlur,
      });

      const info = document.createElement("div");
      info.className = "neo-track-info";
      const titleEl = document.createElement("div");
      titleEl.className = "neo-track-title";
      titleEl.textContent = track.title;
      const artistEl = document.createElement("div");
      artistEl.className = "neo-track-sub";
      artistEl.textContent = authorLine(track.artist, this.store.t("unknown_artist"));
      info.append(titleEl, artistEl);

      const rowActions = document.createElement("div");
      rowActions.className = "neo-row-actions";
      const addBtn = document.createElement("button");
      addBtn.type = "button";
      addBtn.className = "neo-icon-btn";
      addBtn.title = this.store.t("ctx_add_to_playlist");
      addBtn.innerHTML = iconSvg("plus", "currentColor", 14);
      addBtn.addEventListener("click", (ev) => {
        ev.stopPropagation();
        this.store.setModal({ type: "pickPlaylist", tracks: [trackIdx], title: track.title });
      });
      const moreBtn = document.createElement("button");
      moreBtn.type = "button";
      moreBtn.className = "neo-icon-btn";
      moreBtn.innerHTML = iconSvg("more", "currentColor", 14);
      moreBtn.addEventListener("click", (ev) => {
        ev.stopPropagation();
        const r = moreBtn.getBoundingClientRect();
        this.store.setContextMenu({
          x: r.left,
          y: r.bottom + 2,
          kind: {
            type: "playlistTracks",
            rows: [origRow],
            clickedRow: origRow,
          },
          submenuOpen: false,
        });
      });
      rowActions.append(addBtn, moreBtn);

      const timeEl = document.createElement("div");
      timeEl.className = "neo-track-time";
      timeEl.textContent = clock(track.durationSecs);

      el.append(idxEl, thumb, info, rowActions, timeEl);

      if (!searchActive) {
        el.addEventListener("pointerdown", (ev) => {
          if (ev.button !== 0 || ev.ctrlKey || ev.metaKey || ev.shiftKey) return;
          if ((ev.target as HTMLElement).closest("button")) return;
          this.pendingPointer = {
            row: origRow,
            title: track.title,
            startX: ev.clientX,
            startY: ev.clientY,
            started: false,
          };
        });
      }

      el.addEventListener("click", (ev) => {
        if (this.store.playlistDrag) return;
        const ctrl = ev.ctrlKey || ev.metaKey;
        const shift = ev.shiftKey;
        if (shift) {
          if (!ctrl) this.store.chosenSelected.clear();
          const anchor = this.store.chosenAnchor;
          if (anchor !== null && anchor < allEntriesLen) {
            for (let r = Math.min(anchor, origRow); r <= Math.max(anchor, origRow); r++) {
              this.store.chosenSelected.add(r);
            }
          } else {
            this.store.chosenSelected.add(origRow);
            this.store.chosenAnchor = origRow;
          }
          this.refreshStates();
        } else if (ctrl) {
          if (!this.store.chosenSelected.delete(origRow)) this.store.chosenSelected.add(origRow);
          this.store.chosenAnchor = origRow;
          this.refreshStates();
        } else {
          this.store.chosenSelected.clear();
          this.store.chosenSelected.add(origRow);
          this.store.chosenAnchor = origRow;
          this.refreshStates();
          if (this.store.library.selectedPlaylist === list.index) {
            void api.playRow(origRow);
          } else {
            void api.playIndices(list.entries, trackIdx);
            void api.selectPlaylist(list.index);
          }
        }
      });

      el.addEventListener("contextmenu", (ev) => {
        ev.preventDefault();
        if (!this.store.chosenSelected.has(origRow)) {
          this.store.chosenSelected.clear();
          this.store.chosenSelected.add(origRow);
          this.store.chosenAnchor = origRow;
          this.refreshStates();
        }
        let rows = Array.from(this.store.chosenSelected)
          .filter((r) => r < allEntriesLen)
          .sort((a, b) => a - b);
        if (rows.length === 0) rows = [origRow];
        this.store.setContextMenu({
          x: ev.clientX,
          y: ev.clientY,
          kind: {
            type: "playlistTracks",
            rows,
            clickedRow: origRow,
          },
          submenuOpen: false,
        });
      });

      wrap.appendChild(el);
      frag.appendChild(wrap);
    }

    this.spacer.innerHTML = "";
    this.spacer.appendChild(frag);
  }

  private buildColsHeader(): HTMLElement {
    const cols = document.createElement("div");
    cols.className = "neo-track-cols";
    cols.innerHTML =
      `<div class="neo-col-idx">#</div>` +
      `<div class="neo-col-title">${escapeMini(this.store.t("meta_field_title"))}</div>` +
      `<div class="neo-col-time">${iconSvg("clock", "currentColor", 14)}</div>`;
    return cols;
  }

  private buildHero(
    plIndex: number,
    name: string,
    entries: number[],
    coverGen: number
  ): HTMLElement {
    const box = document.createElement("div");
    box.style.display = "flex";
    box.style.flexDirection = "column";

    const hero = document.createElement("div");
    hero.className = "neo-hero";

    const art = document.createElement("div");
    art.className = "neo-hero-art";
    const bgHex = coverColor(name);
    this.store.setAmbientRgb(hexToRgb(bgHex));
    mountCollage(
      art,
      entries,
      coverGen,
      (tIdx) => this.store.coverRev(tIdx),
      name,
      48,
      (img) => {
        const sampled = sampleCoverRgb(img);
        if (sampled) this.store.setAmbientRgb(sampled);
      },
      this.thumbBlur
    );

    const totalSecs = entries.reduce(
      (acc, idx) => acc + (this.store.trackAt(idx)?.durationSecs ?? 0),
      0
    );
    const span = formatDurationSpan(
      totalSecs,
      (m) => this.store.t("duration_mins", { m }),
      (h, m) => this.store.t("duration_hours_mins", { h, m })
    );

    const meta = document.createElement("div");
    meta.className = "neo-hero-meta";
    const eyebrow = document.createElement("div");
    eyebrow.className = "neo-hero-eyebrow";
    eyebrow.textContent = this.store.t("tab_playlists");
    const title = document.createElement("div");
    title.className = "neo-hero-title";
    title.textContent = name;
    const sub = document.createElement("div");
    sub.className = "neo-hero-sub";
    sub.textContent = `${this.store.t("playlist_tracks_count", { count: entries.length })}  ·  ${span}`;
    meta.append(eyebrow, title, sub);
    hero.append(art, meta);

    const actions = document.createElement("div");
    actions.className = "neo-action-bar";

    const fab = document.createElement("button");
    fab.type = "button";
    fab.className = "neo-play-fab";
    fab.title = this.store.t("ctx_play");
    fab.innerHTML = iconSvg("play", "currentColor", 22);
    fab.addEventListener("click", () => {
      if (entries.length > 0) void api.playPlaylist(plIndex);
    });

    const moreBtn = document.createElement("button");
    moreBtn.type = "button";
    moreBtn.className = "neo-icon-btn";
    moreBtn.innerHTML = iconSvg("more", "currentColor", 22);
    moreBtn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      const r = moreBtn.getBoundingClientRect();
      this.store.setContextMenu({
        x: r.left,
        y: r.bottom + 4,
        kind: {
          type: "playlistItem",
          playlistIndex: plIndex,
          playlistName: name,
        },
        submenuOpen: false,
      });
    });

    actions.append(fab, moreBtn);
    box.append(hero, actions);
    return box;
  }

  private onPointerMove = (ev: PointerEvent): void => {
    const p = this.pendingPointer;
    if (!p) return;
    if (this.store.searchQuery.trim().length > 0) {
      this.cancelDrag();
      return;
    }
    if (!p.started) {
      const dist = Math.hypot(ev.clientX - p.startX, ev.clientY - p.startY);
      if (dist < 5) return;
      const playlistIndex = this.store.library.selectedPlaylist;
      if (playlistIndex === null) {
        this.pendingPointer = null;
        return;
      }
      if (!this.store.chosenSelected.has(p.row)) {
        this.store.chosenSelected.clear();
        this.store.chosenSelected.add(p.row);
        this.store.chosenAnchor = p.row;
      }
      const len = this.store.library.sidebar.length;
      const rows = Array.from(this.store.chosenSelected)
        .filter((r) => r < len)
        .sort((a, b) => a - b);
      const label =
        rows.length === 1 ? p.title : this.store.t("move_tracks_count", { count: rows.length });
      p.started = true;
      this.store.setPlaylistDrag({
        playlistIndex,
        rows: rows.length > 0 ? rows : [p.row],
        label,
        dropSlot: null,
        clientX: ev.clientX,
        clientY: ev.clientY,
      });
    }

    const drag = this.store.playlistDrag;
    if (!drag) return;

    const rect = this.element.getBoundingClientRect();
    if (ev.clientY < rect.top + 32 && ev.clientY > rect.top - 24) {
      this.element.scrollTop -= 8;
    } else if (ev.clientY > rect.bottom - 32 && ev.clientY < rect.bottom + 24) {
      this.element.scrollTop += 8;
    }

    let dropSlot: number | null = null;
    if (
      ev.clientX >= rect.left - 12 &&
      ev.clientX <= rect.right + 12 &&
      ev.clientY >= rect.top - 12 &&
      ev.clientY <= rect.bottom + 12
    ) {
      const spacerRect = this.spacer.getBoundingClientRect();
      const relY = ev.clientY - spacerRect.top;
      const len = this.store.library.sidebar.length;
      dropSlot = Math.min(len, Math.max(0, Math.round(relY / this.rowH)));
    }

    drag.dropSlot = dropSlot;
    drag.clientX = ev.clientX;
    drag.clientY = ev.clientY;
    this.syncDragOverlay();
  };

  private onPointerUp = (): void => {
    const p = this.pendingPointer;
    this.pendingPointer = null;
    if (!p || !p.started) return;

    const drag = this.store.playlistDrag;
    this.hideDragOverlay();
    this.store.setPlaylistDrag(null);
    if (!drag || drag.dropSlot === null) return;

    void api.moveSidebarRows(drag.rows, drag.dropSlot).then((newRows) => {
      if (newRows && newRows.length > 0) {
        this.store.chosenSelected = new Set(newRows);
        this.store.chosenAnchor = newRows[0];
        this.refreshStates();
      }
    });
  };

  private syncDragOverlay(): void {
    const drag = this.store.playlistDrag;
    if (!drag) {
      this.hideDragOverlay();
      return;
    }
    if (!this.dragBadgeEl) {
      this.dragBadgeEl = document.createElement("div");
      this.dragBadgeEl.className = "neo-drag-badge";
      document.body.appendChild(this.dragBadgeEl);
    }
    this.dragBadgeEl.textContent = `⇅ ${drag.label}`;
    this.dragBadgeEl.style.left = `${drag.clientX + 14}px`;
    this.dragBadgeEl.style.top = `${drag.clientY + 14}px`;

    if (drag.dropSlot !== null) {
      if (!this.dropLineEl) {
        this.dropLineEl = document.createElement("div");
        this.dropLineEl.className = "neo-drop-line";
        document.body.appendChild(this.dropLineEl);
      }
      const rect = this.element.getBoundingClientRect();
      const spacerRect = this.spacer.getBoundingClientRect();
      const rawY = spacerRect.top + drag.dropSlot * this.rowH;
      const clampedY = Math.min(rect.bottom - 2, Math.max(rect.top + 1, rawY));
      this.dropLineEl.style.left = `${rect.left + 20}px`;
      this.dropLineEl.style.width = `${Math.max(12, rect.width - 40)}px`;
      this.dropLineEl.style.top = `${clampedY}px`;
    } else if (this.dropLineEl) {
      this.dropLineEl.remove();
      this.dropLineEl = null;
    }
  }

  private hideDragOverlay(): void {
    this.dropLineEl?.remove();
    this.dropLineEl = null;
    this.dragBadgeEl?.remove();
    this.dragBadgeEl = null;
  }
}

function escapeMini(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
