// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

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
import { MetadataModalComponent } from "./components/metadataModal";
import { NowPlayingComponent } from "./components/nowPlaying";
import { PlaylistDockComponent } from "./components/playlistDock";
import { PlaylistModalsComponent } from "./components/playlistModals";
import { SettingsModalComponent } from "./components/settingsModal";
import { mountResizeHandles, TitleBarComponent } from "./components/titleBar";
import { TrackTabsComponent } from "./components/trackTabs";
import { TracksDockComponent } from "./components/tracksDock";
import { TransportComponent } from "./components/transport";
import { VisualizerComponent } from "./components/visualizer";
import { LayoutManager } from "./layout";
import { AppStore, makeLoadingBootstrap } from "./state";
import { injectStyles } from "./styles";

async function boot(): Promise<void> {
  injectStyles();
  const root = document.getElementById("app");
  if (!root) return;

  const initCfg = initialConfig();
  const store = initCfg
    ? new AppStore(makeLoadingBootstrap(initCfg))
    : new AppStore(await api.getBootstrap());

  root.innerHTML = "";
  mountResizeHandles(root);

  document.documentElement.lang = store.config.resolvedLanguage;

  const layout = new LayoutManager(root);
  layout.apply(store.config, (k) => store.t(k));

  const titleHost = layout.getHost("titleBar");
  const plDockHost = layout.getHost("playlistDok");
  const tabsHost = layout.getHost("trackTabs");
  const tracksHost = layout.getHost("tracksDok");
  const npHost = layout.getHost("nowPlaying");
  const vizHost = layout.getHost("visualizer");
  const trHost = layout.getHost("transport");

  const titleBar = titleHost ? new TitleBarComponent(titleHost.content, store) : null;
  const playlistDock = plDockHost ? new PlaylistDockComponent(plDockHost.content, store) : null;
  const trackTabs = tabsHost ? new TrackTabsComponent(tabsHost.content, store) : null;
  const tracksDock = tracksHost ? new TracksDockComponent(tracksHost.content, store) : null;
  const nowPlaying = npHost ? new NowPlayingComponent(npHost.content, store) : null;
  const transport = trHost ? new TransportComponent(trHost.content, store) : null;

  let sideViz: VisualizerComponent | null = null;
  const syncSideViz = () => {
    const host = layout.getHost("visualizer");
    const visible = host && host.root.style.display !== "none";
    if (visible && host) {
      if (!sideViz) {
        sideViz = new VisualizerComponent(store);
        host.content.innerHTML = "";
        host.content.appendChild(sideViz.element);
      }
      sideViz.poke();
    } else if (sideViz) {
      sideViz.stop();
    }
  };
  if (vizHost) syncSideViz();

  const settingsModal = new SettingsModalComponent(store);
  const contextMenu = new ContextMenuComponent(store);
  const playlistModals = new PlaylistModalsComponent(store);
  const metadataModal = new MetadataModalComponent(store);

  store.on("covers", () => {
    const set = new Set(store.lastUpdatedCovers);
    playlistDock?.refreshCovers(set);
    tracksDock?.refreshCovers(set);
    nowPlaying?.refreshCovers(set);
  });

  store.on("config", () => {
    document.documentElement.lang = store.config.resolvedLanguage;
    layout.apply(store.config, (k) => store.t(k));
    titleBar?.render();
    trackTabs?.render();
    nowPlaying?.resize();
    nowPlaying?.render();
    transport?.render();
    playlistDock?.render(true);
    tracksDock?.syncView(true);
    tracksDock?.visualizer.redraw();
    syncSideViz();
    sideViz?.redraw();
  });

  store.on("library", () => {
    playlistDock?.render();
    trackTabs?.render();
    tracksDock?.syncView(true);
    nowPlaying?.render();
    playlistModals.refreshChecklist();
  });

  store.on("playback", () => {
    titleBar?.render();
    nowPlaying?.render();
    transport?.render();
    tracksDock?.refreshPlaybackStates();
    sideViz?.poke();
  });

  store.on("ui", () => {
    trackTabs?.render();
    tracksDock?.syncView(false);
    tracksDock?.refreshPlaybackStates();
    settingsModal.sync();
    contextMenu.sync();
    playlistModals.sync();
    metadataModal.sync();
  });

  let resizeRaf: number | null = null;
  window.addEventListener("resize", () => {
    if (resizeRaf !== null) return;
    resizeRaf = requestAnimationFrame(() => {
      resizeRaf = null;
      layout.apply(store.config, (k) => store.t(k));
      trackTabs?.render();
      nowPlaying?.resize();
      playlistDock?.render(true);
      tracksDock?.libraryTab.renderVisible(true);
      tracksDock?.chosenTab.renderVisible(true);
    });
  });

  window.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") {
      if (store.playlistDrag) {
        tracksDock?.cancelDrag();
      } else if (store.modal) {
        store.setModal(null);
      } else if (store.contextMenu) {
        store.setContextMenu(null);
      } else if (store.settingsOpen) {
        settingsModal.cancel();
      } else {
        store.libSelected.clear();
        store.chosenSelected.clear();
        tracksDock?.refreshPlaybackStates();
      }
      return;
    }

    const active = document.activeElement;
    const isTyping =
      active instanceof HTMLInputElement ||
      active instanceof HTMLTextAreaElement ||
      (active instanceof HTMLElement && active.isContentEditable);

    if (ev.code === "Space" && !isTyping && !store.modal && !store.settingsOpen) {
      ev.preventDefault();
      void api.togglePlay();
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
    `<div class="kv-boot-error"><h1>KaltVox failed to initialize</h1><pre></pre></div>`;
  const pre = root.querySelector("pre");
  if (pre) pre.textContent = String(err);
});
