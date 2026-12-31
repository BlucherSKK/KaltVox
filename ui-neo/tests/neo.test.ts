// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { NEO_ACCENT_PRESETS, resolveNeoAccent } from "../src/accent";
import { makeLoadingBootstrap, NeoStore } from "../src/state";
import type { BootstrapDto } from "../src/types";

function makeBootstrap(accentColor: string | null = null): BootstrapDto {
  return {
    config: {
      musicDir: "/music",
      volume: 0.75,
      lastPlaylist: null,
      language: "en",
      accentColor,
      resolvedLanguage: "en",
      translations: {
        unknown_artist: "Unknown",
        no_album: "No album",
      },
      availableLanguages: [{ code: "en", nativeName: "English" }],
      windowWidth: 1280,
      windowHeight: 720,
      thumbSize: 40,
      thumbBlur: 0.5,
      discordRpc: false,
      loadError: null,
      blocks: [],
      donutTestMode: "",
      testui: false,
    },
    library: {
      generation: 1,
      coverGeneration: 1,
      hasMusicDir: true,
      tracks: [
        {
          index: 0,
          path: "/music/a.flac",
          title: "Solar Wind",
          artist: "Vega",
          album: "Orbit",
          durationSecs: 210,
          metaLine: "FLAC",
        },
        {
          index: 1,
          path: "/music/b.flac",
          title: "Lunar Tide",
          artist: "Vega",
          album: "Orbit",
          durationSecs: 185,
          metaLine: "FLAC",
        },
        {
          index: 2,
          path: "/music/c.flac",
          title: "Night Train",
          artist: "",
          album: "",
          durationSecs: 240,
          metaLine: "MP3",
        },
      ],
      playlists: [
        { index: 0, name: "Favorites", entries: [0, 2] },
      ],
      sidebar: [0, 2],
      selectedPlaylist: 0,
    },
    playback: {
      playing: false,
      playingIndex: null,
      positionSecs: 0,
      durationSecs: 0,
      volume: 0.75,
      selectedPlaylist: 0,
      libraryReady: true,
      isScanning: false,
      scanProgress: null,
      notice: "",
      coverGeneration: 1,
      libraryGeneration: 1,
    },
  };
}

describe("Neo accent resolution", () => {
  it("defaults to green and resolves curated presets and custom hex", () => {
    assert.equal(resolveNeoAccent(null).id, "green");
    assert.equal(resolveNeoAccent("default").accent, "#1ed760");
    assert.equal(resolveNeoAccent("ORANGE").id, "orange");
    assert.equal(resolveNeoAccent("invalid-color").id, "green");
    const custom = resolveNeoAccent("#2266aa");
    assert.equal(custom.accent, "#2266aa");
    assert.equal(custom.ink, "#ffffff");
    const brightCustom = resolveNeoAccent("#66ddaa");
    assert.equal(brightCustom.ink, "#000000");
    assert.equal(NEO_ACCENT_PRESETS.length, 7);
  });
});

describe("NeoStore", () => {
  it("supports route navigation history back and forward", () => {
    const store = new NeoStore(makeBootstrap());
    assert.deepEqual(store.route, { kind: "playlist", index: 0 });
    assert.equal(store.canGoBack(), false);

    store.navigate({ kind: "library" });
    store.navigate({ kind: "playlists" });
    assert.equal(store.canGoBack(), true);
    assert.equal(store.canGoForward(), false);

    store.goBack();
    assert.deepEqual(store.route, { kind: "library" });
    assert.equal(store.canGoForward(), true);

    store.goForward();
    assert.deepEqual(store.route, { kind: "playlists" });
  });

  it("filters groups and albums by search query", () => {
    const store = new NeoStore(makeBootstrap());
    assert.equal(store.allAlbums().length, 2);

    store.setSearchQuery("lunar");
    const filtered = store.filteredGroups();
    assert.equal(filtered.length, 1);
    assert.equal(filtered[0].artist, "Vega");
    assert.deepEqual(filtered[0].albums[0].tracks, [1]);
    assert.equal(store.allAlbums().length, 1);

    store.setSearchQuery("night");
    assert.deepEqual(store.visibleLibraryOrder(), [2]);
  });

  it("computes playlist membership and auto-navigates after pending playlist creation", () => {
    const store = new NeoStore(makeBootstrap("purple"));
    assert.deepEqual(store.ambientRgb, [92, 62, 148]);
    assert.equal(store.playlistMembership(0, [0, 2]), "all");
    assert.equal(store.playlistMembership(0, [0, 1]), "some");
    assert.equal(store.playlistMembership(0, [1]), "none");

    store.pendingPlaylistName = "Late Drive";
    store.setLibrary({
      ...store.library,
      generation: 2,
      playlists: [
        ...store.library.playlists,
        { index: 1, name: "Late Drive", entries: [] },
      ],
    });
    assert.equal(store.pendingPlaylistName, null);
    assert.deepEqual(store.route, { kind: "playlist", index: 1 });
  });

  it("keeps the boot splash until the library cache is applied", () => {
    const config = makeBootstrap().config;
    const loading = new NeoStore(makeLoadingBootstrap(config));
    assert.equal(loading.cacheHydrated(), false);

    loading.setLibrary({ ...loading.library, generation: 1 });
    assert.equal(loading.playback.libraryReady, false);
    assert.equal(loading.cacheHydrated(), true);

    const ready = new NeoStore(makeLoadingBootstrap(config));
    ready.applyBootstrap(makeBootstrap());
    assert.equal(ready.cacheHydrated(), true);

    const noDir = new NeoStore(
      makeLoadingBootstrap({ ...config, musicDir: null })
    );
    assert.equal(noDir.cacheHydrated(), true);

    const donut = new NeoStore(
      makeLoadingBootstrap({ ...config, donutTestMode: "cache" })
    );
    assert.equal(donut.cacheHydrated(), true);
  });
});
