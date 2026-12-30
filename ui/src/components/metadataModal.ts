// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api } from "../api";
import { albumKey, clock, formatBytes } from "../format";
import { iconSvg } from "../icons";
import type { AppStore } from "../state";
import type { LoadedMetadataDto, TrackMetadataDto } from "../types";

export class MetadataModalComponent {
  private readonly store: AppStore;
  private scrim: HTMLDivElement | null = null;
  private activeTrackIndex: number | null = null;
  private coverMode: "keep" | "replace" | "remove" = "keep";
  private coverToken: number | null = null;
  private meta: TrackMetadataDto | null = null;
  private errorEl: HTMLDivElement | null = null;

  constructor(store: AppStore) {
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
    scrim.className = "kv-scrim";
    scrim.addEventListener("mousedown", (ev) => {
      if (ev.target === scrim) this.close();
    });

    const dialog = document.createElement("div");
    dialog.className = "kv-dialog";
    dialog.style.width = "min(760px, calc(100vw - 40px))";
    dialog.style.height = "min(540px, calc(100vh - 40px))";

    const header = document.createElement("div");
    header.className = "kv-dialog-header";
    const titleSpan = document.createElement("span");
    titleSpan.textContent = this.store.t("modal_edit_metadata_title");
    header.appendChild(titleSpan);
    const closeBtn = document.createElement("button");
    closeBtn.className = "kv-dialog-close";
    closeBtn.innerHTML = iconSvg("close", "var(--kv-amber)", 12);
    closeBtn.addEventListener("click", () => this.close());
    header.appendChild(closeBtn);

    const body = document.createElement("div");
    body.className = "kv-dialog-body";
    const loading = document.createElement("div");
    loading.className = "kv-empty-hint";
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
      body.innerHTML = `<div class="kv-error-text">${String(err)}</div>`;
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
    layout.className = "kv-meta-layout";

    const left = document.createElement("div");
    left.className = "kv-meta-left";

    const coverBox = document.createElement("div");
    coverBox.className = "kv-meta-cover";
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
    changeBtn.className = "kv-btn";
    changeBtn.style.width = "196px";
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
    removeBtn.className = "kv-btn";
    removeBtn.style.width = "196px";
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
    fileName.className = "kv-meta-filename";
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
    infoEl.className = "kv-meta-info";
    infoEl.innerHTML = infoLines.map((l) => `<div>${escapeHtml(l)}</div>`).join("");

    left.append(coverBox, changeBtn, removeBtn, fileName, infoEl);

    const right = document.createElement("div");
    right.className = "kv-meta-right";

    right.appendChild(this.makeTextField(this.store.t("meta_field_title"), "title"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_artist"), "artist"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_album_artist"), "albumArtist"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_album"), "album"));

    const inline = document.createElement("div");
    inline.className = "kv-meta-row-inline";
    inline.appendChild(this.makeShortField(this.store.t("meta_field_year"), "year", 64));
    inline.appendChild(this.makePairField(this.store.t("meta_field_track"), "trackNumber", "trackTotal"));
    inline.appendChild(this.makePairField(this.store.t("meta_field_disc"), "discNumber", "discTotal"));
    right.appendChild(inline);

    right.appendChild(this.makeTextField(this.store.t("meta_field_genre"), "genre"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_composer"), "composer"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_original_artist"), "originalArtist"));
    right.appendChild(this.makeTextField(this.store.t("meta_field_copyright"), "copyright"));

    const commentWrap = document.createElement("div");
    commentWrap.className = "kv-field";
    const commentLbl = document.createElement("div");
    commentLbl.className = "kv-field-label";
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
    this.errorEl.className = "kv-error-text";
    this.setError(loaded.error);

    const footer = document.createElement("div");
    footer.className = "kv-dialog-footer";

    const resetBtn = document.createElement("button");
    resetBtn.className = "kv-btn";
    resetBtn.style.minWidth = "92px";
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
    rightBtns.className = "kv-dialog-footer-right";

    const cancelBtn = document.createElement("button");
    cancelBtn.className = "kv-btn";
    cancelBtn.style.minWidth = "88px";
    cancelBtn.textContent = this.store.t("cancel");
    cancelBtn.addEventListener("click", () => this.close());

    const saveBtn = document.createElement("button");
    saveBtn.className = "kv-btn kv-btn-accent";
    saveBtn.style.minWidth = "98px";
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
    wrap.className = "kv-field";
    const lbl = document.createElement("div");
    lbl.className = "kv-field-label";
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

  private makeShortField(
    label: string,
    key: keyof TrackMetadataDto,
    width: number
  ): HTMLElement {
    const wrap = document.createElement("div");
    wrap.className = "kv-field";
    wrap.style.marginBottom = "0";
    const lbl = document.createElement("div");
    lbl.className = "kv-field-label";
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
    wrap.className = "kv-field";
    wrap.style.marginBottom = "0";
    const lbl = document.createElement("div");
    lbl.className = "kv-field-label";
    lbl.textContent = label;
    const pair = document.createElement("div");
    pair.className = "kv-meta-pair";
    const a = document.createElement("input");
    a.type = "text";
    a.style.width = "40px";
    a.value = this.meta?.[firstKey] ?? "";
    a.addEventListener("input", () => {
      if (this.meta) this.meta[firstKey] = a.value;
    });
    const slash = document.createElement("span");
    slash.style.color = "var(--kv-text-muted)";
    slash.textContent = "/";
    const b = document.createElement("input");
    b.type = "text";
    b.style.width = "40px";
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

function escapeHtml(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
