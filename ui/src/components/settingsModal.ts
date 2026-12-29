// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api } from "../api";
import { formatBlur } from "../format";
import { iconSvg } from "../icons";
import type { AppStore } from "../state";

export class SettingsModalComponent {
  private readonly store: AppStore;
  private scrim: HTMLDivElement | null = null;
  private langMenu: HTMLDivElement | null = null;
  private langBtn: HTMLButtonElement | null = null;
  private langCleanup: (() => void) | null = null;
  private musicDraft = "";
  private sizeDraft = 36;
  private blurDraft = 0.5;
  private langDraft = "";

  constructor(store: AppStore) {
    this.store = store;
  }

  sync(): void {
    if (!this.store.settingsOpen) {
      this.destroy();
      return;
    }
    if (this.scrim) return;

    const snap = this.store.settingsSnapshot ?? {
      musicDir: this.store.config.musicDir,
      thumbSize: this.store.config.thumbSize,
      thumbBlur: this.store.config.thumbBlur,
      language: this.store.config.language,
    };
    this.musicDraft = snap.musicDir ?? "";
    this.sizeDraft = Math.round(snap.thumbSize);
    this.blurDraft = Math.round(snap.thumbBlur * 10) / 10;
    this.langDraft = snap.language ?? "";

    const scrim = document.createElement("div");
    scrim.className = "kv-scrim";
    scrim.addEventListener("mousedown", (ev) => {
      if (ev.target === scrim) this.cancel();
    });

    const dialog = document.createElement("div");
    dialog.className = "kv-dialog";
    dialog.style.width = "min(50vw, calc(100vw - 16px))";
    dialog.style.height = "min(58vh, calc(100vh - 16px))";
    dialog.style.minWidth = "320px";
    dialog.style.minHeight = "300px";

    const header = document.createElement("div");
    header.className = "kv-dialog-header";
    const titleSpan = document.createElement("span");
    titleSpan.textContent = this.store.t("settings");
    header.appendChild(titleSpan);
    const closeBtn = document.createElement("button");
    closeBtn.className = "kv-dialog-close";
    closeBtn.innerHTML = iconSvg("close", "#ffb143", 12);
    closeBtn.addEventListener("click", () => this.cancel());
    header.appendChild(closeBtn);

    const body = document.createElement("div");
    body.className = "kv-dialog-body";

    const scroll = document.createElement("div");
    scroll.className = "kv-scroll";

    const langField = document.createElement("div");
    langField.className = "kv-field";
    langField.style.marginBottom = "12px";

    const langLabel = document.createElement("div");
    langLabel.className = "kv-field-label";
    langLabel.textContent = this.store.t("settings_language");

    const resolvedEntry = this.store.config.availableLanguages.find(
      (l) => l.code === this.store.config.resolvedLanguage
    );
    const autoLabel = resolvedEntry
      ? `${this.store.t("settings_language_auto")} (${resolvedEntry.nativeName})`
      : this.store.t("settings_language_auto");
    const langOptions: Array<{ value: string; label: string; display: string; code: string }> = [
      {
        value: "",
        label: autoLabel,
        display: autoLabel,
        code: this.store.config.resolvedLanguage,
      },
      ...this.store.config.availableLanguages.map((lang) => ({
        value: lang.code,
        label: lang.nativeName,
        display: `${lang.nativeName} (${lang.code})`,
        code: lang.code,
      })),
    ];

    const langBtn = document.createElement("button");
    langBtn.type = "button";
    langBtn.className = "kv-select-btn";
    const langBtnLabel = document.createElement("span");
    langBtnLabel.className = "kv-select-label";
    const currentOpt =
      langOptions.find((o) => o.value === this.langDraft) ?? langOptions[0];
    langBtnLabel.textContent = currentOpt.display;
    const langCaret = document.createElement("span");
    langCaret.className = "kv-select-caret";
    langCaret.innerHTML = iconSvg("down", "#ffb143", 10);
    langBtn.append(langBtnLabel, langCaret);
    this.langBtn = langBtn;

    langBtn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      if (this.langMenu) {
        this.closeLangMenu();
      } else {
        this.openLangMenu(langBtn, langBtnLabel, langOptions, scroll);
      }
    });
    langField.append(langLabel, langBtn);
    scroll.appendChild(langField);

    const hint = document.createElement("div");
    hint.className = "kv-field-label";
    hint.style.marginBottom = "6px";
    hint.textContent = this.store.t("settings_music_dir_hint");
    scroll.appendChild(hint);

    const pathRow = document.createElement("div");
    pathRow.style.display = "flex";
    pathRow.style.gap = "8px";
    pathRow.style.marginBottom = "14px";

    const pathInput = document.createElement("input");
    pathInput.type = "text";
    pathInput.placeholder = this.store.t("settings_music_dir_placeholder");
    pathInput.value = this.musicDraft;
    pathInput.style.flex = "1 1 auto";
    pathInput.addEventListener("input", () => {
      this.musicDraft = pathInput.value;
    });

    const browseBtn = document.createElement("button");
    browseBtn.className = "kv-btn";
    browseBtn.textContent = this.store.t("browse");
    browseBtn.addEventListener("click", async () => {
      const picked = await api.pickMusicFolder();
      if (picked) {
        this.musicDraft = picked;
        pathInput.value = picked;
      }
    });
    pathRow.append(pathInput, browseBtn);
    scroll.appendChild(pathRow);

    scroll.appendChild(
      this.buildSlider(this.store.t("settings_thumb_size"), this.sizeDraft, 20, 96, true, (val) => {
        this.sizeDraft = val;
        this.store.config.thumbSize = val;
        void api.previewThumbSettings(this.sizeDraft, this.blurDraft);
        this.store.emit("config");
      })
    );

    const gap = document.createElement("div");
    gap.style.height = "12px";
    scroll.appendChild(gap);

    scroll.appendChild(
      this.buildSlider(this.store.t("settings_thumb_blur"), this.blurDraft, 0, 8, false, (val) => {
        this.blurDraft = val;
        this.store.config.thumbBlur = val;
        void api.previewThumbSettings(this.sizeDraft, this.blurDraft);
        this.store.emit("config");
      })
    );

    const footer = document.createElement("div");
    footer.className = "kv-dialog-footer";

    const delBtn = document.createElement("button");
    delBtn.className = "kv-btn kv-btn-danger";
    delBtn.style.minWidth = "92px";
    delBtn.textContent = this.store.t("settings_delete_db");
    delBtn.addEventListener("click", () => {
      this.cancel();
      this.store.resetFolds();
      void api.deleteDatabase();
    });

    const right = document.createElement("div");
    right.className = "kv-dialog-footer-right";

    const cancelBtn = document.createElement("button");
    cancelBtn.className = "kv-btn";
    cancelBtn.style.minWidth = "84px";
    cancelBtn.textContent = this.store.t("cancel");
    cancelBtn.addEventListener("click", () => this.cancel());

    const saveBtn = document.createElement("button");
    saveBtn.className = "kv-btn kv-btn-accent";
    saveBtn.style.minWidth = "84px";
    saveBtn.textContent = this.store.t("save");
    saveBtn.addEventListener("click", () => {
      void api.saveSettings(
        this.musicDraft,
        this.sizeDraft,
        this.blurDraft,
        this.langDraft || null
      );
      this.store.closeSettings();
      this.destroy();
    });

    right.append(cancelBtn, saveBtn);
    footer.append(delBtn, right);

    body.append(scroll, footer);
    dialog.append(header, body);
    scrim.appendChild(dialog);
    document.body.appendChild(scrim);
    this.scrim = scrim;
  }

  cancel(): void {
    const snap = this.store.settingsSnapshot;
    if (snap) {
      this.store.config.thumbSize = snap.thumbSize;
      this.store.config.thumbBlur = snap.thumbBlur;
      void api.revertThumbSettings(snap.thumbSize, snap.thumbBlur);
      this.store.emit("config");
    }
    this.store.closeSettings();
    this.destroy();
  }

  private openLangMenu(
    btn: HTMLButtonElement,
    labelEl: HTMLSpanElement,
    options: Array<{ value: string; label: string; display: string; code: string }>,
    scrollHost: HTMLElement
  ): void {
    this.closeLangMenu();
    const menu = document.createElement("div");
    menu.className = "kv-select-menu";

    let selectedEl: HTMLDivElement | null = null;
    for (const opt of options) {
      const item = document.createElement("div");
      const isSelected = opt.value === this.langDraft;
      item.className = `kv-select-option${isSelected ? " is-selected" : ""}`;
      const nameSpan = document.createElement("span");
      nameSpan.className = "kv-select-option-name";
      nameSpan.textContent = opt.label;
      const codeSpan = document.createElement("span");
      codeSpan.className = "kv-select-code";
      codeSpan.textContent = opt.code;
      item.append(nameSpan, codeSpan);
      item.addEventListener("click", (ev) => {
        ev.stopPropagation();
        this.langDraft = opt.value;
        labelEl.textContent = opt.display;
        this.closeLangMenu();
      });
      if (isSelected) selectedEl = item;
      menu.appendChild(item);
    }

    const rect = btn.getBoundingClientRect();
    menu.style.left = `${rect.left}px`;
    menu.style.width = `${rect.width}px`;
    const spaceBelow = window.innerHeight - rect.bottom - 8;
    const spaceAbove = rect.top - 8;
    if (spaceBelow < 180 && spaceAbove > spaceBelow) {
      menu.style.bottom = `${window.innerHeight - rect.top + 2}px`;
      menu.style.maxHeight = `${Math.max(120, Math.min(240, spaceAbove))}px`;
    } else {
      menu.style.top = `${rect.bottom + 2}px`;
      menu.style.maxHeight = `${Math.max(120, Math.min(240, spaceBelow))}px`;
    }

    document.body.appendChild(menu);
    this.langMenu = menu;
    btn.classList.add("is-open");
    selectedEl?.scrollIntoView({ block: "nearest" });

    const onMouseDown = (ev: MouseEvent) => {
      const target = ev.target as Node;
      if (this.langMenu?.contains(target) || this.langBtn?.contains(target)) return;
      this.closeLangMenu();
    };
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key !== "Escape") return;
      ev.preventDefault();
      ev.stopPropagation();
      this.closeLangMenu();
    };
    const onDismiss = () => this.closeLangMenu();

    window.addEventListener("mousedown", onMouseDown);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("resize", onDismiss);
    scrollHost.addEventListener("scroll", onDismiss);

    this.langCleanup = () => {
      window.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("resize", onDismiss);
      scrollHost.removeEventListener("scroll", onDismiss);
    };
  }

  private closeLangMenu(): void {
    this.langCleanup?.();
    this.langCleanup = null;
    this.langMenu?.remove();
    this.langMenu = null;
    this.langBtn?.classList.remove("is-open");
  }

  private destroy(): void {
    this.closeLangMenu();
    this.langBtn = null;
    this.scrim?.remove();
    this.scrim = null;
  }

  private buildSlider(
    label: string,
    initial: number,
    min: number,
    max: number,
    integer: boolean,
    onChange: (val: number) => void
  ): HTMLElement {
    const wrap = document.createElement("div");
    wrap.className = "kv-field";

    const labelEl = document.createElement("div");
    labelEl.className = "kv-field-label";
    labelEl.style.fontSize = "13px";
    labelEl.style.color = "var(--kv-text-sec)";
    labelEl.textContent = label;

    const row = document.createElement("div");
    row.className = "kv-slider-row";

    const bar = document.createElement("div");
    bar.className = "kv-meter";
    const fill = document.createElement("div");
    fill.className = "kv-meter-fill";
    bar.appendChild(fill);

    const input = document.createElement("input");
    input.type = "text";

    const unit = document.createElement("span");
    unit.className = "kv-slider-unit";
    unit.textContent = "px";

    const span = Math.max(0.0001, max - min);
    const snapVal = (raw: number) => {
      const clamped = Math.min(max, Math.max(min, raw));
      return integer ? Math.round(clamped) : Math.round(clamped * 10) / 10;
    };
    const syncVisual = (v: number) => {
      fill.style.width = `${(((v - min) / span) * 100).toFixed(2)}%`;
      input.value = integer ? String(Math.round(v)) : formatBlur(v);
    };
    syncVisual(initial);

    const fromPointer = (ev: PointerEvent) => {
      const r = bar.getBoundingClientRect();
      const frac = Math.min(1, Math.max(0, (ev.clientX - r.left) / Math.max(1, r.width)));
      const v = snapVal(min + frac * span);
      syncVisual(v);
      onChange(v);
    };

    bar.addEventListener("pointerdown", (ev) => {
      if (ev.button !== 0) return;
      bar.setPointerCapture(ev.pointerId);
      fromPointer(ev);
    });
    bar.addEventListener("pointermove", (ev) => {
      if (!bar.hasPointerCapture(ev.pointerId)) return;
      fromPointer(ev);
    });
    bar.addEventListener("pointerup", (ev) => {
      if (bar.hasPointerCapture(ev.pointerId)) bar.releasePointerCapture(ev.pointerId);
    });

    input.addEventListener("input", () => {
      const parsed = parseFloat(input.value.trim().replace(",", "."));
      if (Number.isFinite(parsed)) {
        const v = snapVal(parsed);
        fill.style.width = `${(((v - min) / span) * 100).toFixed(2)}%`;
        onChange(v);
      }
    });
    input.addEventListener("blur", () => {
      const parsed = parseFloat(input.value.trim().replace(",", "."));
      const v = Number.isFinite(parsed) ? snapVal(parsed) : initial;
      syncVisual(v);
      onChange(v);
    });

    row.append(bar, input, unit);
    wrap.append(labelEl, row);
    return wrap;
  }
}
