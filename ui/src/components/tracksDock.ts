// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import type { AppStore } from "../state";
import { ChosenTabComponent } from "./chosenTab";
import { LibraryTabComponent } from "./libraryTab";
import { PlaylistsTabComponent } from "./playlistsTab";
import { ScanViewComponent } from "./scanView";
import { VisualizerComponent } from "./visualizer";

type ActiveView = "scan" | "library" | "playlists" | "signal" | "chosen";

export class TracksDockComponent {
  private readonly container: HTMLElement;
  private readonly store: AppStore;
  readonly scanView: ScanViewComponent;
  readonly libraryTab: LibraryTabComponent;
  readonly playlistsTab: PlaylistsTabComponent;
  readonly visualizer: VisualizerComponent;
  readonly chosenTab: ChosenTabComponent;
  private activeView: ActiveView | null = null;

  constructor(container: HTMLElement, store: AppStore) {
    this.container = container;
    this.store = store;
    this.scanView = new ScanViewComponent(store);
    this.libraryTab = new LibraryTabComponent(store);
    this.playlistsTab = new PlaylistsTabComponent(store);
    this.visualizer = new VisualizerComponent(store);
    this.chosenTab = new ChosenTabComponent(store);
    this.syncView(true);
  }

  private desiredView(): ActiveView {
    if (this.store.isDonutTestMode()) return "scan";
    if (this.store.centerTab === "library") {
      return this.store.playback.libraryReady ? "library" : "scan";
    }
    return this.store.centerTab;
  }

  syncView(forceRebuild = false): void {
    const view = this.desiredView();
    if (view !== this.activeView) {
      if (this.activeView === "scan") this.scanView.stop();
      if (this.activeView === "signal") this.visualizer.stop();
      if (this.activeView === "chosen") this.chosenTab.cancelDrag();

      this.container.innerHTML = "";
      this.activeView = view;
      switch (view) {
        case "scan":
          this.container.appendChild(this.scanView.element);
          this.scanView.start();
          break;
        case "library":
          this.container.appendChild(this.libraryTab.element);
          this.libraryTab.rebuild();
          break;
        case "playlists":
          this.container.appendChild(this.playlistsTab.element);
          this.playlistsTab.render();
          break;
        case "signal":
          this.container.appendChild(this.visualizer.element);
          this.visualizer.start();
          break;
        case "chosen":
          this.container.appendChild(this.chosenTab.element);
          this.chosenTab.rebuild();
          break;
      }
      return;
    }

    if (!forceRebuild) return;
    switch (view) {
      case "library":
        this.libraryTab.rebuild();
        break;
      case "playlists":
        this.playlistsTab.render();
        break;
      case "chosen":
        this.chosenTab.rebuild();
        break;
      case "signal":
        this.visualizer.poke();
        break;
      case "scan":
        this.scanView.start();
        break;
    }
  }

  refreshPlaybackStates(): void {
    if (this.activeView === "library") this.libraryTab.refreshStates();
    if (this.activeView === "chosen") this.chosenTab.refreshStates();
    if (this.activeView === "signal") this.visualizer.poke();
  }

  refreshCovers(updatedIndices: Set<number>): void {
    if (this.activeView === "library") this.libraryTab.refreshCovers(updatedIndices);
    if (this.activeView === "chosen") this.chosenTab.refreshCovers(updatedIndices);
  }

  cancelDrag(): void {
    this.chosenTab.cancelDrag();
  }
}
