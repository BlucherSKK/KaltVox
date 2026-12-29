// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { applyNeoAccentVars } from "./accent";
import {
  api,
  currentWindow,
  initialConfig,
  listenConfig,
  listenCoversReady,
  listenLibrary,
  listenPlayback,
} from "./api";
import { ContextMenuComponent } from "./components/contextMenu";
import { MainStageComponent } from "./components/mainStage";
import { MetadataModalComponent } from "./components/metadataModal";
import { NowPlayingPanelComponent } from "./components/nowPlayingPanel";
import { PlayerBarComponent } from "./components/playerBar";
import { PlaylistModalsComponent } from "./components/playlistModals";
import { SettingsModalComponent } from "./components/settingsModal";
import { SidebarComponent } from "./components/sidebar";
import { mountResizeHandles, TopBarComponent } from "./components/topBar";
import { makeLoadingBootstrap, NeoStore } from "./state";
import { injectStyles } from "./styles";

declare global {
  var __KV_WINDOW__: string | undefined;
}

// Native window chrome. Rust reads this string from the bundle at launch and
// publishes --kv-window-radius, --kv-window-border-width, --kv-window-border-color.
globalThis.__KV_WINDOW__ = "@kv.window radius:12px; border:1px solid #4a4a4a";

async function boot(): Promise<void> {
  injectStyles();
  const root = document.getElementById("app");
  if (!root) return;

  const initCfg = initialConfig();
  const store = initCfg
    ? new NeoStore(makeLoadingBootstrap(initCfg))
    : new NeoStore(await api.getBootstrap());

  document.documentElement.lang = store.config.resolvedLanguage;
  applyNeoAccentVars(store.config);

  root.innerHTML = "";
  mountResizeHandles(root);

  const shell = document.createElement("div");
  shell.className = "neo-shell";

  const topBar = new TopBarComponent(store);
  const workspace = document.createElement("div");
  workspace.className = "neo-workspace";

  const sidebar = new SidebarComponent(store);
  const mainStage = new MainStageComponent(store);
  const nowPlaying = new NowPlayingPanelComponent(store);
  const playerBar = new PlayerBarComponent(store);

  workspace.append(sidebar.element, mainStage.element, nowPlaying.element);
  shell.append(topBar.element, workspace, playerBar.element);
  root.appendChild(shell);

  const settingsModal = new SettingsModalComponent(store);
  topBar.setCloseSettingsHandler(() => settingsModal.cancel());
  const contextMenu = new ContextMenuComponent(store);
  const playlistModals = new PlaylistModalsComponent(store);
  const metadataModal = new MetadataModalComponent(store);

  store.on("covers", () => {
    const set = new Set(store.lastUpdatedCovers);
    sidebar.refreshCovers(set);
    mainStage.refreshCovers(set);
    nowPlaying.refreshCovers(set);
    playerBar.refreshCovers(set);
  });

  store.on("ambient", () => {
    mainStage.applyAmbient();
  });

  store.on("config", () => {
    document.documentElement.lang = store.config.resolvedLanguage;
    const preset = applyNeoAccentVars(store.config);
    if (store.playback.playingIndex === null && store.route.kind === "library") {
      store.setAmbientRgb(preset.ambientRgb);
    }
    topBar.render();
    sidebar.render(true);
    mainStage.syncView(true);
    mainStage.visualizer.redraw();
    nowPlaying.render();
    nowPlaying.redrawViz();
    playerBar.render();
  });

  store.on("library", () => {
    sidebar.render();
    mainStage.syncView(true);
    nowPlaying.render();
    playerBar.render();
    playlistModals.refreshChecklist();
  });

  store.on("playback", () => {
    topBar.render();
    sidebar.render();
    nowPlaying.render();
    playerBar.render();
    mainStage.refreshPlaybackStates();
  });

  store.on("route", () => {
    topBar.render();
    sidebar.render();
    mainStage.syncView(false);
    playerBar.render();
  });

  store.on("search", () => {
    mainStage.syncView(true);
  });

  store.on("ui", () => {
    topBar.render();
    sidebar.render();
    mainStage.syncView(false);
    mainStage.refreshPlaybackStates();
    nowPlaying.render();
    playerBar.render();
    settingsModal.sync();
    contextMenu.sync();
    playlistModals.sync();
    metadataModal.sync();
  });

  const syncWindowChrome = (): void => {
    void currentWindow()
      .isMaximized()
      .then((maximized) => {
        document.documentElement.classList.toggle("is-maximized", maximized);
      })
      .catch(() => {});
  };
  syncWindowChrome();

  let resizeRaf: number | null = null;
  window.addEventListener("resize", () => {
    syncWindowChrome();
    if (resizeRaf !== null) return;
    resizeRaf = requestAnimationFrame(() => {
      resizeRaf = null;
      mainStage.refreshVisible();
    });
  });

  window.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") {
      if (store.playlistDrag) {
        mainStage.cancelDrag();
      } else if (store.modal) {
        store.setModal(null);
      } else if (store.contextMenu) {
        store.setContextMenu(null);
      } else if (store.settingsOpen) {
        settingsModal.cancel();
      } else {
        store.libSelected.clear();
        store.chosenSelected.clear();
        mainStage.refreshPlaybackStates();
      }
      return;
    }

    const active = document.activeElement;
    const isTyping =
      active instanceof HTMLInputElement ||
      active instanceof HTMLTextAreaElement ||
      (active instanceof HTMLElement && active.isContentEditable);

    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "k") {
      ev.preventDefault();
      topBar.focusSearch();
      return;
    }
    if (ev.key === "/" && !isTyping && !store.modal && !store.settingsOpen) {
      ev.preventDefault();
      topBar.focusSearch();
      return;
    }
    if (ev.code === "Space" && !isTyping && !store.modal && !store.settingsOpen) {
      ev.preventDefault();
      void api.togglePlay();
      return;
    }
    if (
      ev.key.toLowerCase() === "m" &&
      !ev.ctrlKey &&
      !ev.metaKey &&
      !ev.altKey &&
      !isTyping &&
      !store.modal &&
      !store.settingsOpen
    ) {
      ev.preventDefault();
      playerBar.toggleMute();
      return;
    }
    if (
      (ev.key === "Delete" || ev.key === "Backspace") &&
      !isTyping &&
      !store.modal &&
      !store.settingsOpen &&
      store.route.kind === "playlist" &&
      store.chosenSelected.size > 0
    ) {
      ev.preventDefault();
      const rows = Array.from(store.chosenSelected).sort((a, b) => a - b);
      void api.removeSidebarRows(rows);
      store.chosenSelected.clear();
      store.chosenAnchor = null;
      return;
    }
    if (
      store.config.testui &&
      (ev.key === "F5" || ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "r"))
    ) {
      ev.preventDefault();
      window.location.reload();
    }
  });

  await api.applyStyleWindowSize("neo", 1280, 720).catch(() => {});
  requestAnimationFrame(() => {
    void currentWindow().show().catch(() => {});
  });

  await Promise.all([
    listenPlayback((dto) => store.setPlayback(dto)),
    listenLibrary((dto) => store.setLibrary(dto)),
    listenConfig((dto) => store.setConfig(dto)),
    listenCoversReady((payload) => {
      store.applyCoversReady(payload);
    }),
  ]);

  if (initCfg) {
    const bootstrap = await api.getBootstrap();
    store.applyBootstrap(bootstrap);
  }
}

void boot().catch((err) => {
  void currentWindow().show().catch(() => {});
  const root = document.getElementById("app");
  if (!root) return;
  root.innerHTML =
    `<div class="kv-boot-error"><h1>KaltVox Neo failed to initialize</h1><pre></pre></div>`;
  const pre = root.querySelector("pre");
  if (pre) pre.textContent = String(err);
});
