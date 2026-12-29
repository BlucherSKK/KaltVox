// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api } from "../api";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";
import type { ModalState } from "../types";
import { buildCheckRow } from "./contextMenu";

export class PlaylistModalsComponent {
  private readonly store: NeoStore;
  private scrim: HTMLDivElement | null = null;
  private renderedModal: ModalState | null = null;
  private listEl: HTMLDivElement | null = null;

  constructor(store: NeoStore) {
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
    scrim.className = "neo-scrim";
    scrim.addEventListener("mousedown", (ev) => {
      if (ev.target === scrim) this.store.setModal(null);
    });

    const dialog = document.createElement("div");
    dialog.className = "neo-dialog";

    const header = document.createElement("div");
    header.className = "neo-dialog-header";
    const titleSpan = document.createElement("span");
    titleSpan.textContent =
      modal.type === "pickPlaylist"
        ? this.store.t("modal_add_to_playlist_title")
        : this.store.t("modal_delete_playlist_title");
    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "neo-icon-btn";
    closeBtn.innerHTML = iconSvg("close", "currentColor", 16);
    closeBtn.addEventListener("click", () => this.store.setModal(null));
    header.append(titleSpan, closeBtn);

    const body = document.createElement("div");
    body.className = "neo-dialog-body";

    if (modal.type === "pickPlaylist") {
      dialog.style.width = "min(400px, calc(100vw - 32px))";
      const sub = document.createElement("div");
      sub.className = "neo-field-hint";
      sub.style.marginBottom = "10px";
      sub.textContent = modal.title;

      const list = document.createElement("div");
      list.className = "neo-scroll";
      list.style.maxHeight = "280px";
      list.style.minHeight = "68px";
      this.listEl = list;
      this.renderChecklist(modal.tracks);

      const footer = document.createElement("div");
      footer.className = "neo-dialog-footer";
      const right = document.createElement("div");
      right.className = "neo-dialog-footer-right";
      const doneBtn = document.createElement("button");
      doneBtn.type = "button";
      doneBtn.className = "neo-btn neo-btn-primary";
      doneBtn.textContent = this.store.t("done");
      doneBtn.addEventListener("click", () => this.store.setModal(null));
      right.appendChild(doneBtn);
      footer.appendChild(right);

      body.append(sub, list, footer);
    } else {
      dialog.style.width = "min(420px, calc(100vw - 32px))";
      const msg = document.createElement("div");
      msg.style.fontSize = "15px";
      msg.style.fontWeight = "600";
      msg.style.color = "var(--neo-text)";
      msg.style.marginBottom = "6px";
      msg.textContent = this.store.t("modal_delete_playlist_confirm", { name: modal.playlistName });

      const sub = document.createElement("div");
      sub.className = "neo-field-hint";
      sub.style.marginBottom = "16px";
      sub.textContent = this.store.t("modal_delete_playlist_hint");

      const footer = document.createElement("div");
      footer.className = "neo-dialog-footer";
      const right = document.createElement("div");
      right.className = "neo-dialog-footer-right";

      const cancelBtn = document.createElement("button");
      cancelBtn.type = "button";
      cancelBtn.className = "neo-btn neo-btn-ghost";
      cancelBtn.textContent = this.store.t("cancel");
      cancelBtn.addEventListener("click", () => this.store.setModal(null));

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "neo-btn neo-btn-danger";
      delBtn.textContent = this.store.t("delete");
      delBtn.addEventListener("click", () => {
        const wasSelected = this.store.library.selectedPlaylist === modal.playlistIndex;
        void api.deletePlaylist(modal.playlistIndex).then((ok) => {
          if (ok && wasSelected && this.store.route.kind === "playlist") {
            this.store.navigate({ kind: "playlists" });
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
      hint.className = "neo-empty-inline";
      hint.style.padding = "12px 4px";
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
