// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api } from "../api";
import { iconSvg } from "../icons";
import type { AppStore } from "../state";
import type { ModalState } from "../types";
import { buildCheckRow } from "./contextMenu";

export class PlaylistModalsComponent {
  private readonly store: AppStore;
  private scrim: HTMLDivElement | null = null;
  private renderedModal: ModalState | null = null;
  private listEl: HTMLDivElement | null = null;

  constructor(store: AppStore) {
    this.store = store;
  }

  sync(): void {
    const modal = this.store.modal;
    if (!modal || modal.type === "editMetadata") {
      this.destroy();
      return;
    }
    if (this.renderedModal === modal && this.scrim) {
      if (modal.type === "pickPlaylist") this.renderChecklist(modal.tracks);
      return;
    }
    this.destroy();
    this.renderedModal = modal;

    const scrim = document.createElement("div");
    scrim.className = "kv-scrim";
    scrim.addEventListener("mousedown", (ev) => {
      if (ev.target === scrim) this.store.setModal(null);
    });

    const dialog = document.createElement("div");
    dialog.className = "kv-dialog";

    const header = document.createElement("div");
    header.className = "kv-dialog-header";
    const titleSpan = document.createElement("span");
    titleSpan.textContent =
      modal.type === "pickPlaylist"
        ? this.store.t("modal_add_to_playlist_title")
        : this.store.t("modal_delete_playlist_title");
    const closeBtn = document.createElement("button");
    closeBtn.className = "kv-dialog-close";
    closeBtn.innerHTML = iconSvg("close", "var(--kv-amber)", 12);
    closeBtn.addEventListener("click", () => this.store.setModal(null));
    header.append(titleSpan, closeBtn);

    const body = document.createElement("div");
    body.className = "kv-dialog-body";

    if (modal.type === "pickPlaylist") {
      dialog.style.width = "min(360px, calc(100vw - 32px))";
      const sub = document.createElement("div");
      sub.className = "kv-field-label";
      sub.style.marginBottom = "6px";
      sub.textContent = modal.title;

      const list = document.createElement("div");
      list.className = "kv-scroll";
      list.style.maxHeight = "260px";
      list.style.minHeight = "64px";
      this.listEl = list;
      this.renderChecklist(modal.tracks);

      const footer = document.createElement("div");
      footer.className = "kv-dialog-footer";
      const right = document.createElement("div");
      right.className = "kv-dialog-footer-right";
      const doneBtn = document.createElement("button");
      doneBtn.className = "kv-btn";
      doneBtn.style.minWidth = "84px";
      doneBtn.textContent = this.store.t("done");
      doneBtn.addEventListener("click", () => this.store.setModal(null));
      right.appendChild(doneBtn);
      footer.appendChild(right);

      body.append(sub, list, footer);
    } else {
      dialog.style.width = "min(380px, calc(100vw - 32px))";
      const msg = document.createElement("div");
      msg.style.fontSize = "14px";
      msg.style.color = "var(--kv-text)";
      msg.style.marginBottom = "6px";
      msg.textContent = this.store.t("modal_delete_playlist_confirm", { name: modal.playlistName });

      const sub = document.createElement("div");
      sub.className = "kv-field-label";
      sub.style.marginBottom = "18px";
      sub.textContent = this.store.t("modal_delete_playlist_hint");

      const footer = document.createElement("div");
      footer.className = "kv-dialog-footer";
      const right = document.createElement("div");
      right.className = "kv-dialog-footer-right";

      const cancelBtn = document.createElement("button");
      cancelBtn.className = "kv-btn";
      cancelBtn.style.minWidth = "88px";
      cancelBtn.textContent = this.store.t("cancel");
      cancelBtn.addEventListener("click", () => this.store.setModal(null));

      const delBtn = document.createElement("button");
      delBtn.className = "kv-btn kv-btn-danger";
      delBtn.style.minWidth = "92px";
      delBtn.textContent = this.store.t("delete");
      delBtn.addEventListener("click", () => {
        const wasSelected = this.store.library.selectedPlaylist === modal.playlistIndex;
        void api.deletePlaylist(modal.playlistIndex).then((ok) => {
          if (ok && wasSelected && this.store.centerTab === "chosen") {
            this.store.setCenterTab("playlists");
          }
        });
        this.store.chosenSelected.clear();
        this.store.chosenAnchor = null;
        this.store.setModal(null);
      });

      right.append(cancelBtn, delBtn);
      footer.appendChild(right);
      body.append(msg, sub, footer);
    }

    dialog.append(header, body);
    scrim.appendChild(dialog);
    document.body.appendChild(scrim);
    this.scrim = scrim;
  }

  refreshChecklist(): void {
    if (this.renderedModal?.type === "pickPlaylist") {
      this.renderChecklist(this.renderedModal.tracks);
    }
  }

  private renderChecklist(tracks: number[]): void {
    if (!this.listEl) return;
    const playlists = this.store.library.playlists;
    const frag = document.createDocumentFragment();
    if (playlists.length === 0) {
      const hint = document.createElement("div");
      hint.className = "kv-empty-hint";
      hint.textContent = this.store.t("no_playlists");
      frag.appendChild(hint);
    } else {
      for (const p of playlists) {
        frag.appendChild(
          buildCheckRow(p.name, p.entries.length, this.store.playlistMembership(p.index, tracks), () => {
            void api.toggleTracksInPlaylist(p.index, tracks);
          })
        );
      }
    }
    this.listEl.innerHTML = "";
    this.listEl.appendChild(frag);
  }

  private destroy(): void {
    this.scrim?.remove();
    this.scrim = null;
    this.listEl = null;
    this.renderedModal = null;
  }
}
