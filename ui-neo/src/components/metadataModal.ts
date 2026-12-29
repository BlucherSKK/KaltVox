// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api } from "../api";
import { albumKey, clock, escapeHtml, formatBytes } from "../format";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";
import type { LoadedMetadataDto, TrackMetadataDto } from "../types";

export class MetadataModalComponent {
  private readonly store: NeoStore;
  private scrim: HTMLDivElement | null = null;
  private activeTrackIndex: number | null = null;
  private coverMode: "keep" | "replace" | "remove" = "keep";
  private coverToken: number | null = null;
  private meta: TrackMetadataDto | null = null;
  private errorEl: HTMLDivElement | null = null;

  constructor(store: NeoStore) {
    this.store = store;
  }

  sync(): void {
    const modal = this.store.modal;
    if (!modal || modal.type !== "editMetadata") {
      this.destroy();
      return;
    }
    if (this.scrim && this.activeTrackIndex === modal.trackIndex) return;
    this.destroy();
    this.activeTrackIndex = modal.trackIndex;
    this.coverMode = "keep";
    this.coverToken = null;
    this.meta = null;
    void this.open(modal.trackIndex);
  }

  private async open(trackIndex: number): Promise<void> {
    const scrim = document.createElement("div");
    scrim.className = "neo-scrim";
    scrim.addEventListener("mousedown", (ev) => {
      if (ev.target === scrim) this.close();
    });

    const dialog = document.createElement("div");
    dialog.className = "neo-dialog";
    dialog.style.width = "min(800px, calc(100vw - 40px))";
    dialog.style.height = "min(590px, calc(100vh - 40px))";

    const header = document.createElement("div");
    header.className = "neo-dialog-header";
    const titleSpan = document.createElement("span");
    titleSpan.textContent = this.store.t("modal_edit_metadata_title");
    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "neo-icon-btn";
    closeBtn.innerHTML = iconSvg("close", "currentColor", 16);
    closeBtn.addEventListener("click", () => this.close());
    header.append(titleSpan, closeBtn);

    const body = document.createElement("div");
    body.className = "neo-dialog-body";
    const loading = document.createElement("div");
    loading.className = "neo-empty-inline";
    loading.textContent = this.store.t("meta_loading");
    body.appendChild(loading);

    dialog.append(header, body);
    scrim.appendChild(dialog);
    document.body.appendChild(scrim);
    this.scrim = scrim;

    try {
      const loaded = await api.readTrackMetadata(trackIndex);
      if (this.activeTrackIndex !== trackIndex || this.scrim !== scrim) return;
      this.populate(body, loaded);
    } catch (err) {
      if (this.scrim !== scrim) return;
      body.innerHTML = `<div class="neo-error-text">${escapeHtml(String(err))}</div>`;
    }
  }

  private populate(body: HTMLDivElement, loaded: LoadedMetadataDto): void {
    this.meta = { ...loaded.meta };
    this.coverMode = "keep";
    if (this.coverToken !== null) {
      void api.discardStagedCover(this.coverToken);
      this.coverToken = null;
    }

    const layout = document.createElement("div");
    layout.className = "neo-meta-layout";

    const left = document.createElement("div");
    left.className = "neo-meta-left";

    const coverBox = document.createElement("div");
    coverBox.className = "neo-meta-cover";
    const setCoverPreview = (dataUrl: string | null) => {
      coverBox.innerHTML = "";
      if (dataUrl) {
        const img = document.createElement("img");
        img.src = dataUrl;
        img.alt = "";
        coverBox.appendChild(img);
      } else {
        coverBox.textContent = this.store.t("meta_no_cover");
      }
    };
    setCoverPreview(loaded.coverDataUrl);

    const changeBtn = document.createElement("button");
    changeBtn.type = "button";
    changeBtn.className = "neo-btn";
    changeBtn.style.width = "200px";
    changeBtn.textContent = this.store.t("meta_change_cover");
    changeBtn.addEventListener("click", async () => {
      try {
        const picked = await api.pickCoverImage();
        if (!picked) return;
        if (this.coverToken !== null) void api.discardStagedCover(this.coverToken);
        this.coverToken = picked.token;
        this.coverMode = "replace";
        setCoverPreview(picked.previewDataUrl);
        this.setError(null);
      } catch (err) {
        this.setError(String(err));
      }
    });

    const removeBtn = document.createElement("button");
    removeBtn.type = "button";
    removeBtn.className = "neo-btn neo-btn-ghost";
    removeBtn.style.width = "200px";
    removeBtn.textContent = this.store.t("meta_remove_cover");
    removeBtn.addEventListener("click", () => {
      if (this.coverToken !== null) {
        void api.discardStagedCover(this.coverToken);
        this.coverToken = null;
      }
      this.coverMode = "remove";
      setCoverPreview(null);
      this.setError(null);
    });

    const fileName = document.createElement("div");
    fileName.className = "neo-meta-filename";
    fileName.textContent = loaded.fileName;
    fileName.title = loaded.path;

    const sizeText = formatBytes(loaded.fileSize, {
      b: this.store.t("unit_b"),
      kb: this.store.t("unit_kb"),
      mb: this.store.t("unit_mb"),
    });
    const infoLines = [
      this.store.t("meta_format", { value: loaded.formatLabel }),
      this.store.t("meta_duration", { value: clock(loaded.durationSecs) }),
      this.store.t("meta_size", { value: sizeText }),
    ];
    if (loaded.bitrate !== null) {
      infoLines.push(this.store.t("meta_bitrate", { value: `${loaded.bitrate} kbps` }));
    }
    if (loaded.sampleRate !== null) {
      infoLines.push(this.store.t("meta_sample_rate", { value: `${loaded.sampleRate} Hz` }));
    }
    if (loaded.channels !== null) {
      const ch =
        loaded.channels === 1
          ? this.store.t("channels_mono")
          : loaded.channels === 2
            ? this.store.t("channels_stereo")
            : this.store.t("channels_other", { count: loaded.channels });
      infoLines.push(this.store.t("meta_channels", { value: ch }));
    }
    const infoEl = document.createElement("div");
    infoEl.className = "neo-meta-info";
    infoEl.innerHTML = infoLines.map((l) => `<div>${escapeHtml(l)}</div>`).join("");

    left.append(coverBox, changeBtn, removeBtn, fileName, infoEl);

    const right = document.createElement("div");
    right.className = "neo-meta-right";

    right.appendChild(this.makeTextField(this.store.t("meta_field_title"), "title"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_artist"), "artist"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_album_artist"), "albumArtist"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_album"), "album"));

    const inline = document.createElement("div");
    inline.className = "neo-meta-row-inline";
    inline.appendChild(this.makeShortField(this.store.t("meta_field_year"), "year", 74));
    inline.appendChild(this.makePairField(this.store.t("meta_field_track"), "trackNumber", "trackTotal"));
    inline.appendChild(this.makePairField(this.store.t("meta_field_disc"), "discNumber", "discTotal"));
    right.appendChild(inline);

    right.appendChild(this.makeTextField(this.store.t("meta_field_genre"), "genre"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_composer"), "composer"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_original_artist"), "originalArtist"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_copyright"), "copyright"));

    const commentWrap = document.createElement("div");
    commentWrap.className = "neo-field";
    const commentLbl = document.createElement("div");
    commentLbl.className = "neo-field-label";
    commentLbl.textContent = this.store.t("meta_field_comment");
    const commentArea = document.createElement("textarea");
    commentArea.rows = 3;
    commentArea.value = this.meta.comment;
    commentArea.addEventListener("input", () => {
      if (this.meta) this.meta.comment = commentArea.value;
    });
    commentWrap.append(commentLbl, commentArea);
    right.appendChild(commentWrap);

    layout.append(left, right);

    this.errorEl = document.createElement("div");
    this.errorEl.className = "neo-error-text";
    this.setError(loaded.error);

    const footer = document.createElement("div");
    footer.className = "neo-dialog-footer";

    const resetBtn = document.createElement("button");
    resetBtn.type = "button";
    resetBtn.className = "neo-btn neo-btn-ghost";
    resetBtn.textContent = this.store.t("reset");
    resetBtn.addEventListener("click", async () => {
      try {
        const reloaded = await api.readTrackMetadata(loaded.trackIndex);
        this.populate(body, reloaded);
      } catch {
        this.setError(this.store.t("meta_reload_error"));
      }
    });

    const rightBtns = document.createElement("div");
    rightBtns.className = "neo-dialog-footer-right";

    const cancelBtn = document.createElement("button");
    cancelBtn.type = "button";
    cancelBtn.className = "neo-btn neo-btn-ghost";
    cancelBtn.textContent = this.store.t("cancel");
    cancelBtn.addEventListener("click", () => this.close());

    const saveBtn = document.createElement("button");
    saveBtn.type = "button";
    saveBtn.className = "neo-btn neo-btn-primary";
    saveBtn.textContent = this.store.t("save");
    saveBtn.addEventListener("click", async () => {
      if (!this.meta) return;
      saveBtn.disabled = true;
      try {
        const token = this.coverMode === "replace" ? this.coverToken : null;
        await api.saveTrackMetadata(loaded.trackIndex, this.meta, this.coverMode, token);
        this.coverToken = null;
        this.store.openArtists.add(this.meta.artist.trim());
        this.store.openAlbums.add(albumKey(this.meta.artist.trim(), this.meta.album.trim()));
        this.close();
      } catch (err) {
        this.setError(String(err));
      } finally {
        saveBtn.disabled = false;
      }
    });

    rightBtns.append(cancelBtn, saveBtn);
    footer.append(resetBtn, rightBtns);

    body.innerHTML = "";
    body.append(layout, this.errorEl, footer);
  }

  private makeTextField(label: string, key: keyof TrackMetadataDto): HTMLElement {
    const wrap = document.createElement("div");
    wrap.className = "neo-field";
    const lbl = document.createElement("div");
    lbl.className = "neo-field-label";
    lbl.textContent = label;
    const input = document.createElement("input");
    input.type = "text";
    input.value = this.meta?.[key] ?? "";
    input.addEventListener("input", () => {
      if (this.meta) this.meta[key] = input.value;
    });
    wrap.append(lbl, input);
    return wrap;
  }

  private makeShortField(label: string, key: keyof TrackMetadataDto, width: number): HTMLElement {
    const wrap = document.createElement("div");
    wrap.className = "neo-field";
    wrap.style.marginBottom = "0";
    const lbl = document.createElement("div");
    lbl.className = "neo-field-label";
    lbl.textContent = label;
    const input = document.createElement("input");
    input.type = "text";
    input.style.width = `${width}px`;
    input.value = this.meta?.[key] ?? "";
    input.addEventListener("input", () => {
      if (this.meta) this.meta[key] = input.value;
    });
    wrap.append(lbl, input);
    return wrap;
  }

  private makePairField(
    label: string,
    firstKey: keyof TrackMetadataDto,
    secondKey: keyof TrackMetadataDto
  ): HTMLElement {
    const wrap = document.createElement("div");
    wrap.className = "neo-field";
    wrap.style.marginBottom = "0";
    const lbl = document.createElement("div");
    lbl.className = "neo-field-label";
    lbl.textContent = label;
    const pair = document.createElement("div");
    pair.className = "neo-meta-pair";
    const a = document.createElement("input");
    a.type = "text";
    a.style.width = "46px";
    a.value = this.meta?.[firstKey] ?? "";
    a.addEventListener("input", () => {
      if (this.meta) this.meta[firstKey] = a.value;
    });
    const slash = document.createElement("span");
    slash.style.color = "var(--neo-text-muted)";
    slash.textContent = "/";
    const b = document.createElement("input");
    b.type = "text";
    b.style.width = "46px";
    b.value = this.meta?.[secondKey] ?? "";
    b.addEventListener("input", () => {
      if (this.meta) this.meta[secondKey] = b.value;
    });
    pair.append(a, slash, b);
    wrap.append(lbl, pair);
    return wrap;
  }

  private setError(msg: string | null): void {
    if (!this.errorEl) return;
    this.errorEl.textContent = msg ?? "";
    this.errorEl.style.display = msg ? "block" : "none";
  }

  private close(): void {
    if (this.coverToken !== null) {
      void api.discardStagedCover(this.coverToken);
      this.coverToken = null;
    }
    this.store.setModal(null);
    this.destroy();
  }

  private destroy(): void {
    if (this.coverToken !== null) {
      void api.discardStagedCover(this.coverToken);
      this.coverToken = null;
    }
    this.scrim?.remove();
    this.scrim = null;
    this.errorEl = null;
    this.activeTrackIndex = null;
    this.meta = null;
  }
}
