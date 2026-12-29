// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { mountTrackCover } from "../coverArt";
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

type FlatRow =
  | {
      kind: "artist";
      artist: string;
      label: string;
      open: boolean;
      tracks: number[];
      height: number;
      top: number;
    }
  | {
      kind: "album";
      key: string;
      artist: string;
      album: string;
      label: string;
      open: boolean;
      tracks: number[];
      height: number;
      top: number;
    }
  | { kind: "track"; index: number; num: number; tree: boolean; height: number; top: number };

const OVERSCAN = 14;

export class LibraryViewComponent {
  readonly element: HTMLDivElement;
  private readonly headerHost: HTMLDivElement;
  private readonly spacer: HTMLDivElement;
  private readonly store: NeoStore;
  private rows: FlatRow[] = [];
  private renderedRange: [number, number] = [0, 0];
  private scrollRaf: number | null = null;
  private thumbSize = 40;
  private thumbBlur = 0.5;
  private mode: "library" | "album" = "library";
  private albumArtist = "";
  private albumName = "";
  private isGridMode = false;

  constructor(store: NeoStore) {
    this.store = store;
    this.element = document.createElement("div");
    this.element.className = "neo-scroll";
    this.headerHost = document.createElement("div");
    this.spacer = document.createElement("div");
    this.spacer.className = "neo-vspacer";
    this.element.append(this.headerHost, this.spacer);

    this.element.addEventListener("scroll", () => {
      if (this.isGridMode) return;
      if (this.scrollRaf !== null) return;
      this.scrollRaf = requestAnimationFrame(() => {
        this.scrollRaf = null;
        this.renderVisible(false);
      });
    });
  }

  rebuild(): void {
    this.thumbSize = Math.min(96, Math.max(20, this.store.config.thumbSize));
    this.thumbBlur = Math.min(8, Math.max(0, this.store.config.thumbBlur));

    const route = this.store.route;
    if (route.kind === "album") {
      this.mode = "album";
      this.albumArtist = route.artist;
      this.albumName = route.album;
    } else {
      this.mode = "library";
    }

    if (!this.store.library.hasMusicDir && this.store.library.tracks.length === 0) {
      this.isGridMode = false;
      this.rows = [];
      this.headerHost.innerHTML = "";
      this.spacer.style.height = "100%";
      this.spacer.innerHTML = "";
      const empty = document.createElement("div");
      empty.className = "neo-empty-state";
      const art = document.createElement("div");
      art.className = "neo-hero-art is-library";
      art.style.width = "104px";
      art.style.height = "104px";
      art.style.borderRadius = "50%";
      art.innerHTML = iconSvg("musicNote", "currentColor", 44);
      const title = document.createElement("div");
      title.className = "neo-empty-title";
      title.textContent = this.store.t("tab_library");
      const sub = document.createElement("div");
      sub.className = "neo-empty-sub";
      sub.textContent = this.store.t("library_empty_hint");
      const cta = document.createElement("button");
      cta.type = "button";
      cta.className = "neo-btn neo-btn-primary";
      cta.textContent = this.store.t("settings");
      cta.addEventListener("click", () => this.store.openSettings());
      empty.append(art, title, sub, cta);
      this.spacer.appendChild(empty);
      this.renderedRange = [0, 0];
      return;
    }

    if (this.mode === "library" && this.store.libraryMode === "albums") {
      this.renderAlbumsGrid();
      return;
    }

    this.isGridMode = false;
    this.headerHost.innerHTML = "";
    this.headerHost.append(this.buildHero(), this.buildColsHeader());

    const trackRowH = Math.max(52, this.thumbSize + 14);
    const flat: FlatRow[] = [];
    let y = 0;

    if (this.mode === "album") {
      const tracks = this.store.albumTracks(this.albumArtist, this.albumName);
      tracks.forEach((idx, i) => {
        flat.push({
          kind: "track",
          index: idx,
          num: i + 1,
          tree: false,
          height: trackRowH,
          top: y,
        });
        y += trackRowH;
      });
      y += 28;
    } else {
      const forceOpen = this.store.searchQuery.trim().length > 0;
      const groups = this.store.filteredGroups();
      for (const group of groups) {
        const artistOpen = forceOpen || this.store.openArtists.has(group.artist);
        const artistTracks = group.albums.flatMap((a) => a.tracks);
        flat.push({
          kind: "artist",
          artist: group.artist,
          label: group.label,
          open: artistOpen,
          tracks: artistTracks,
          height: 38,
          top: y,
        });
        y += 38;
        if (!artistOpen) continue;

        for (const album of group.albums) {
          const albumOpen = forceOpen || this.store.openAlbums.has(album.key);
          const firstTr = album.tracks.length > 0 ? this.store.trackAt(album.tracks[0]) : undefined;
          flat.push({
            kind: "album",
            key: album.key,
            artist: group.artist,
            album: firstTr?.album ?? "",
            label: album.label,
            open: albumOpen,
            tracks: album.tracks,
            height: 32,
            top: y,
          });
          y += 32;
          if (!albumOpen) continue;

          album.tracks.forEach((idx, i) => {
            flat.push({
              kind: "track",
              index: idx,
              num: i + 1,
              tree: true,
              height: trackRowH,
              top: y,
            });
            y += trackRowH;
          });
        }
      }
      y += 28;
    }

    this.rows = flat;
    this.spacer.style.height = `${y}px`;
    this.renderVisible(true);
  }

  refreshStates(): void {
    const playingIdx = this.store.playback.playingIndex;
    const playing = this.store.playback.playing;
    const nodes = this.spacer.querySelectorAll<HTMLDivElement>(".neo-track-row[data-track-index]");
    for (const el of nodes) {
      const idx = Number(el.dataset.trackIndex);
      const isPlaying = idx === playingIdx;
      el.classList.toggle("is-playing", isPlaying);
      el.classList.toggle("is-selected", this.store.libSelected.has(idx));
      const numBox = el.querySelector<HTMLSpanElement>(".neo-row-num-slot");
      if (numBox) {
        if (isPlaying) {
          numBox.innerHTML = `<span class="neo-eq${playing ? "" : " is-paused"}"><i></i><i></i><i></i></span>`;
        } else {
          numBox.innerHTML = `<span class="neo-row-num">${numBox.dataset.num ?? ""}</span>`;
        }
      }
    }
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

  renderVisible(force: boolean): void {
    if (this.isGridMode) return;
    if (this.rows.length === 0) {
      this.spacer.innerHTML = "";
      this.renderedRange = [0, 0];
      return;
    }
    const listScrollTop = Math.max(0, this.element.scrollTop - this.spacer.offsetTop);
    const viewH = this.element.clientHeight || 540;
    const startIdx = Math.max(0, findRowAt(this.rows, listScrollTop) - OVERSCAN);
    const endIdx = Math.min(
      this.rows.length,
      findRowAt(this.rows, listScrollTop + viewH) + OVERSCAN + 1
    );
    if (!force && startIdx === this.renderedRange[0] && endIdx === this.renderedRange[1]) {
      return;
    }
    this.renderedRange = [startIdx, endIdx];

    const frag = document.createDocumentFragment();
    const playingIdx = this.store.playback.playingIndex;
    const playing = this.store.playback.playing;
    const coverGen = this.store.library.coverGeneration;

    for (let i = startIdx; i < endIdx; i++) {
      const row = this.rows[i];
      const wrap = document.createElement("div");
      wrap.className = "neo-vrow";
      wrap.style.top = `${row.top}px`;
      wrap.style.height = `${row.height}px`;

      if (row.kind === "artist") {
        wrap.appendChild(this.buildArtistRow(row));
      } else if (row.kind === "album") {
        wrap.appendChild(this.buildAlbumRow(row));
      } else {
        const el = this.buildTrackRow(
          row.index,
          row.num,
          row.tree,
          row.height,
          playingIdx,
          playing,
          coverGen
        );
        if (el) wrap.appendChild(el);
      }
      frag.appendChild(wrap);
    }

    this.spacer.innerHTML = "";
    this.spacer.appendChild(frag);
  }

  private renderAlbumsGrid(): void {
    this.isGridMode = true;
    this.rows = [];
    this.renderedRange = [0, 0];
    this.headerHost.innerHTML = "";
    this.headerHost.appendChild(this.buildHero());
    this.spacer.style.height = "auto";
    this.spacer.innerHTML = "";

    const albums = this.store.allAlbums();
    if (albums.length === 0) {
      const empty = document.createElement("div");
      empty.className = "neo-empty-inline";
      empty.textContent = this.store.t("no_album");
      this.spacer.appendChild(empty);
      return;
    }

    const grid = document.createElement("div");
    grid.className = "neo-card-grid";
    const coverGen = this.store.library.coverGeneration;

    for (const al of albums) {
      const card = document.createElement("div");
      card.className = "neo-card";
      const art = document.createElement("div");
      art.className = "neo-card-art";
      mountTrackCover(art, {
        trackIdx: al.coverTrack,
        coverGen,
        rev: this.store.coverRev(al.coverTrack),
        fallbackKey: al.key,
        iconSize: 40,
      });

      const playFab = document.createElement("button");
      playFab.type = "button";
      playFab.className = "neo-card-play";
      playFab.title = this.store.t("ctx_play");
      playFab.innerHTML = iconSvg("play", "currentColor", 18);
      playFab.style.zIndex = "2";
      playFab.addEventListener("click", (ev) => {
        ev.stopPropagation();
        void api.playIndices(al.tracks, al.tracks[0]);
      });
      art.appendChild(playFab);

      const title = document.createElement("div");
      title.className = "neo-card-title";
      title.textContent = al.albumLabel;
      title.title = al.albumLabel;
      const sub = document.createElement("div");
      sub.className = "neo-card-sub";
      sub.textContent = al.artistLabel;

      card.append(art, title, sub);
      card.addEventListener("click", () => {
        this.store.navigate({ kind: "album", artist: al.artist, album: al.album });
      });
      card.addEventListener("contextmenu", (ev) => {
        ev.preventDefault();
        this.store.setContextMenu({
          x: ev.clientX,
          y: ev.clientY,
          kind: {
            type: "libraryTracks",
            tracks: al.tracks,
            playStart: al.tracks[0],
            title: al.albumLabel,
            header: al.albumLabel,
            singleLibraryTrack: false,
          },
          submenuOpen: false,
        });
      });
      grid.appendChild(card);
    }

    this.spacer.appendChild(grid);
  }

  private buildHero(): HTMLElement {
    const box = document.createElement("div");
    box.style.display = "flex";
    box.style.flexDirection = "column";

    const hero = document.createElement("div");
    hero.className = "neo-hero";

    const art = document.createElement("div");
    art.className = "neo-hero-art";

    const meta = document.createElement("div");
    meta.className = "neo-hero-meta";
    const eyebrow = document.createElement("div");
    eyebrow.className = "neo-hero-eyebrow";
    const title = document.createElement("div");
    title.className = "neo-hero-title";
    const sub = document.createElement("div");
    sub.className = "neo-hero-sub";

    let playTracks: number[] = [];
    if (this.mode === "album") {
      playTracks = this.store.albumTracks(this.albumArtist, this.albumName);
      const firstIdx = playTracks[0];
      eyebrow.textContent = this.store.t("meta_field_album");
      title.textContent = this.albumName.length === 0 ? this.store.t("no_album") : this.albumName;
      const totalSecs = playTracks.reduce(
        (acc, idx) => acc + (this.store.trackAt(idx)?.durationSecs ?? 0),
        0
      );
      const span = formatDurationSpan(
        totalSecs,
        (m) => this.store.t("duration_mins", { m }),
        (h, m) => this.store.t("duration_hours_mins", { h, m })
      );
      sub.textContent = `${authorLine(this.albumArtist, this.store.t("unknown_artist"))}  ·  ${this.store.t("playlist_tracks_count", { count: playTracks.length })}  ·  ${span}`;
      if (firstIdx !== undefined) {
        const bgHex = coverColor(this.albumArtist + this.albumName);
        this.store.setAmbientRgb(hexToRgb(bgHex));
        mountTrackCover(art, {
          trackIdx: firstIdx,
          coverGen: this.store.library.coverGeneration,
          rev: this.store.coverRev(firstIdx),
          fallbackKey: this.albumArtist + this.albumName,
          iconSize: 48,
          onLoad: (img) => {
            const sampled = sampleCoverRgb(img);
            this.store.setAmbientRgb(sampled ?? hexToRgb(bgHex));
          },
        });
      } else {
        art.innerHTML = iconSvg("musicNote", "#727272", 48);
      }
    } else {
      art.classList.add("is-library");
      art.innerHTML = iconSvg("musicNote", "currentColor", 56);
      eyebrow.textContent = this.store.t("panel_tracks");
      title.textContent = this.store.t("tab_library");
      const allTracks = this.store.library.tracks;
      playTracks = allTracks.map((t) => t.index);
      const totalSecs = allTracks.reduce((acc, t) => acc + t.durationSecs, 0);
      const span = formatDurationSpan(
        totalSecs,
        (m) => this.store.t("duration_mins", { m }),
        (h, m) => this.store.t("duration_hours_mins", { h, m })
      );
      sub.textContent = `${this.store.t("playlist_tracks_count", { count: allTracks.length })}  ·  ${span}`;
    }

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
      if (playTracks.length > 0) {
        void api.playIndices(playTracks, playTracks[0]);
      }
    });
    actions.appendChild(fab);

    if (this.mode === "album" && playTracks.length > 0) {
      const addBtn = document.createElement("button");
      addBtn.type = "button";
      addBtn.className = "neo-icon-btn";
      addBtn.title = this.store.t("ctx_add_to_playlist");
      addBtn.innerHTML = iconSvg("plus", "currentColor", 20);
      addBtn.addEventListener("click", () => {
        this.store.setModal({
          type: "pickPlaylist",
          tracks: playTracks,
          title: title.textContent ?? "",
        });
      });
      actions.appendChild(addBtn);
    }

    if (this.mode === "library") {
      const spacer = document.createElement("div");
      spacer.className = "neo-action-spacer";
      const toggle = document.createElement("div");
      toggle.className = "neo-mode-toggle";

      const treeBtn = document.createElement("button");
      treeBtn.type = "button";
      treeBtn.className = `neo-mode-btn${this.store.libraryMode === "tree" ? " is-active" : ""}`;
      treeBtn.title = this.store.t("panel_tracks");
      treeBtn.innerHTML = iconSvg("list", "currentColor", 14);
      treeBtn.addEventListener("click", () => this.store.setLibraryMode("tree"));

      const gridBtn = document.createElement("button");
      gridBtn.type = "button";
      gridBtn.className = `neo-mode-btn${this.store.libraryMode === "albums" ? " is-active" : ""}`;
      gridBtn.title = this.store.t("meta_field_album");
      gridBtn.innerHTML = iconSvg("grid", "currentColor", 13);
      gridBtn.addEventListener("click", () => this.store.setLibraryMode("albums"));

      toggle.append(treeBtn, gridBtn);
      actions.append(spacer, toggle);
    }

    box.append(hero, actions);
    return box;
  }

  private buildColsHeader(): HTMLElement {
    const el = document.createElement("div");
    el.className = "neo-track-cols";
    el.innerHTML =
      `<div class="neo-col-idx">#</div>` +
      `<div class="neo-col-title">${escapeMini(this.store.t("meta_field_title"))}</div>` +
      `<div class="neo-col-time">${iconSvg("clock", "currentColor", 14)}</div>`;
    return el;
  }

  private buildArtistRow(row: Extract<FlatRow, { kind: "artist" }>): HTMLElement {
    const el = document.createElement("div");
    el.className = "neo-disclosure neo-disclosure-artist";
    el.innerHTML =
      `<span class="neo-disclosure-chevron${row.open ? " is-open" : ""}">${iconSvg("right", "currentColor", 12)}</span>` +
      `<span class="neo-disclosure-label"></span>` +
      `<span class="neo-disclosure-count">${row.tracks.length}</span>`;
    el.querySelector(".neo-disclosure-label")!.textContent = row.label;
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
    el.className = "neo-disclosure neo-disclosure-album";
    el.innerHTML =
      `<span class="neo-disclosure-chevron${row.open ? " is-open" : ""}">${iconSvg("right", "currentColor", 11)}</span>` +
      `<span class="neo-disclosure-label"></span>` +
      `<span class="neo-disclosure-count">${row.tracks.length}</span>`;
    el.querySelector(".neo-disclosure-label")!.textContent = row.label;

    const openBtn = document.createElement("button");
    openBtn.type = "button";
    openBtn.className = "neo-album-open-btn";
    openBtn.title = this.store.t("meta_field_album");
    openBtn.innerHTML = iconSvg("forward", "currentColor", 12);
    openBtn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      this.store.navigate({ kind: "album", artist: row.artist, album: row.album });
    });
    el.appendChild(openBtn);

    el.addEventListener("click", () => {
      if (this.store.openAlbums.has(row.key)) this.store.openAlbums.delete(row.key);
      else this.store.openAlbums.add(row.key);
      this.rebuild();
    });
    el.addEventListener("dblclick", (ev) => {
      ev.stopPropagation();
      this.store.navigate({ kind: "album", artist: row.artist, album: row.album });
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
    num: number,
    tree: boolean,
    height: number,
    playingIdx: number | null,
    playing: boolean,
    coverGen: number
  ): HTMLElement | null {
    const track = this.store.trackAt(index);
    if (!track) return null;

    const el = document.createElement("div");
    const isPlaying = playingIdx === index;
    el.className = `neo-track-row${tree ? " is-tree" : ""}${isPlaying ? " is-playing" : ""}${this.store.libSelected.has(index) ? " is-selected" : ""}`;
    el.dataset.trackIndex = String(index);

    const idxEl = document.createElement("div");
    idxEl.className = "neo-row-idx";
    const numSlot = document.createElement("span");
    numSlot.className = "neo-row-num-slot";
    numSlot.dataset.num = String(num);
    if (isPlaying) {
      numSlot.innerHTML = `<span class="neo-eq${playing ? "" : " is-paused"}"><i></i><i></i><i></i></span>`;
    } else {
      numSlot.innerHTML = `<span class="neo-row-num">${num}</span>`;
    }
    const playIcon = document.createElement("span");
    playIcon.className = "neo-row-play";
    playIcon.innerHTML = iconSvg("play", "currentColor", 13);
    idxEl.append(numSlot, playIcon);

    const artSide = Math.max(24, Math.min(this.thumbSize, height - 12));
    const thumb = document.createElement("div");
    thumb.className = "neo-thumb";
    thumb.style.width = `${artSide}px`;
    thumb.style.height = `${artSide}px`;
    mountTrackCover(thumb, {
      trackIdx: index,
      coverGen,
      rev: this.store.coverRev(index),
      fallbackKey: track.path,
      iconSize: Math.max(12, Math.round(artSide * 0.45)),
      blurPx: this.thumbBlur,
    });

    const info = document.createElement("div");
    info.className = "neo-track-info";
    const titleEl = document.createElement("div");
    titleEl.className = "neo-track-title";
    titleEl.textContent = track.title;
    const subEl = document.createElement("div");
    subEl.className = "neo-track-sub";
    subEl.textContent = authorLine(track.artist, this.store.t("unknown_artist"));
    info.append(titleEl, subEl);

    const rowActions = document.createElement("div");
    rowActions.className = "neo-row-actions";
    const addBtn = document.createElement("button");
    addBtn.type = "button";
    addBtn.className = "neo-icon-btn";
    addBtn.title = this.store.t("ctx_add_to_playlist");
    addBtn.innerHTML = iconSvg("plus", "currentColor", 14);
    addBtn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      this.store.setModal({ type: "pickPlaylist", tracks: [index], title: track.title });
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
          type: "libraryTracks",
          tracks: [index],
          playStart: index,
          title: track.title,
          header: null,
          singleLibraryTrack: true,
        },
        submenuOpen: false,
      });
    });
    rowActions.append(addBtn, moreBtn);

    const timeEl = document.createElement("div");
    timeEl.className = "neo-track-time";
    timeEl.textContent = clock(track.durationSecs);

    el.append(idxEl, thumb, info, rowActions, timeEl);

    el.addEventListener("click", (ev) => {
      const ctrl = ev.ctrlKey || ev.metaKey;
      const shift = ev.shiftKey;
      if (shift) {
        if (!ctrl) this.store.libSelected.clear();
        const visible =
          this.mode === "album"
            ? this.store.albumTracks(this.albumArtist, this.albumName)
            : this.store.visibleLibraryOrder();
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
        if (!this.store.libSelected.delete(index)) this.store.libSelected.add(index);
        this.store.libAnchor = index;
        this.refreshStates();
      } else {
        this.store.libSelected.clear();
        this.store.libSelected.add(index);
        this.store.libAnchor = index;
        this.refreshStates();
        if (this.mode === "album") {
          void api.playIndices(
            this.store.albumTracks(this.albumArtist, this.albumName),
            index
          );
        } else {
          void api.playLibraryTrack(index);
        }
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
      const visible =
        this.mode === "album"
          ? this.store.albumTracks(this.albumArtist, this.albumName)
          : this.store.visibleLibraryOrder();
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
}

function findRowAt(rows: FlatRow[], y: number): number {
  let lo = 0;
  let hi = rows.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (rows[mid].top + rows[mid].height <= y) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

function escapeMini(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
