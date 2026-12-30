// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export interface BlockDto {
  name: string;
  props: Record<string, string>;
}

export interface LanguageOptionDto {
  code: string;
  nativeName: string;
}

export interface ConfigDto {
  musicDir: string | null;
  volume: number;
  lastPlaylist: string | null;
  language: string | null;
  accentColor: string | null;
  resolvedLanguage: string;
  translations: Record<string, string>;
  availableLanguages: LanguageOptionDto[];
  windowWidth: number;
  windowHeight: number;
  thumbSize: number;
  thumbBlur: number;
  discordRpc: boolean;
  discordClientId: string;
  loadError: string | null;
  blocks: BlockDto[];
  donutTestMode: "" | "scan" | "cache";
  testui: boolean;
}

export interface TrackDto {
  index: number;
  path: string;
  title: string;
  artist: string;
  album: string;
  durationSecs: number;
  metaLine: string;
}

export interface PlaylistDto {
  index: number;
  name: string;
  entries: number[];
}

export interface LibraryDto {
  generation: number;
  coverGeneration: number;
  hasMusicDir: boolean;
  tracks: TrackDto[];
  playlists: PlaylistDto[];
  sidebar: number[];
  selectedPlaylist: number | null;
}

export interface PlaybackDto {
  playing: boolean;
  playingIndex: number | null;
  positionSecs: number;
  durationSecs: number;
  volume: number;
  selectedPlaylist: number | null;
  libraryReady: boolean;
  isScanning: boolean;
  scanProgress: [number, number] | null;
  notice: string;
  coverGeneration: number;
  libraryGeneration: number;
}

export interface BootstrapDto {
  config: ConfigDto;
  library: LibraryDto;
  playback: PlaybackDto;
}

export interface VisualizerDto {
  playing: boolean;
  levels: number[];
}

export interface TrackMetadataDto {
  title: string;
  artist: string;
  albumArtist: string;
  album: string;
  year: string;
  trackNumber: string;
  trackTotal: string;
  discNumber: string;
  discTotal: string;
  genre: string;
  comment: string;
  composer: string;
  originalArtist: string;
  copyright: string;
}

export interface LoadedMetadataDto {
  trackIndex: number;
  path: string;
  fileName: string;
  meta: TrackMetadataDto;
  coverDataUrl: string | null;
  formatLabel: string;
  durationSecs: number;
  bitrate: number | null;
  sampleRate: number | null;
  channels: number | null;
  fileSize: number;
  error: string | null;
}

export interface PickedCoverDto {
  token: number;
  previewDataUrl: string;
}

export interface CoversReadyPayload {
  coverGeneration: number;
  paths: string[];
}

export type NeoRoute =
  | { kind: "library" }
  | { kind: "album"; artist: string; album: string }
  | { kind: "playlists" }
  | { kind: "playlist"; index: number }
  | { kind: "signal" };

export type LibraryDisplayMode = "tree" | "albums";

export type PlaylistMembership = "none" | "some" | "all";

export type ContextMenuKind =
  | {
      type: "libraryTracks";
      tracks: number[];
      playStart: number;
      title: string;
      header: string | null;
      singleLibraryTrack: boolean;
    }
  | {
      type: "playlistTracks";
      rows: number[];
      clickedRow: number;
    }
  | {
      type: "playlistItem";
      playlistIndex: number;
      playlistName: string;
    };

export interface ContextMenuState {
  x: number;
  y: number;
  kind: ContextMenuKind;
  submenuOpen: boolean;
}

export type ModalState =
  | {
      type: "pickPlaylist";
      tracks: number[];
      title: string;
    }
  | {
      type: "confirmDeletePlaylist";
      playlistIndex: number;
      playlistName: string;
    }
  | {
      type: "editMetadata";
      trackIndex: number;
    };

export interface SettingsSnapshot {
  musicDir: string | null;
  thumbSize: number;
  thumbBlur: number;
  language: string | null;
  accentColor: string | null;
  discordRpc: boolean;
  discordClientId: string;
}

export interface PlaylistDragState {
  playlistIndex: number;
  rows: number[];
  label: string;
  dropSlot: number | null;
  clientX: number;
  clientY: number;
}

export interface AlbumGroup {
  key: string;
  label: string;
  tracks: number[];
}

export interface ArtistGroup {
  artist: string;
  label: string;
  albums: AlbumGroup[];
}

export interface AlbumCardInfo {
  artist: string;
  artistLabel: string;
  album: string;
  albumLabel: string;
  key: string;
  tracks: number[];
  coverTrack: number;
}

export type ResizeDir =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

export type StoreChannel =
  | "config"
  | "library"
  | "playback"
  | "ui"
  | "covers"
  | "route"
  | "search"
  | "ambient";
