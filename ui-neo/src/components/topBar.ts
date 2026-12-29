// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { currentWindow } from "../api";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";
import type { ResizeDir } from "../types";

const RESIZE_HANDLES: Array<{ cls: string; dir: ResizeDir }> = [
  { cls: "neo-resize-n", dir: "North" },
  { cls: "neo-resize-s", dir: "South" },
  { cls: "neo-resize-w", dir: "West" },
  { cls: "neo-resize-e", dir: "East" },
  { cls: "neo-resize-nw", dir: "NorthWest" },
  { cls: "neo-resize-ne", dir: "NorthEast" },
  { cls: "neo-resize-sw", dir: "SouthWest" },
  { cls: "neo-resize-se", dir: "SouthEast" },
];

export function mountResizeHandles(container: HTMLElement): void {
  const win = currentWindow();
  for (const h of RESIZE_HANDLES) {
    const el = document.createElement("div");
    el.className = `neo-resize-handle ${h.cls}`;
    el.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0) return;
      ev.preventDefault();
      void win.startResizeDragging(h.dir);
    });
    container.appendChild(el);
  }
}

export class TopBarComponent {
  readonly element: HTMLDivElement;
  private readonly store: NeoStore;
  private readonly backBtn: HTMLButtonElement;
  private readonly fwdBtn: HTMLButtonElement;
  private readonly homeBtn: HTMLButtonElement;
  private readonly searchWrap: HTMLDivElement;
  private readonly searchInput: HTMLInputElement;
  private readonly noticeEl: HTMLDivElement;
  private readonly vizBtn: HTMLButtonElement;
  private readonly gearBtn: HTMLButtonElement;
  private readonly minBtn: HTMLButtonElement;
  private readonly maxBtn: HTMLButtonElement;
  private readonly closeBtn: HTMLButtonElement;
  private onCloseSettings: (() => void) | null = null;

  constructor(store: NeoStore) {
    this.store = store;
    const win = currentWindow();

    const bar = document.createElement("div");
    bar.className = "neo-topbar";
    this.element = bar;

    const left = document.createElement("div");
    left.className = "neo-topbar-left";

    const brand = document.createElement("div");
    brand.className = "neo-brand";
    brand.innerHTML = `<span class="neo-brand-dot"></span><span>KaltVox</span>`;

    this.backBtn = document.createElement("button");
    this.backBtn.className = "neo-nav-circle";
    this.backBtn.innerHTML = iconSvg("back", "currentColor", 16);
    this.backBtn.addEventListener("click", () => this.store.goBack());

    this.fwdBtn = document.createElement("button");
    this.fwdBtn.className = "neo-nav-circle";
    this.fwdBtn.innerHTML = iconSvg("forward", "currentColor", 16);
    this.fwdBtn.addEventListener("click", () => this.store.goForward());

    left.append(brand, this.backBtn, this.fwdBtn);

    const center = document.createElement("div");
    center.className = "neo-topbar-center";

    this.homeBtn = document.createElement("button");
    this.homeBtn.className = "neo-home-btn";
    this.homeBtn.innerHTML = iconSvg("home", "currentColor", 19);
    this.homeBtn.addEventListener("click", () => {
      this.store.navigate({ kind: "library" });
    });

    this.searchWrap = document.createElement("div");
    this.searchWrap.className = "neo-search-pill";
    const searchIcon = document.createElement("span");
    searchIcon.className = "neo-search-icon";
    searchIcon.innerHTML = iconSvg("search", "currentColor", 17);

    this.searchInput = document.createElement("input");
    this.searchInput.type = "text";
    this.searchInput.addEventListener("input", () => {
      this.store.setSearchQuery(this.searchInput.value);
      this.searchWrap.classList.toggle("has-value", this.searchInput.value.length > 0);
      if (this.searchInput.value.trim().length > 0 && this.store.route.kind === "signal") {
        this.store.navigate({ kind: "library" });
      }
    });
    this.searchInput.addEventListener("keydown", (ev) => {
      if (ev.key !== "Escape") return;
      if (this.searchInput.value.length > 0) {
        ev.preventDefault();
        ev.stopPropagation();
        this.clearSearch();
      } else {
        this.searchInput.blur();
      }
    });

    const clearBtn = document.createElement("button");
    clearBtn.className = "neo-search-clear";
    clearBtn.type = "button";
    clearBtn.innerHTML = iconSvg("close", "currentColor", 12);
    clearBtn.addEventListener("click", () => {
      this.clearSearch();
      this.searchInput.focus();
    });

    this.searchWrap.append(searchIcon, this.searchInput, clearBtn);
    center.append(this.homeBtn, this.searchWrap);

    const right = document.createElement("div");
    right.className = "neo-topbar-right";

    this.noticeEl = document.createElement("div");
    this.noticeEl.className = "neo-notice";

    this.vizBtn = document.createElement("button");
    this.vizBtn.className = "neo-icon-btn";
    this.vizBtn.innerHTML = iconSvg("visualizer", "currentColor", 17);
    this.vizBtn.addEventListener("click", () => {
      if (this.store.route.kind === "signal") {
        this.store.navigate({ kind: "library" });
      } else {
        this.store.navigate({ kind: "signal" });
      }
    });

    this.gearBtn = document.createElement("button");
    this.gearBtn.className = "neo-icon-btn";
    this.gearBtn.innerHTML = iconSvg("gear", "currentColor", 17);
    this.gearBtn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      if (this.store.settingsOpen) {
        if (this.onCloseSettings) this.onCloseSettings();
        else this.store.closeSettings();
      } else {
        this.store.openSettings();
      }
    });

    const divider = document.createElement("div");
    divider.className = "neo-win-divider";

    this.minBtn = makeWinBtn("min", false, () => void win.minimize());
    this.maxBtn = makeWinBtn("max", false, () => void win.toggleMaximize());
    this.closeBtn = makeWinBtn("close", true, () => void win.close());

    right.append(
      this.noticeEl,
      this.vizBtn,
      this.gearBtn,
      divider,
      this.minBtn,
      this.maxBtn,
      this.closeBtn
    );

    bar.append(left, center, right);

    bar.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0) return;
      if ((ev.target as HTMLElement).closest("button, input, .neo-search-pill")) return;
      void win.startDragging();
    });
    bar.addEventListener("dblclick", (ev) => {
      if ((ev.target as HTMLElement).closest("button, input, .neo-search-pill")) return;
      void win.toggleMaximize();
    });

    this.render();
  }

  setCloseSettingsHandler(fn: () => void): void {
    this.onCloseSettings = fn;
  }

  clearSearch(): void {
    this.searchInput.value = "";
    this.searchWrap.classList.remove("has-value");
    this.store.setSearchQuery("");
  }

  focusSearch(): void {
    this.searchInput.focus();
    this.searchInput.select();
  }

  render(): void {
    this.backBtn.disabled = !this.store.canGoBack();
    this.fwdBtn.disabled = !this.store.canGoForward();
    this.homeBtn.classList.toggle("is-active", this.store.route.kind === "library");
    this.homeBtn.title = this.store.t("tab_library");
    this.vizBtn.classList.toggle("is-active", this.store.route.kind === "signal");
    this.vizBtn.title = this.store.t("tab_visualizer");
    this.gearBtn.title = this.store.t("settings");
    this.minBtn.title = this.store.t("window_minimize");
    this.maxBtn.title = this.store.t("window_maximize");
    this.closeBtn.title = this.store.t("window_close");
    this.searchInput.placeholder = this.store.t("tab_library");
    this.noticeEl.textContent = this.store.playback.notice;
    this.noticeEl.title = this.store.playback.notice;
  }
}

function makeWinBtn(
  icon: "min" | "max" | "close",
  isClose: boolean,
  onClick: () => void
): HTMLButtonElement {
  const btn = document.createElement("button");
  btn.className = `neo-win-btn${isClose ? " is-close" : ""}`;
  btn.innerHTML = iconSvg(icon, "currentColor", 14);
  btn.addEventListener("click", (ev) => {
    ev.stopPropagation();
    onClick();
  });
  return btn;
}
