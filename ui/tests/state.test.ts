// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { AppStore, makeLoadingBootstrap } from "../src/state";
import type { BootstrapDto, LibraryDto } from "../src/types";

function makeBootstrap(): BootstrapDto {
  return {
    config: {
      musicDir: "/music",
      volume: 0.8,
      lastPlaylist: null,
      language: "ru",
      accentColor: null,
      resolvedLanguage: "ru",
      translations: {
        unknown_artist: "Неизвестен",
        no_album: "Без альбома",
        scan_progress: "{done} из {total}",
      },
      availableLanguages: [
        { code: "en", nativeName: "English" },
        { code: "ru", nativeName: "Русский" },
      ],
      windowWidth: 1280,
      windowHeight: 760,
      thumbSize: 36,
      thumbBlur: 0.5,
      discordRpc: false,
      discordClientId: "",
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
          path: "/music/b.flac",
          title: "Beta",
          artist: "Zulu",
          album: "",
          durationSecs: 120,
          metaLine: "FLAC",
        },
        {
          index: 1,
          path: "/music/a1.flac",
          title: "Alpha One",
          artist: "",
          album: "Debut",
          durationSecs: 180,
          metaLine: "FLAC",
        },
        {
          index: 2,
          path: "/music/a2.flac",
          title: "Alpha Two",
          artist: "",
          album: "Debut",
          durationSecs: 200,
          metaLine: "FLAC",
        },
      ],
      playlists: [
        { index: 0, name: "Mix", entries: [0, 1] },
      ],
      sidebar: [0, 1],
      selectedPlaylist: 0,
    },
    playback: {
      playing: false,
      playingIndex: null,
      positionSecs: 0,
      durationSecs: 0,
      volume: 0.8,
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

describe("AppStore", () => {
  it("groups and sorts artists/albums and tracks visible order", () => {
    const store = new AppStore(makeBootstrap());
    assert.equal(store.centerTab, "chosen");
    assert.equal(store.selectedPlaylistName(), "Mix");

    const groups = store.groups();
    assert.equal(groups.length, 2);
    const byLabel = new Map(groups.map((g) => [g.label, g]));
    assert.equal(byLabel.get("Zulu")?.albums[0].label, "Без альбома");
    assert.equal(byLabel.get("Неизвестен")?.albums[0].label, "Debut");

    const allOrder = store.visibleLibraryOrder();
    assert.equal(allOrder.length, 3);
    store.openArtists.delete("Zulu");
    assert.deepEqual(store.visibleLibraryOrder(), [1, 2]);
  });

  it("computes playlist membership states", () => {
    const store = new AppStore(makeBootstrap());
    assert.equal(store.playlistMembership(0, []), "none");
    assert.equal(store.playlistMembership(0, [2]), "none");
    assert.equal(store.playlistMembership(0, [0, 2]), "some");
    assert.equal(store.playlistMembership(0, [0, 1]), "all");
  });

  it("updates cover revisions only for matching cover generation", () => {
    const store = new AppStore(makeBootstrap());
    const ignored = store.applyCoversReady({ coverGeneration: 99, paths: ["/music/b.flac"] });
    assert.deepEqual(ignored, []);
    assert.equal(store.coverRev(0), 0);

    const updated = store.applyCoversReady({
      coverGeneration: 1,
      paths: ["/music/b.flac", "/music/missing.flac"],
    });
    assert.deepEqual(updated, [0]);
    assert.equal(store.coverRev(0), 1);
  });

  it("prunes chosen selection and resets state on coverGeneration change", () => {
    const store = new AppStore(makeBootstrap());
    store.chosenPlaylistId = 0;
    store.chosenSelected = new Set([0, 1, 5]);
    store.chosenAnchor = 5;

    const shorter: LibraryDto = {
      ...store.library,
      generation: 2,
      sidebar: [0],
    };
    store.setLibrary(shorter);
    assert.deepEqual(Array.from(store.chosenSelected), [0]);
    assert.equal(store.chosenAnchor, null);

    store.libSelected.add(1);
    store.setLibrary({
      ...shorter,
      generation: 3,
      coverGeneration: 2,
      selectedPlaylist: null,
      sidebar: [],
    });
    assert.equal(store.libSelected.size, 0);
    assert.equal(store.chosenSelected.size, 0);
    assert.equal(store.centerTab, "library");
  });

  it("keeps loading donut view until libraryReady before following playlist", () => {
    const boot = makeBootstrap();
    const store = new AppStore(makeLoadingBootstrap(boot.config));
    assert.equal(store.playback.libraryReady, false);
    assert.equal(store.playback.isScanning, true);
    assert.equal(store.library.hasMusicDir, true);
    assert.equal(store.centerTab, "library");

    // Incoming library with a selected playlist while still loading must not switch tabs early.
    store.setLibrary(boot.library);
    assert.equal(store.centerTab, "library");
    assert.equal(store.foldsReady, false);

    // Once playback reports libraryReady=true, followPlaylist switches to chosen tab and opens folds.
    store.setPlayback({ ...boot.playback, libraryReady: true });
    assert.equal(store.centerTab, "chosen");
    assert.equal(store.foldsReady, true);

    // Loading bootstrap with no musicDir starts ready immediately.
    const emptyStore = new AppStore(
      makeLoadingBootstrap({ ...boot.config, musicDir: null })
    );
    assert.equal(emptyStore.playback.libraryReady, true);
    assert.equal(emptyStore.playback.isScanning, false);
    assert.equal(emptyStore.library.hasMusicDir, false);

    // applyBootstrap hydrates everything at once.
    const hydrating = new AppStore(makeLoadingBootstrap(boot.config));
    hydrating.applyBootstrap(boot);
    assert.equal(hydrating.playback.libraryReady, true);
    assert.equal(hydrating.centerTab, "chosen");
    assert.equal(hydrating.foldsReady, true);
  });

  it("interpolates translations and invalidates cached groups on language change", () => {
    const store = new AppStore(makeBootstrap());
    assert.equal(store.t("scan_progress", { done: 3, total: 10 }), "3 из 10");
    assert.equal(store.t("missing_key"), "missing_key");
    assert.ok(store.groups().some((g) => g.label === "Неизвестен"));
    assert.ok(store.groups().some((g) => g.albums.some((a) => a.label === "Без альбома")));

    store.setConfig({
      ...store.config,
      language: "en",
      resolvedLanguage: "en",
      translations: {
        unknown_artist: "Unknown",
        no_album: "No album",
        scan_progress: "{done} of {total}",
      },
    });
    assert.equal(store.t("scan_progress", { done: 3, total: 10 }), "3 of 10");
    assert.ok(store.groups().some((g) => g.label === "Unknown"));
    assert.ok(store.groups().some((g) => g.albums.some((a) => a.label === "No album")));
  });
});
