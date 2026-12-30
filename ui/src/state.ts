// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { albumKey, authorLine } from "./format";
import { blockVisible, findBlock } from "./layout";
import type {
  ArtistGroup,
  BootstrapDto,
  CenterTab,
  ConfigDto,
  ContextMenuState,
  CoversReadyPayload,
  LibraryDto,
  ModalState,
  PlaybackDto,
  PlaylistDragState,
  PlaylistMembership,
  SettingsSnapshot,
  StoreChannel,
  TrackDto,
} from "./types";

type Listener = () => void;

export function makeLoadingBootstrap(config: ConfigDto): BootstrapDto {
  const hasMusicDir = Boolean(config.musicDir);
  const isDonutTest = config.donutTestMode === "scan" || config.donutTestMode === "cache";
  return {
    config,
    library: {
      generation: 0,
      coverGeneration: 0,
      hasMusicDir,
      tracks: [],
      playlists: [],
      sidebar: [],
      selectedPlaylist: null,
    },
    playback: {
      playing: false,
      playingIndex: null,
      positionSecs: 0,
      durationSecs: 0,
      volume: config.volume,
      selectedPlaylist: null,
      libraryReady: !hasMusicDir && !isDonutTest,
      isScanning: hasMusicDir,
      scanProgress: null,
      notice: "",
      coverGeneration: 0,
      libraryGeneration: 0,
    },
  };
}

export class AppStore {
  config!: ConfigDto;
  library!: LibraryDto;
  playback!: PlaybackDto;

  centerTab: CenterTab = "library";
  followedPlaylist = false;
  openArtists = new Set<string>();
  openAlbums = new Set<string>();
  foldsReady = false;

  libSelected = new Set<number>();
  libAnchor: number | null = null;
  chosenSelected = new Set<number>();
  chosenAnchor: number | null = null;
  chosenPlaylistId: number | null = null;

  settingsOpen = false;
  settingsSnapshot: SettingsSnapshot | null = null;
  contextMenu: ContextMenuState | null = null;
  modal: ModalState | null = null;
  playlistDrag: PlaylistDragState | null = null;

  private coverRevs = new Map<number, number>();
  lastUpdatedCovers = new Set<number>();
  private trackByPath = new Map<string, number>();
  private cachedGroups: ArtistGroup[] = [];
  private cachedGroupsGen = -1;
  private listeners = new Map<StoreChannel, Set<Listener>>();

  constructor(bootstrap: BootstrapDto) {
    this.config = bootstrap.config;
    this.library = bootstrap.library;
    this.playback = bootstrap.playback;
    this.rebuildPathMap();
    this.followPlaylist();
    this.prepareFolds();
  }

  on(channel: StoreChannel, fn: Listener): () => void {
    let set = this.listeners.get(channel);
    if (!set) {
      set = new Set();
      this.listeners.set(channel, set);
    }
    set.add(fn);
    return () => set?.delete(fn);
  }

  emit(channel: StoreChannel): void {
    const set = this.listeners.get(channel);
    if (!set) return;
    for (const fn of set) fn();
  }

  t(key: string, vars?: Record<string, string | number>): string {
    let text = this.config.translations?.[key] ?? key;
    if (vars) {
      for (const [k, v] of Object.entries(vars)) {
        text = text.replaceAll(`{${k}}`, String(v));
      }
    }
    return text;
  }

  applyBootstrap(next: BootstrapDto): void {
    const prevLang = this.config.resolvedLanguage;
    this.config = next.config;
    if (next.config.resolvedLanguage !== prevLang) {
      this.cachedGroupsGen = -1;
    }
    this.playback = next.playback;
    this.emit("config");
    this.setLibrary(next.library);
    this.emit("playback");
    this.emit("ui");
  }

  setConfig(next: ConfigDto): void {
    const prevLang = this.config.resolvedLanguage;
    this.config = next;
    if (next.resolvedLanguage !== prevLang) {
      this.cachedGroupsGen = -1;
    }
    this.emit("config");
  }

  setLibrary(next: LibraryDto): void {
    const prevCoverGen = this.library.coverGeneration;
    this.library = next;
    this.rebuildPathMap();
    if (next.coverGeneration !== prevCoverGen) {
      this.coverRevs.clear();
      this.libSelected.clear();
      this.libAnchor = null;
      this.chosenSelected.clear();
      this.chosenAnchor = null;
      this.chosenPlaylistId = null;
      this.contextMenu = null;
      this.modal = null;
      this.playlistDrag = null;
      this.emit("covers");
      this.emit("ui");
    }
    if (this.chosenPlaylistId !== next.selectedPlaylist) {
      this.chosenPlaylistId = next.selectedPlaylist;
      this.chosenSelected.clear();
      this.chosenAnchor = null;
      this.playlistDrag = null;
    }
    const sidebarLen = next.sidebar.length;
    for (const row of Array.from(this.chosenSelected)) {
      if (row >= sidebarLen) this.chosenSelected.delete(row);
    }
    if (this.chosenAnchor !== null && this.chosenAnchor >= sidebarLen) {
      this.chosenAnchor = null;
    }
    this.followPlaylist();
    this.prepareFolds();
    if (this.centerTab === "chosen" && this.selectedPlaylistName() === null) {
      this.centerTab = "library";
    }
    this.emit("library");
  }

  setPlayback(next: PlaybackDto): void {
    const prevReady = this.playback.libraryReady;
    this.playback = next;
    if (prevReady !== next.libraryReady) {
      this.followPlaylist();
      this.prepareFolds();
      this.emit("library");
      this.emit("ui");
    }
    this.emit("playback");
  }

  applyCoversReady(payload: CoversReadyPayload): number[] {
    if (payload.coverGeneration !== this.library.coverGeneration) return [];
    const indices: number[] = [];
    this.lastUpdatedCovers.clear();
    for (const path of payload.paths) {
      const idx = this.trackByPath.get(path);
      if (idx !== undefined) {
        this.coverRevs.set(idx, (this.coverRevs.get(idx) ?? 0) + 1);
        this.lastUpdatedCovers.add(idx);
        indices.push(idx);
      }
    }
    if (indices.length > 0) this.emit("covers");
    return indices;
  }

  coverRev(trackIndex: number): number {
    return this.coverRevs.get(trackIndex) ?? 0;
  }

  trackAt(index: number): TrackDto | undefined {
    return this.library.tracks[index];
  }

  selectedPlaylistName(): string | null {
    const idx = this.library.selectedPlaylist;
    if (idx === null) return null;
    return this.library.playlists[idx]?.name ?? null;
  }

  isDonutTestMode(): boolean {
    return this.config.donutTestMode === "scan" || this.config.donutTestMode === "cache";
  }

  isVisualizerVisible(): boolean {
    if (this.centerTab === "signal") return true;
    const block = findBlock(this.config, "visualizer");
    return block ? blockVisible(block) : false;
  }

  setCenterTab(tab: CenterTab): void {
    if (this.centerTab === tab) return;
    this.centerTab = tab;
    this.emit("ui");
  }

  openSettings(): void {
    this.settingsSnapshot = {
      musicDir: this.config.musicDir,
      thumbSize: this.config.thumbSize,
      thumbBlur: this.config.thumbBlur,
      language: this.config.language,
      accentColor: this.config.accentColor ?? null,
      discordRpc: this.config.discordRpc,
      discordClientId: this.config.discordClientId,
    };
    this.settingsOpen = true;
    this.contextMenu = null;
    this.emit("ui");
  }

  closeSettings(): void {
    this.settingsOpen = false;
    this.settingsSnapshot = null;
    this.emit("ui");
  }

  setContextMenu(menu: ContextMenuState | null): void {
    this.contextMenu = menu;
    this.emit("ui");
  }

  setModal(modal: ModalState | null): void {
    this.modal = modal;
    this.emit("ui");
  }

  setPlaylistDrag(drag: PlaylistDragState | null): void {
    this.playlistDrag = drag;
    this.emit("ui");
  }

  playlistMembership(playlistIndex: number, trackIndices: number[]): PlaylistMembership {
    const list = this.library.playlists[playlistIndex];
    if (!list) return "none";
    const entrySet = new Set(list.entries);
    const unique = new Set(trackIndices);
    if (unique.size === 0) return "none";
    let matched = 0;
    for (const idx of unique) {
      if (entrySet.has(idx)) matched++;
    }
    if (matched === 0) return "none";
    return matched === unique.size ? "all" : "some";
  }

  groups(): ArtistGroup[] {
    if (this.cachedGroupsGen === this.library.generation) {
      return this.cachedGroups;
    }
    this.cachedGroupsGen = this.library.generation;
    const artists: ArtistGroup[] = [];
    const artistMap = new Map<string, ArtistGroup>();
    const albumMap = new Map<string, ArtistGroup["albums"][number]>();

    for (const track of this.library.tracks) {
      let artistGroup = artistMap.get(track.artist);
      if (!artistGroup) {
        artistGroup = {
          artist: track.artist,
          label: authorLine(track.artist, this.t("unknown_artist")),
          albums: [],
        };
        artistMap.set(track.artist, artistGroup);
        artists.push(artistGroup);
      }
      const key = albumKey(track.artist, track.album);
      let albumGroup = albumMap.get(key);
      if (!albumGroup) {
        albumGroup = {
          key,
          label: track.album.length === 0 ? this.t("no_album") : track.album,
          tracks: [],
        };
        albumMap.set(key, albumGroup);
        artistGroup.albums.push(albumGroup);
      }
      albumGroup.tracks.push(track.index);
    }

    artists.sort((a, b) => a.label.toLowerCase().localeCompare(b.label.toLowerCase()));
    for (const artist of artists) {
      artist.albums.sort((a, b) => a.label.toLowerCase().localeCompare(b.label.toLowerCase()));
    }
    this.cachedGroups = artists;
    return artists;
  }

  visibleLibraryOrder(): number[] {
    const out: number[] = [];
    for (const group of this.groups()) {
      if (!this.openArtists.has(group.artist)) continue;
      for (const album of group.albums) {
        if (!this.openAlbums.has(album.key)) continue;
        for (const idx of album.tracks) out.push(idx);
      }
    }
    return out;
  }

  resetFolds(): void {
    this.foldsReady = false;
    this.followedPlaylist = false;
    this.openArtists.clear();
    this.openAlbums.clear();
  }

  private rebuildPathMap(): void {
    this.trackByPath.clear();
    for (const t of this.library.tracks) {
      this.trackByPath.set(t.path, t.index);
    }
  }

  private followPlaylist(): void {
    if (this.followedPlaylist || !this.playback.libraryReady) return;
    if (this.library.selectedPlaylist !== null) {
      this.centerTab = "chosen";
      this.followedPlaylist = true;
    }
  }

  private prepareFolds(): void {
    if (!this.playback.libraryReady) {
      if (this.foldsReady) {
        this.foldsReady = false;
        this.openArtists.clear();
        this.openAlbums.clear();
      }
      return;
    }
    if (this.foldsReady || this.library.tracks.length === 0) return;
    for (const track of this.library.tracks) {
      this.openArtists.add(track.artist);
      this.openAlbums.add(albumKey(track.artist, track.album));
    }
    this.foldsReady = true;
  }
}
