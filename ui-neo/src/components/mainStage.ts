// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import type { NeoStore } from "../state";
import { LibraryViewComponent } from "./libraryView";
import { PlaylistsGridComponent } from "./playlistsGrid";
import { PlaylistViewComponent } from "./playlistView";
import { ScanViewComponent } from "./scanView";
import { VisualizerComponent } from "./visualizer";

type ActiveView = "scan" | "library" | "playlists" | "playlist" | "signal";

export class MainStageComponent {
  readonly element: HTMLElement;
  private readonly inner: HTMLDivElement;
  private readonly store: NeoStore;
  readonly scanView: ScanViewComponent;
  readonly libraryView: LibraryViewComponent;
  readonly playlistView: PlaylistViewComponent;
  readonly playlistsGrid: PlaylistsGridComponent;
  readonly visualizer: VisualizerComponent;
  private activeView: ActiveView | null = null;
  private activeSubKey = "";

  constructor(store: NeoStore) {
    this.store = store;

    this.element = document.createElement("main");
    this.element.className = "neo-stage";

    const ambient = document.createElement("div");
    ambient.className = "neo-ambient";

    this.inner = document.createElement("div");
    this.inner.className = "neo-stage-inner";

    this.element.append(ambient, this.inner);

    this.scanView = new ScanViewComponent(store);
    this.libraryView = new LibraryViewComponent(store);
    this.playlistView = new PlaylistViewComponent(store);
    this.playlistsGrid = new PlaylistsGridComponent(store);
    this.visualizer = new VisualizerComponent(store, false);

    this.applyAmbient();
    this.syncView(true);
  }

  applyAmbient(): void {
    const [r, g, b] = this.store.ambientRgb;
    this.element.style.setProperty("--neo-ambient-rgb", `${r}, ${g}, ${b}`);
  }

  private desiredView(): { view: ActiveView; subKey: string } {
    if (this.store.isDonutTestMode()) return { view: "scan", subKey: "donut" };
    const route = this.store.route;
    if (route.kind === "signal") return { view: "signal", subKey: "signal" };
    if (route.kind === "playlists") return { view: "playlists", subKey: "playlists" };
    if (!this.store.playback.libraryReady) return { view: "scan", subKey: "scan" };
    if (route.kind === "playlist") return { view: "playlist", subKey: `pl:${route.index}` };
    if (route.kind === "album") {
      return { view: "library", subKey: `al:${route.artist}:${route.album}` };
    }
    return { view: "library", subKey: `lib:${this.store.libraryMode}` };
  }

  syncView(forceRebuild = false): void {
    const { view, subKey } = this.desiredView();
    if (view !== this.activeView) {
      if (this.activeView === "scan") this.scanView.stop();
      if (this.activeView === "signal") this.visualizer.stop();
      if (this.activeView === "playlist") this.playlistView.cancelDrag();

      this.inner.innerHTML = "";
      this.activeView = view;
      this.activeSubKey = subKey;

      let node: HTMLElement;
      switch (view) {
        case "scan":
          node = this.scanView.element;
          this.inner.appendChild(node);
          this.scanView.start();
          break;
        case "library":
          node = this.libraryView.element;
          this.inner.appendChild(node);
          this.libraryView.rebuild();
          break;
        case "playlist":
          node = this.playlistView.element;
          this.inner.appendChild(node);
          this.playlistView.rebuild();
          break;
        case "playlists":
          node = this.playlistsGrid.element;
          this.inner.appendChild(node);
          this.playlistsGrid.render();
          break;
        case "signal": {
          const wrap = document.createElement("div");
          wrap.className = "neo-viz-stage";
          const title = document.createElement("div");
          title.className = "neo-section-title";
          title.textContent = this.store.t("tab_visualizer");
          wrap.append(title, this.visualizer.element);
          node = wrap;
          this.inner.appendChild(node);
          this.visualizer.start();
          break;
        }
      }
      this.retriggerEnter(node);
      return;
    }

    const subChanged = subKey !== this.activeSubKey;
    if (!forceRebuild && !subChanged) return;
    this.activeSubKey = subKey;

    switch (view) {
      case "library":
        this.libraryView.rebuild();
        if (subChanged) this.retriggerEnter(this.libraryView.element);
        break;
      case "playlist":
        this.playlistView.rebuild();
        if (subChanged) this.retriggerEnter(this.playlistView.element);
        break;
      case "playlists":
        this.playlistsGrid.render();
        break;
      case "signal": {
        const title = this.inner.querySelector(".neo-section-title");
        if (title) title.textContent = this.store.t("tab_visualizer");
        this.visualizer.poke();
        break;
      }
      case "scan":
        this.scanView.start();
        break;
    }
  }

  refreshPlaybackStates(): void {
    if (this.activeView === "library") this.libraryView.refreshStates();
    if (this.activeView === "playlist") this.playlistView.refreshStates();
    if (this.activeView === "signal") this.visualizer.poke();
  }

  refreshCovers(updatedIndices: Set<number>): void {
    if (this.activeView === "library") this.libraryView.refreshCovers(updatedIndices);
    if (this.activeView === "playlist") this.playlistView.refreshCovers(updatedIndices);
    if (this.activeView === "playlists") this.playlistsGrid.refreshCovers(updatedIndices);
  }

  refreshVisible(): void {
    if (this.activeView === "library") this.libraryView.renderVisible(true);
    if (this.activeView === "playlist") this.playlistView.renderVisible(true);
  }

  cancelDrag(): void {
    this.playlistView.cancelDrag();
  }

  private retriggerEnter(el: HTMLElement): void {
    el.classList.remove("neo-view-enter");
    void el.offsetWidth;
    el.classList.add("neo-view-enter");
  }
}
