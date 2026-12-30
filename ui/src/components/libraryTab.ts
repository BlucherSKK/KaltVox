// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { authorLine, clock } from "../format";
import { iconSvg } from "../icons";
import type { AppStore } from "../state";

type FlatRow =
  | { kind: "artist"; artist: string; label: string; open: boolean; tracks: number[]; height: number; top: number }
  | { kind: "album"; key: string; label: string; open: boolean; tracks: number[]; height: number; top: number }
  | { kind: "track"; index: number; height: number; top: number };

const OVERSCAN = 14;

export class LibraryTabComponent {
  private readonly root: HTMLDivElement;
  private readonly spacer: HTMLDivElement;
  private readonly store: AppStore;
  private rows: FlatRow[] = [];
  private totalHeight = 0;
  private renderedRange: [number, number] = [0, 0];
  private thumbSize = 36;
  private thumbBlur = 0.5;
  private scrollRaf: number | null = null;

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
  }

  get element(): HTMLElement {
    return this.root;
  }

  rebuild(): void {
    this.thumbSize = Math.min(96, Math.max(20, this.store.config.thumbSize));
    this.thumbBlur = Math.min(8, Math.max(0, this.store.config.thumbBlur));

    if (!this.store.library.hasMusicDir && this.store.library.tracks.length === 0) {
      this.rows = [];
      this.totalHeight = 0;
      this.spacer.style.height = "auto";
      this.spacer.innerHTML = "";
      const head = document.createElement("div");
      head.className = "kv-empty-hint";
      head.style.color = "var(--kv-accent)";
      head.textContent = this.store.t("tab_library");
      const hint = document.createElement("div");
      hint.className = "kv-empty-hint";
      hint.textContent = this.store.t("library_empty_hint");
      this.spacer.append(head, hint);
      this.renderedRange = [0, 0];
      return;
    }

    const trackRowH = Math.max(28, this.thumbSize + 8);
    const flat: FlatRow[] = [];
    let y = 0;

    for (const group of this.store.groups()) {
      const artistOpen = this.store.openArtists.has(group.artist);
      const artistTracks = group.albums.flatMap((a) => a.tracks);
      flat.push({
        kind: "artist",
        artist: group.artist,
        label: group.label,
        open: artistOpen,
        tracks: artistTracks,
        height: 26,
        top: y,
      });
      y += 26;
      if (!artistOpen) continue;

      for (const album of group.albums) {
        const albumOpen = this.store.openAlbums.has(album.key);
        flat.push({
          kind: "album",
          key: album.key,
          label: album.label,
          open: albumOpen,
          tracks: album.tracks,
          height: 22,
          top: y,
        });
        y += 22;
        if (!albumOpen) continue;

        for (const idx of album.tracks) {
          flat.push({
            kind: "track",
            index: idx,
            height: trackRowH,
            top: y,
          });
          y += trackRowH;
        }
      }
    }

    this.rows = flat;
    this.totalHeight = y;
    this.spacer.style.height = `${y}px`;
    this.renderVisible(true);
  }

  refreshStates(): void {
    const playingIdx = this.store.playback.playingIndex;
    const nodes = this.spacer.querySelectorAll<HTMLDivElement>(".kv-track-row[data-track-index]");
    for (const el of nodes) {
      const idx = Number(el.dataset.trackIndex);
      el.classList.toggle("is-playing", idx === playingIdx);
      el.classList.toggle("is-selected", this.store.libSelected.has(idx));
    }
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

  renderVisible(force: boolean): void {
    if (this.rows.length === 0) return;
    const scrollTop = this.root.scrollTop;
    const viewH = this.root.clientHeight || 500;
    const startIdx = Math.max(0, findRowAt(this.rows, scrollTop) - OVERSCAN);
    const endIdx = Math.min(this.rows.length, findRowAt(this.rows, scrollTop + viewH) + OVERSCAN + 1);

    if (!force && startIdx === this.renderedRange[0] && endIdx === this.renderedRange[1]) {
      return;
    }
    this.renderedRange = [startIdx, endIdx];

    const frag = document.createDocumentFragment();
    const playingIdx = this.store.playback.playingIndex;
    const coverGen = this.store.library.coverGeneration;

    for (let i = startIdx; i < endIdx; i++) {
      const row = this.rows[i];
      const wrap = document.createElement("div");
      wrap.className = "kv-vrow";
      wrap.style.top = `${row.top}px`;
      wrap.style.height = `${row.height}px`;

      if (row.kind === "artist") {
        wrap.appendChild(this.buildArtistRow(row));
      } else if (row.kind === "album") {
        wrap.appendChild(this.buildAlbumRow(row));
      } else {
        const el = this.buildTrackRow(row.index, row.height, playingIdx, coverGen);
        if (el) wrap.appendChild(el);
      }
      frag.appendChild(wrap);
    }

    this.spacer.innerHTML = "";
    this.spacer.appendChild(frag);
  }

  private buildArtistRow(row: Extract<FlatRow, { kind: "artist" }>): HTMLElement {
    const el = document.createElement("div");
    el.className = "kv-disclosure kv-disclosure-artist";
    el.innerHTML = `${iconSvg(row.open ? "down" : "right", "var(--kv-amber)", 10)}<span></span>`;
    el.querySelector("span")!.textContent = row.label;
    el.addEventListener("click", () => {
      if (this.store.openArtists.has(row.artist)) this.store.openArtists.delete(row.artist);
      else this.store.openArtists.add(row.artist);
      this.rebuild();
    });
    el.addEventListener("contextmenu", (ev) => {
      ev.preventDefault();
      if (row.tracks.length === 0) return;
      this.store.setContextMenu({
        x: ev.clientX,
        y: ev.clientY,
        kind: {
          type: "libraryTracks",
          tracks: row.tracks,
          playStart: row.tracks[0],
          title: row.label,
          header: row.label,
          singleLibraryTrack: false,
        },
        submenuOpen: false,
      });
    });
    return el;
  }

  private buildAlbumRow(row: Extract<FlatRow, { kind: "album" }>): HTMLElement {
    const el = document.createElement("div");
    el.className = "kv-disclosure kv-disclosure-album";
    el.innerHTML = `${iconSvg(row.open ? "down" : "right", "#c4b49a", 10)}<span></span>`;
    el.querySelector("span")!.textContent = row.label;
    el.addEventListener("click", () => {
      if (this.store.openAlbums.has(row.key)) this.store.openAlbums.delete(row.key);
      else this.store.openAlbums.add(row.key);
      this.rebuild();
    });
    el.addEventListener("contextmenu", (ev) => {
      ev.preventDefault();
      if (row.tracks.length === 0) return;
      this.store.setContextMenu({
        x: ev.clientX,
        y: ev.clientY,
        kind: {
          type: "libraryTracks",
          tracks: row.tracks,
          playStart: row.tracks[0],
          title: row.label,
          header: row.label,
          singleLibraryTrack: false,
        },
        submenuOpen: false,
      });
    });
    return el;
  }

  private buildTrackRow(
    index: number,
    height: number,
    playingIdx: number | null,
    coverGen: number
  ): HTMLElement | null {
    const track = this.store.trackAt(index);
    if (!track) return null;

    const el = document.createElement("div");
    el.className = "kv-track-row is-lib";
    if (playingIdx === index) el.classList.add("is-playing");
    if (this.store.libSelected.has(index)) el.classList.add("is-selected");
    el.dataset.trackIndex = String(index);

    const artSide = Math.max(16, Math.min(this.thumbSize, height - 6));
    const thumb = document.createElement("div");
    thumb.className = "kv-thumb";
    thumb.style.width = `${artSide}px`;
    thumb.style.height = `${artSide}px`;

    const img = document.createElement("img");
    img.dataset.coverTrack = String(index);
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
    img.src = coverUrl(index, coverGen, this.store.coverRev(index));
    if (img.complete && img.naturalWidth > 0) {
      img.style.visibility = "visible";
    }
    thumb.appendChild(img);

    const info = document.createElement("div");
    info.className = "kv-track-info";
    const titleEl = document.createElement("div");
    titleEl.className = "kv-track-title";
    titleEl.textContent = track.title;
    titleEl.title = `${track.title} — ${authorLine(track.artist, this.store.t("unknown_artist"))}`;
    info.appendChild(titleEl);

    const timeEl = document.createElement("div");
    timeEl.className = "kv-track-time";
    timeEl.textContent = clock(track.durationSecs);

    el.append(thumb, info, timeEl);

    el.addEventListener("click", (ev) => {
      const ctrl = ev.ctrlKey || ev.metaKey;
      const shift = ev.shiftKey;
      if (shift) {
        if (!ctrl) this.store.libSelected.clear();
        const visible = this.store.visibleLibraryOrder();
        const a = this.store.libAnchor !== null ? visible.indexOf(this.store.libAnchor) : -1;
        const b = visible.indexOf(index);
        if (a !== -1 && b !== -1) {
          for (let k = Math.min(a, b); k <= Math.max(a, b); k++) {
            this.store.libSelected.add(visible[k]);
          }
        } else {
          this.store.libSelected.add(index);
          this.store.libAnchor = index;
        }
        this.refreshStates();
      } else if (ctrl) {
        if (!this.store.libSelected.delete(index)) {
          this.store.libSelected.add(index);
        }
        this.store.libAnchor = index;
        this.refreshStates();
      } else {
        this.store.libSelected.clear();
        this.store.libSelected.add(index);
        this.store.libAnchor = index;
        this.refreshStates();
        void api.playLibraryTrack(index);
      }
    });

    el.addEventListener("contextmenu", (ev) => {
      ev.preventDefault();
      if (!this.store.libSelected.has(index)) {
        this.store.libSelected.clear();
        this.store.libSelected.add(index);
        this.store.libAnchor = index;
        this.refreshStates();
      }
      const visible = this.store.visibleLibraryOrder();
      let tracks = visible.filter((t) => this.store.libSelected.has(t));
      if (tracks.length === 0) tracks = [index];
      const single = tracks.length === 1;
      const title = single
        ? track.title
        : this.store.t("selected_tracks_count", { count: tracks.length });
      this.store.setContextMenu({
        x: ev.clientX,
        y: ev.clientY,
        kind: {
          type: "libraryTracks",
          tracks,
          playStart: index,
          title,
          header: single ? null : title,
          singleLibraryTrack: single,
        },
        submenuOpen: false,
      });
    });

    return el;
  }

  scrollHeight(): number {
    return this.totalHeight;
  }
}

function findRowAt(rows: FlatRow[], y: number): number {
  let lo = 0;
  let hi = rows.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (rows[mid].top + rows[mid].height <= y) {
      lo = mid + 1;
    } else {
      hi = mid;
    }
  }
  return lo;
}
