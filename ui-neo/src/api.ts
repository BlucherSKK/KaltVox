// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import type {
  BootstrapDto,
  ConfigDto,
  CoversReadyPayload,
  LibraryDto,
  LoadedMetadataDto,
  PickedCoverDto,
  PlaybackDto,
  ResizeDir,
  TrackMetadataDto,
  VisualizerDto,
} from "./types";

interface TauriWindowHandle {
  show(): Promise<void>;
  startDragging(): Promise<void>;
  startResizeDragging(direction: ResizeDir): Promise<void>;
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  isMaximized(): Promise<boolean>;
  close(): Promise<void>;
}

interface TauriGlobal {
  core: {
    invoke<T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T>;
  };
  event: {
    listen<T>(
      event: string,
      handler: (event: { payload: T }) => void
    ): Promise<() => void>;
  };
  webviewWindow: {
    getCurrentWebviewWindow(): TauriWindowHandle;
  };
}

declare global {
  interface Window {
    __TAURI__?: TauriGlobal;
    __KALTVOX_ORIGIN__?: string;
    __KALTVOX_INITIAL_CONFIG__?: ConfigDto | null;
  }
}

function tauri(): TauriGlobal {
  if (!window.__TAURI__) {
    throw new Error("window.__TAURI__ is unavailable");
  }
  return window.__TAURI__;
}

function invoke<T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return tauri().core.invoke<T>(cmd, args);
}

export function protocolOrigin(): string {
  return (window.__KALTVOX_ORIGIN__ || "kaltvox://localhost").replace(/\/+$/, "");
}

export function initialConfig(): ConfigDto | null {
  return window.__KALTVOX_INITIAL_CONFIG__ ?? null;
}

export function coverUrl(trackIndex: number, coverGen: number, rev: number): string {
  return `${protocolOrigin()}/cover?i=${trackIndex}&g=${coverGen}&r=${rev}`;
}

export function currentWindow(): TauriWindowHandle {
  return tauri().webviewWindow.getCurrentWebviewWindow();
}

export function listenPlayback(cb: (dto: PlaybackDto) => void): Promise<() => void> {
  return tauri().event.listen<PlaybackDto>("kaltvox-playback", (ev) => cb(ev.payload));
}

export function listenLibrary(cb: (dto: LibraryDto) => void): Promise<() => void> {
  return tauri().event.listen<LibraryDto>("kaltvox-library", (ev) => cb(ev.payload));
}

export function listenConfig(cb: (dto: ConfigDto) => void): Promise<() => void> {
  return tauri().event.listen<ConfigDto>("kaltvox-config", (ev) => cb(ev.payload));
}

export function listenCoversReady(
  cb: (payload: CoversReadyPayload) => void
): Promise<() => void> {
  return tauri().event.listen<CoversReadyPayload>("kaltvox-covers-ready", (ev) =>
    cb(ev.payload)
  );
}

export const api = {
  getBootstrap: () => invoke<BootstrapDto>("get_bootstrap"),
  getLibrary: () => invoke<LibraryDto>("get_library"),
  getConfig: () => invoke<ConfigDto>("get_config"),
  getVisualizerLevels: () => invoke<VisualizerDto>("get_visualizer_levels"),
  togglePlay: () => invoke<void>("toggle_play"),
  nextTrack: () => invoke<void>("next_track"),
  prevTrack: () => invoke<void>("prev_track"),
  seekFrac: (frac: number) => invoke<void>("seek_frac", { frac }),
  playRow: (row: number) => invoke<void>("play_row", { row }),
  playLibraryTrack: (index: number) => invoke<void>("play_library_track", { index }),
  playIndices: (indices: number[], start: number) =>
    invoke<void>("play_indices", { indices, start }),
  playPlaylist: (index: number) => invoke<void>("play_playlist", { index }),
  previewVolume: (volume: number) => invoke<void>("preview_volume", { volume }),
  commitVolume: () => invoke<void>("commit_volume"),
  selectPlaylist: (index: number | null) => invoke<void>("select_playlist", { index }),
  createPlaylist: (name: string) => invoke<void>("create_playlist", { name }),
  deletePlaylist: (index: number) => invoke<boolean>("delete_playlist", { index }),
  addPlaying: () => invoke<void>("add_playing"),
  toggleTracksInPlaylist: (playlistIndex: number, trackIndices: number[]) =>
    invoke<void>("toggle_tracks_in_playlist", { playlistIndex, trackIndices }),
  removeSidebarRows: (rows: number[]) => invoke<void>("remove_sidebar_rows", { rows }),
  moveSidebarRows: (rows: number[], insertBefore: number) =>
    invoke<number[] | null>("move_sidebar_rows", { rows, insertBefore }),
  previewThumbSettings: (thumbSize: number, thumbBlur: number) =>
    invoke<void>("preview_thumb_settings", { thumbSize, thumbBlur }),
  revertThumbSettings: (thumbSize: number, thumbBlur: number) =>
    invoke<void>("revert_thumb_settings", { thumbSize, thumbBlur }),
  saveSettings: (
    musicDir: string,
    thumbSize: number,
    thumbBlur: number,
    language: string | null,
    accentColor: string | null,
    discordRpc: boolean,
    discordClientId: string
  ) =>
    invoke<ConfigDto>("save_settings", {
      musicDir,
      thumbSize,
      thumbBlur,
      language,
      accentColor,
      discordRpc,
      discordClientId,
    }),
  applyStyleWindowSize: (style: string, defaultWidth: number, defaultHeight: number) =>
    invoke<void>("apply_style_window_size", { style, defaultWidth, defaultHeight }),
  deleteDatabase: () => invoke<void>("delete_database"),
  pickMusicFolder: () => invoke<string | null>("pick_music_folder"),
  pickCoverImage: () => invoke<PickedCoverDto | null>("pick_cover_image"),
  discardStagedCover: (token: number) => invoke<void>("discard_staged_cover", { token }),
  readTrackMetadata: (trackIndex: number) =>
    invoke<LoadedMetadataDto>("read_track_metadata", { trackIndex }),
  saveTrackMetadata: (
    trackIndex: number,
    meta: TrackMetadataDto,
    coverMode: "keep" | "replace" | "remove",
    coverToken: number | null
  ) =>
    invoke<void>("save_track_metadata", {
      trackIndex,
      meta,
      coverMode,
      coverToken,
    }),
};
