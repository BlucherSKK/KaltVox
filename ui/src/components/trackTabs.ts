// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { parseRgba, rgbaCss } from "../format";
import { blockNumber, findBlock, placeBlock } from "../layout";
import type { AppStore } from "../state";
import type { CenterTab } from "../types";

export class TrackTabsComponent {
  private readonly container: HTMLElement;
  private readonly store: AppStore;

  constructor(container: HTMLElement, store: AppStore) {
    this.container = container;
    this.store = store;
    this.render();
  }

  render(): void {
    const tracksBlock = findBlock(this.store.config, "tracksDok");
    const tabsBlock = findBlock(this.store.config, "trackTabs");
    const panelBg = rgbaCss(parseRgba(tracksBlock?.props.background) ?? [0x3c, 0x34, 0x2c, 0xff]);
    const edgeColor = rgbaCss(parseRgba(tracksBlock?.props.borderColor) ?? [0x12, 0x0e, 0x0b, 0xff]);
    const borderPx = tracksBlock ? Math.max(0, blockNumber(tracksBlock, "border", 2)) : 2;

    const tabsTop = tabsBlock ? placeBlock(tabsBlock, window.innerWidth, window.innerHeight).y : 44;
    const tracksTop = tracksBlock
      ? placeBlock(tracksBlock, window.innerWidth, window.innerHeight).y
      : tabsTop + 24;
    const activeHeight = Math.max(22, tracksTop - tabsTop + borderPx);

    const tabWidth = (label: string) =>
      Math.min(200, Math.max(88, Math.round(label.length * 7.8 + 32)));
    const libLabel = this.store.t("tab_library");
    const plLabel = this.store.t("tab_playlists");
    const vizLabel = this.store.t("tab_visualizer");
    const tabs: Array<{ id: CenterTab; label: string; width: number }> = [
      { id: "library", label: libLabel, width: tabWidth(libLabel) },
      { id: "playlists", label: plLabel, width: tabWidth(plLabel) },
      { id: "signal", label: vizLabel, width: tabWidth(vizLabel) },
    ];
    const plName = this.store.selectedPlaylistName();
    if (plName !== null) {
      tabs.push({ id: "chosen", label: plName, width: tabWidth(plName) });
    }

    const row = document.createElement("div");
    row.className = "kv-tabs";

    for (const tab of tabs) {
      const el = document.createElement("div");
      const active = tab.id === this.store.centerTab;
      el.className = `kv-tab${active ? " is-active" : ""}`;
      el.style.width = `${tab.width}px`;
      el.style.borderColor = edgeColor;
      el.style.borderWidth = `${borderPx}px`;
      if (active) {
        el.style.background = panelBg;
        el.style.height = `${activeHeight}px`;
        el.style.borderBottomWidth = "0px";
      } else {
        el.style.height = "22px";
      }
      el.textContent = tab.label;
      el.title = tab.label;
      el.addEventListener("click", () => {
        this.store.setCenterTab(tab.id);
      });
      row.appendChild(el);
    }

    this.container.innerHTML = "";
    this.container.appendChild(row);
  }
}
