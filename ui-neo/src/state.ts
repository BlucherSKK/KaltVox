// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { resolveNeoAccent } from "./accent";
import { albumKey, authorLine } from "./format";
import type {
  AlbumCardInfo,
  ArtistGroup,
  BootstrapDto,
  ConfigDto,
  ContextMenuState,
  CoversReadyPayload,
  LibraryDisplayMode,
  LibraryDto,
  ModalState,
  NeoRoute,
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

function sameRoute(a: NeoRoute, b: NeoRoute): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === "playlist" && b.kind === "playlist") return a.index === b.index;
  if (a.kind === "album" && b.kind === "album") {
    return a.artist === b.artist && a.album === b.album;
  }
  return true;
}

export class NeoStore {
  config!: ConfigDto;
  library!: LibraryDto;
  playback!: PlaybackDto;

  route: NeoRoute = { kind: "library" };
  private history: NeoRoute[] = [{ kind: "library" }];
  private historyIdx = 0;

  libraryMode: LibraryDisplayMode = "tree";
  searchQuery = "";
  sidebarCollapsed = false;
  rightPanelOpen = true;
  ambientRgb: [number, number, number] = [30, 122, 72];
  pendingPlaylistName: string | null = null;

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
    this.ambientRgb = resolveNeoAccent(bootstrap.config.accentColor).ambientRgb;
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
    this.emit("route");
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
    if (this.pendingPlaylistName !== null) {
      const target = next.playlists.find((p) => p.name === this.pendingPlaylistName);
      if (target) {
        this.pendingPlaylistName = null;
        this.route = { kind: "playlist", index: target.index };
        this.history = this.history.slice(0, this.historyIdx + 1);
        this.history.push(this.route);
        this.historyIdx = this.history.length - 1;
        this.emit("route");
      }
    }
    if (this.route.kind === "playlist") {
      if (!next.playlists[this.route.index]) {
        this.route = { kind: "playlists" };
        this.emit("route");
      }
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
      this.emit("route");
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

  /**
   * The boot splash stays up until the on-disk cache has been applied.
   * A directory scan that follows can use the in-shell scan view.
   * Donut test builds skip the cache read and reveal the shell immediately.
   */
  cacheHydrated(): boolean {
    if (this.isDonutTestMode()) return true;
    if (!this.config.musicDir) return true;
    if (this.playback.libraryReady) return true;
    return this.library.generation > 0;
  }

  navigate(next: NeoRoute): void {
    if (sameRoute(this.route, next)) return;
    this.route = next;
    this.history = this.history.slice(0, this.historyIdx + 1);
    this.history.push(next);
    this.historyIdx = this.history.length - 1;
    this.emit("route");
  }

  canGoBack(): boolean {
    return this.historyIdx > 0;
  }

  canGoForward(): boolean {
    return this.historyIdx < this.history.length - 1;
  }

  goBack(): void {
    if (!this.canGoBack()) return;
    this.historyIdx--;
    this.route = this.history[this.historyIdx];
    this.emit("route");
  }

  goForward(): void {
    if (!this.canGoForward()) return;
    this.historyIdx++;
    this.route = this.history[this.historyIdx];
    this.emit("route");
  }

  setLibraryMode(mode: LibraryDisplayMode): void {
    if (this.libraryMode === mode) return;
    this.libraryMode = mode;
    this.emit("ui");
  }

  setSearchQuery(query: string): void {
    if (this.searchQuery === query) return;
    this.searchQuery = query;
    this.emit("search");
  }

  toggleSidebar(): void {
    this.sidebarCollapsed = !this.sidebarCollapsed;
    this.emit("ui");
  }

  toggleRightPanel(): void {
    this.rightPanelOpen = !this.rightPanelOpen;
    this.emit("ui");
  }

  setAmbientRgb(rgb: [number, number, number]): void {
    if (
      this.ambientRgb[0] === rgb[0] &&
      this.ambientRgb[1] === rgb[1] &&
      this.ambientRgb[2] === rgb[2]
    ) {
      return;
    }
    this.ambientRgb = rgb;
    this.emit("ambient");
  }

  openSettings(): void {
    this.settingsSnapshot = {
      musicDir: this.config.musicDir,
      thumbSize: this.config.thumbSize,
      thumbBlur: this.config.thumbBlur,
      language: this.config.language,
      accentColor: this.config.accentColor ?? null,
      discordRpc: this.config.discordRpc,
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

  filteredGroups(): ArtistGroup[] {
    const q = this.searchQuery.trim().toLowerCase();
    const all = this.groups();
    if (!q) return all;
    const out: ArtistGroup[] = [];
    for (const group of all) {
      const artistMatches = group.label.toLowerCase().includes(q);
      const albums: ArtistGroup["albums"] = [];
      for (const album of group.albums) {
        const albumMatches = artistMatches || album.label.toLowerCase().includes(q);
        if (albumMatches) {
          albums.push(album);
        } else {
          const tracks = album.tracks.filter((idx) => {
            const tr = this.trackAt(idx);
            return tr ? tr.title.toLowerCase().includes(q) : false;
          });
          if (tracks.length > 0) {
            albums.push({ ...album, tracks });
          }
        }
      }
      if (albums.length > 0) {
        out.push({ ...group, albums });
      }
    }
    return out;
  }

  allAlbums(): AlbumCardInfo[] {
    const out: AlbumCardInfo[] = [];
    for (const group of this.filteredGroups()) {
      for (const album of group.albums) {
        if (album.tracks.length === 0) continue;
        const firstTrack = this.trackAt(album.tracks[0]);
        out.push({
          artist: group.artist,
          artistLabel: group.label,
          album: firstTrack?.album ?? "",
          albumLabel: album.label,
          key: album.key,
          tracks: album.tracks,
          coverTrack: album.tracks[0],
        });
      }
    }
    return out;
  }

  albumTracks(artist: string, album: string): number[] {
    const out: number[] = [];
    for (const t of this.library.tracks) {
      if (t.artist === artist && t.album === album) {
        out.push(t.index);
      }
    }
    return out;
  }

  visibleLibraryOrder(): number[] {
    const forceOpen = this.searchQuery.trim().length > 0;
    const out: number[] = [];
    for (const group of this.filteredGroups()) {
      if (!forceOpen && !this.openArtists.has(group.artist)) continue;
      for (const album of group.albums) {
        if (!forceOpen && !this.openAlbums.has(album.key)) continue;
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
      this.route = { kind: "playlist", index: this.library.selectedPlaylist };
      this.history = [this.route];
      this.historyIdx = 0;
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
