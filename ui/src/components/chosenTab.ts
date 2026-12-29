// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { authorLine, clock } from "../format";
import type { AppStore } from "../state";

const OVERSCAN = 14;

export class ChosenTabComponent {
  private readonly root: HTMLDivElement;
  private readonly spacer: HTMLDivElement;
  private readonly store: AppStore;
  private rowH = 44;
  private thumbSize = 36;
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

  constructor(store: AppStore) {
    this.store = store;
    this.root = document.createElement("div");
    this.root.className = "kv-scroll";

    this.spacer = document.createElement("div");
    this.spacer.className = "kv-vspacer";
    this.root.appendChild(this.spacer);

    this.root.addEventListener("scroll", () => {
      if (this.scrollRaf !== null) return;
      this.scrollRaf = requestAnimationFrame(() => {
        this.scrollRaf = null;
        this.renderVisible(false);
      });
    });

    window.addEventListener("pointermove", this.onPointerMove);
    window.addEventListener("pointerup", this.onPointerUp);
  }

  get element(): HTMLElement {
    return this.root;
  }

  rebuild(): void {
    this.thumbSize = Math.min(96, Math.max(20, this.store.config.thumbSize));
    this.thumbBlur = Math.min(8, Math.max(0, this.store.config.thumbBlur));
    this.rowH = Math.max(40, this.thumbSize + 8);

    if (this.lastPlaylistId !== this.store.library.selectedPlaylist) {
      this.lastPlaylistId = this.store.library.selectedPlaylist;
      this.root.scrollTop = 0;
    }

    const len = this.store.library.sidebar.length;
    if (len === 0) {
      this.spacer.style.height = "auto";
      this.spacer.innerHTML = "";
      const empty = document.createElement("div");
      empty.className = "kv-empty-hint";
      empty.textContent = this.store.t("choose_playlist");
      this.spacer.appendChild(empty);
      this.renderedRange = [0, 0];
      return;
    }

    this.spacer.style.height = `${len * this.rowH}px`;
    this.renderVisible(true);
  }

  refreshStates(): void {
    const playingIdx = this.store.playback.playingIndex;
    const draggedSet = new Set(this.store.playlistDrag?.rows ?? []);
    const nodes = this.spacer.querySelectorAll<HTMLDivElement>(".kv-track-row[data-row]");
    for (const el of nodes) {
      const row = Number(el.dataset.row);
      const trackIdx = this.store.library.sidebar[row];
      el.classList.toggle("is-playing", trackIdx === playingIdx);
      el.classList.toggle("is-selected", this.store.chosenSelected.has(row));
      el.classList.toggle("is-dragged", draggedSet.has(row));
    }
    this.syncDragOverlay();
  }

  refreshCovers(updatedIndices: Set<number>): void {
    const imgs = this.spacer.querySelectorAll<HTMLImageElement>("img[data-cover-track]");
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

  cancelDrag(): void {
    this.pendingPointer = null;
    if (this.store.playlistDrag) {
      this.store.setPlaylistDrag(null);
    }
    this.hideDragOverlay();
  }

  renderVisible(force: boolean): void {
    const sidebar = this.store.library.sidebar;
    const len = sidebar.length;
    if (len === 0) return;

    const scrollTop = this.root.scrollTop;
    const viewH = this.root.clientHeight || 500;
    const start = Math.max(0, Math.floor(scrollTop / this.rowH) - OVERSCAN);
    const end = Math.min(len, Math.ceil((scrollTop + viewH) / this.rowH) + OVERSCAN);

    if (!force && start === this.renderedRange[0] && end === this.renderedRange[1]) {
      return;
    }
    this.renderedRange = [start, end];

    const frag = document.createDocumentFragment();
    const playingIdx = this.store.playback.playingIndex;
    const coverGen = this.store.library.coverGeneration;
    const draggedSet = new Set(this.store.playlistDrag?.rows ?? []);
    const artSide = Math.max(16, Math.min(this.thumbSize, this.rowH - 6));

    for (let row = start; row < end; row++) {
      const trackIdx = sidebar[row];
      const track = this.store.trackAt(trackIdx);
      if (!track) continue;

      const wrap = document.createElement("div");
      wrap.className = "kv-vrow";
      wrap.style.top = `${row * this.rowH}px`;
      wrap.style.height = `${this.rowH}px`;

      const el = document.createElement("div");
      el.className = "kv-track-row";
      if (playingIdx === trackIdx) el.classList.add("is-playing");
      if (this.store.chosenSelected.has(row)) el.classList.add("is-selected");
      if (draggedSet.has(row)) el.classList.add("is-dragged");
      el.dataset.row = String(row);

      const thumb = document.createElement("div");
      thumb.className = "kv-thumb";
      thumb.style.width = `${artSide}px`;
      thumb.style.height = `${artSide}px`;

      const img = document.createElement("img");
      img.dataset.coverTrack = String(trackIdx);
      img.alt = "";
      img.style.visibility = "hidden";
      if (this.thumbBlur > 0.01) {
        img.style.filter = `blur(${this.thumbBlur}px)`;
        img.style.transform = "scale(1.06)";
      }
      img.addEventListener("load", () => {
        img.style.visibility = "visible";
      });
      img.addEventListener("error", () => {
        img.style.visibility = "hidden";
      });
      img.src = coverUrl(trackIdx, coverGen, this.store.coverRev(trackIdx));
      if (img.complete && img.naturalWidth > 0) {
        img.style.visibility = "visible";
      }
      thumb.appendChild(img);

      const info = document.createElement("div");
      info.className = "kv-track-info";
      const titleEl = document.createElement("div");
      titleEl.className = "kv-track-title";
      titleEl.textContent = track.title;
      const artistEl = document.createElement("div");
      artistEl.className = "kv-track-artist";
      artistEl.textContent = authorLine(track.artist, this.store.t("unknown_artist"));
      info.append(titleEl, artistEl);

      const timeEl = document.createElement("div");
      timeEl.className = "kv-track-time";
      timeEl.textContent = clock(track.durationSecs);

      el.append(thumb, info, timeEl);

      el.addEventListener("pointerdown", (ev) => {
        if (ev.button !== 0 || ev.ctrlKey || ev.metaKey || ev.shiftKey) return;
        this.pendingPointer = {
          row,
          title: track.title,
          startX: ev.clientX,
          startY: ev.clientY,
          started: false,
        };
      });

      el.addEventListener("click", (ev) => {
        if (this.store.playlistDrag) return;
        const ctrl = ev.ctrlKey || ev.metaKey;
        const shift = ev.shiftKey;
        if (shift) {
          if (!ctrl) this.store.chosenSelected.clear();
          const anchor = this.store.chosenAnchor;
          if (anchor !== null && anchor < len) {
            for (let r = Math.min(anchor, row); r <= Math.max(anchor, row); r++) {
              this.store.chosenSelected.add(r);
            }
          } else {
            this.store.chosenSelected.add(row);
            this.store.chosenAnchor = row;
          }
          this.refreshStates();
        } else if (ctrl) {
          if (!this.store.chosenSelected.delete(row)) {
            this.store.chosenSelected.add(row);
          }
          this.store.chosenAnchor = row;
          this.refreshStates();
        } else {
          this.store.chosenSelected.clear();
          this.store.chosenSelected.add(row);
          this.store.chosenAnchor = row;
          this.refreshStates();
          void api.playRow(row);
        }
      });

      el.addEventListener("contextmenu", (ev) => {
        ev.preventDefault();
        if (!this.store.chosenSelected.has(row)) {
          this.store.chosenSelected.clear();
          this.store.chosenSelected.add(row);
          this.store.chosenAnchor = row;
          this.refreshStates();
        }
        let rows = Array.from(this.store.chosenSelected)
          .filter((r) => r < len)
          .sort((a, b) => a - b);
        if (rows.length === 0) rows = [row];
        this.store.setContextMenu({
          x: ev.clientX,
          y: ev.clientY,
          kind: {
            type: "playlistTracks",
            rows,
            clickedRow: row,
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

  private onPointerMove = (ev: PointerEvent): void => {
    const p = this.pendingPointer;
    if (!p) return;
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
        rows.length === 1
          ? p.title
          : this.store.t("move_tracks_count", { count: rows.length });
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

    const rect = this.root.getBoundingClientRect();
    if (ev.clientY < rect.top + 28 && ev.clientY > rect.top - 24) {
      this.root.scrollTop -= 8;
    } else if (ev.clientY > rect.bottom - 28 && ev.clientY < rect.bottom + 24) {
      this.root.scrollTop += 8;
    }

    let dropSlot: number | null = null;
    if (
      ev.clientX >= rect.left - 12 &&
      ev.clientX <= rect.right + 12 &&
      ev.clientY >= rect.top - 12 &&
      ev.clientY <= rect.bottom + 12
    ) {
      const relY = ev.clientY - rect.top + this.root.scrollTop;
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
      this.dragBadgeEl.className = "kv-drag-badge";
      document.body.appendChild(this.dragBadgeEl);
    }
    this.dragBadgeEl.textContent = `⇅ ${drag.label}`;
    this.dragBadgeEl.style.left = `${drag.clientX + 14}px`;
    this.dragBadgeEl.style.top = `${drag.clientY + 14}px`;

    if (drag.dropSlot !== null) {
      if (!this.dropLineEl) {
        this.dropLineEl = document.createElement("div");
        this.dropLineEl.className = "kv-drop-line";
        document.body.appendChild(this.dropLineEl);
      }
      const rect = this.root.getBoundingClientRect();
      const rawY = rect.top + drag.dropSlot * this.rowH - this.root.scrollTop;
      const clampedY = Math.min(rect.bottom - 2, Math.max(rect.top + 1, rawY));
      this.dropLineEl.style.left = `${rect.left + 6}px`;
      this.dropLineEl.style.width = `${Math.max(12, rect.width - 12)}px`;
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
