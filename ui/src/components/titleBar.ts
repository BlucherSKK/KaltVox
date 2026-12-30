// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, currentWindow } from "../api";
import { iconSvg } from "../icons";
import { blockText, findBlock } from "../layout";
import type { AppStore } from "../state";
import type { ResizeDir } from "../types";

const RESIZE_HANDLES: Array<{ cls: string; dir: ResizeDir }> = [
  { cls: "kv-resize-n", dir: "North" },
  { cls: "kv-resize-s", dir: "South" },
  { cls: "kv-resize-w", dir: "West" },
  { cls: "kv-resize-e", dir: "East" },
  { cls: "kv-resize-nw", dir: "NorthWest" },
  { cls: "kv-resize-ne", dir: "NorthEast" },
  { cls: "kv-resize-sw", dir: "SouthWest" },
  { cls: "kv-resize-se", dir: "SouthEast" },
];

export function mountResizeHandles(container: HTMLElement): void {
  const win = currentWindow();
  for (const h of RESIZE_HANDLES) {
    const el = document.createElement("div");
    el.className = `kv-resize-handle ${h.cls}`;
    el.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0) return;
      ev.preventDefault();
      void win.startResizeDragging(h.dir);
    });
    container.appendChild(el);
  }
}

export class TitleBarComponent {
  private readonly gearBtn: HTMLButtonElement;
  private readonly minBtn: HTMLButtonElement;
  private readonly maxBtn: HTMLButtonElement;
  private readonly closeBtn: HTMLButtonElement;
  private readonly captionEl: HTMLDivElement;
  private readonly noticeEl: HTMLDivElement;
  private readonly store: AppStore;

  constructor(container: HTMLElement, store: AppStore) {
    this.store = store;
    const win = currentWindow();

    const bar = document.createElement("div");
    bar.className = "kv-titlebar";

    const gearBtn = document.createElement("button");
    this.gearBtn = gearBtn;
    gearBtn.className = "kv-icon-btn";
    gearBtn.style.width = "28px";
    gearBtn.style.height = "28px";
    gearBtn.title = store.t("settings");
    gearBtn.innerHTML = iconSvg("gear", "#f3e6d0", 14);
    gearBtn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      if (store.settingsOpen) {
        const snap = store.settingsSnapshot;
        if (snap) {
          store.config.thumbSize = snap.thumbSize;
          store.config.thumbBlur = snap.thumbBlur;
          store.config.accentColor = snap.accentColor;
          void api.revertThumbSettings(snap.thumbSize, snap.thumbBlur);
          store.emit("config");
        }
        store.closeSettings();
      } else {
        store.openSettings();
      }
    });

    this.captionEl = document.createElement("div");
    this.captionEl.className = "kv-title-caption";

    const spacer = document.createElement("div");
    spacer.className = "kv-title-spacer";

    this.noticeEl = document.createElement("div");
    this.noticeEl.className = "kv-title-notice";

    const controls = document.createElement("div");
    controls.className = "kv-title-controls";

    const minBtn = makeChromeBtn("min", "#f3e6d0", store.t("window_minimize"), () => void win.minimize());
    const maxBtn = makeChromeBtn("max", "#f3e6d0", store.t("window_maximize"), () => void win.toggleMaximize());
    const closeBtn = makeChromeBtn("close", "var(--kv-amber)", store.t("window_close"), () => void win.close());
    this.minBtn = minBtn;
    this.maxBtn = maxBtn;
    this.closeBtn = closeBtn;

    controls.append(minBtn, maxBtn, closeBtn);
    bar.append(gearBtn, this.captionEl, spacer, this.noticeEl, controls);

    bar.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0) return;
      if ((ev.target as HTMLElement).closest("button")) return;
      void win.startDragging();
    });
    bar.addEventListener("dblclick", (ev) => {
      if ((ev.target as HTMLElement).closest("button")) return;
      void win.toggleMaximize();
    });

    container.innerHTML = "";
    container.appendChild(bar);
    this.render();
  }

  render(): void {
    const block = findBlock(this.store.config, "titleBar");
    const title = block ? blockText(block, "title") : "";
    this.captionEl.textContent = title || "KaltVox";
    this.noticeEl.textContent = this.store.playback.notice;
    this.gearBtn.title = this.store.t("settings");
    this.minBtn.title = this.store.t("window_minimize");
    this.maxBtn.title = this.store.t("window_maximize");
    this.closeBtn.title = this.store.t("window_close");
  }
}

function makeChromeBtn(
  icon: "min" | "max" | "close",
  color: string,
  title: string,
  onClick: () => void
): HTMLButtonElement {
  const btn = document.createElement("button");
  btn.className = "kv-icon-btn";
  btn.style.width = "28px";
  btn.style.height = "28px";
  btn.title = title;
  btn.innerHTML = iconSvg(icon, color, 12);
  btn.addEventListener("click", (ev) => {
    ev.stopPropagation();
    onClick();
  });
  return btn;
}
