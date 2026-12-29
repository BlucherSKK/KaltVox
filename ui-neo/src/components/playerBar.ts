// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { api, coverUrl } from "../api";
import { authorLine, clock, coverColor } from "../format";
import { iconSvg } from "../icons";
import type { NeoStore } from "../state";

export class PlayerBarComponent {
  readonly element: HTMLElement;
  private readonly store: NeoStore;
  private readonly artEl: HTMLDivElement;
  private readonly imgEl: HTMLImageElement;
  private readonly fallbackEl: HTMLDivElement;
  private readonly titleEl: HTMLDivElement;
  private readonly artistEl: HTMLDivElement;
  private readonly addBtn: HTMLButtonElement;
  private readonly prevBtn: HTMLButtonElement;
  private readonly playBtn: HTMLButtonElement;
  private readonly nextBtn: HTMLButtonElement;
  private readonly posEl: HTMLDivElement;
  private readonly durEl: HTMLDivElement;
  private readonly seekSlider: HTMLDivElement;
  private readonly seekFill: HTMLDivElement;
  private readonly seekKnob: HTMLDivElement;
  private readonly vizBtn: HTMLButtonElement;
  private readonly panelBtn: HTMLButtonElement;
  private readonly muteBtn: HTMLButtonElement;
  private readonly volSlider: HTMLDivElement;
  private readonly volFill: HTMLDivElement;
  private readonly volKnob: HTMLDivElement;

  private draggingSeek = false;
  private draggingVol = false;
  private seekPreviewFrac = 0;
  private volPreview = 0.8;
  private lastNonZeroVol = 0.8;
  private lastPlaying: boolean | null = null;
  private lastVolIcon = "";
  private currentTrackIdx: number | null = null;
  private currentCoverGen = -1;
  private currentRev = -1;

  constructor(store: NeoStore) {
    this.store = store;

    this.element = document.createElement("footer");
    this.element.className = "neo-player-bar";

    // Left: current track
    const left = document.createElement("div");
    left.className = "neo-pb-left";

    this.artEl = document.createElement("div");
    this.artEl.className = "neo-pb-art";
    this.imgEl = document.createElement("img");
    this.imgEl.className = "neo-fade-in-img";
    this.imgEl.alt = "";
    this.imgEl.style.display = "none";
    this.fallbackEl = document.createElement("div");
    this.fallbackEl.innerHTML = iconSvg("musicNote", "#727272", 20);
    this.imgEl.addEventListener("load", () => {
      this.imgEl.style.display = "block";
      this.imgEl.classList.add("is-loaded");
      this.fallbackEl.style.display = "none";
    });
    this.imgEl.addEventListener("error", () => {
      this.imgEl.style.display = "none";
      this.imgEl.classList.remove("is-loaded");
      this.fallbackEl.style.display = "flex";
    });
    this.artEl.append(this.imgEl, this.fallbackEl);
    this.artEl.addEventListener("click", () => {
      if (!this.store.rightPanelOpen) this.store.toggleRightPanel();
    });

    const meta = document.createElement("div");
    meta.className = "neo-pb-meta";
    this.titleEl = document.createElement("div");
    this.titleEl.className = "neo-pb-title";
    this.artistEl = document.createElement("div");
    this.artistEl.className = "neo-pb-artist";
    meta.append(this.titleEl, this.artistEl);

    this.addBtn = document.createElement("button");
    this.addBtn.type = "button";
    this.addBtn.className = "neo-icon-btn";
    this.addBtn.innerHTML = iconSvg("plus", "currentColor", 16);
    this.addBtn.addEventListener("click", () => {
      const idx = this.store.playback.playingIndex;
      const track = idx !== null ? this.store.trackAt(idx) : undefined;
      if (!track || idx === null) return;
      this.store.setModal({ type: "pickPlaylist", tracks: [idx], title: track.title });
    });

    left.append(this.artEl, meta, this.addBtn);

    // Center: transport & seek bar
    const center = document.createElement("div");
    center.className = "neo-pb-center";

    const controls = document.createElement("div");
    controls.className = "neo-pb-controls";

    this.prevBtn = document.createElement("button");
    this.prevBtn.type = "button";
    this.prevBtn.className = "neo-icon-btn";
    this.prevBtn.innerHTML = iconSvg("prev", "currentColor", 16);
    this.prevBtn.addEventListener("click", () => void api.prevTrack());

    this.playBtn = document.createElement("button");
    this.playBtn.type = "button";
    this.playBtn.className = "neo-pb-play";
    this.playBtn.addEventListener("click", () => void api.togglePlay());

    this.nextBtn = document.createElement("button");
    this.nextBtn.type = "button";
    this.nextBtn.className = "neo-icon-btn";
    this.nextBtn.innerHTML = iconSvg("next", "currentColor", 16);
    this.nextBtn.addEventListener("click", () => void api.nextTrack());

    controls.append(this.prevBtn, this.playBtn, this.nextBtn);

    const seekRow = document.createElement("div");
    seekRow.className = "neo-pb-seek";
    this.posEl = document.createElement("div");
    this.posEl.className = "neo-pb-time is-left";
    const seek = makeSlider();
    this.seekSlider = seek.el;
    this.seekFill = seek.fill;
    this.seekKnob = seek.knob;
    this.durEl = document.createElement("div");
    this.durEl.className = "neo-pb-time is-right";
    seekRow.append(this.posEl, this.seekSlider, this.durEl);

    center.append(controls, seekRow);

    // Right: panel toggles & volume
    const right = document.createElement("div");
    right.className = "neo-pb-right";

    this.panelBtn = document.createElement("button");
    this.panelBtn.type = "button";
    this.panelBtn.className = "neo-icon-btn";
    this.panelBtn.innerHTML = iconSvg("nowPlaying", "currentColor", 17);
    this.panelBtn.addEventListener("click", () => this.store.toggleRightPanel());

    this.vizBtn = document.createElement("button");
    this.vizBtn.type = "button";
    this.vizBtn.className = "neo-icon-btn";
    this.vizBtn.innerHTML = iconSvg("visualizer", "currentColor", 16);
    this.vizBtn.addEventListener("click", () => {
      if (this.store.route.kind === "signal") {
        this.store.navigate({ kind: "library" });
      } else {
        this.store.navigate({ kind: "signal" });
      }
    });

    const volWrap = document.createElement("div");
    volWrap.className = "neo-vol-wrap";

    this.muteBtn = document.createElement("button");
    this.muteBtn.type = "button";
    this.muteBtn.className = "neo-icon-btn";
    this.muteBtn.addEventListener("click", () => this.toggleMute());

    const vol = makeSlider();
    this.volSlider = vol.el;
    this.volFill = vol.fill;
    this.volKnob = vol.knob;
    volWrap.append(this.muteBtn, this.volSlider);

    right.append(this.panelBtn, this.vizBtn, volWrap);

    this.element.append(left, center, right);

    bindSlider(
      this.seekSlider,
      (frac) => {
        this.draggingSeek = true;
        this.seekPreviewFrac = frac;
        this.setSliderVisual(this.seekFill, this.seekKnob, frac);
        void api.seekFrac(frac);
      },
      () => {
        this.draggingSeek = false;
      }
    );

    bindSlider(
      this.volSlider,
      (frac) => {
        this.draggingVol = true;
        this.volPreview = frac;
        if (frac > 0.01) this.lastNonZeroVol = frac;
        this.setSliderVisual(this.volFill, this.volKnob, frac);
        this.updateVolIcon(frac);
        void api.previewVolume(frac);
      },
      () => {
        this.draggingVol = false;
        void api.commitVolume();
      }
    );

    this.render(true);
  }

  render(forceCover = false): void {
    const p = this.store.playback;
    const idx = p.playingIndex;
    const track = idx !== null ? this.store.trackAt(idx) : undefined;

    this.titleEl.textContent = track ? track.title : this.store.t("nothing_playing");
    this.artistEl.textContent = track
      ? authorLine(track.artist, this.store.t("unknown_artist"))
      : "";
    this.addBtn.disabled = !track;
    this.addBtn.title = this.store.t("ctx_add_to_playlist");
    const inAnyPlaylist =
      idx !== null && this.store.library.playlists.some((pl) => pl.entries.includes(idx));
    this.addBtn.classList.toggle("is-active", inAnyPlaylist);
    this.prevBtn.title = this.store.t("tray_prev");
    this.playBtn.title = this.store.t("tray_play_pause");
    this.nextBtn.title = this.store.t("tray_next");
    this.panelBtn.title = this.store.t("panel_now_playing");
    this.panelBtn.classList.toggle("is-active", this.store.rightPanelOpen);
    this.vizBtn.title = this.store.t("tab_visualizer");
    this.vizBtn.classList.toggle("is-active", this.store.route.kind === "signal");
    this.muteBtn.title = this.store.t("volume_short");

    if (this.lastPlaying !== p.playing) {
      this.lastPlaying = p.playing;
      this.playBtn.innerHTML = iconSvg(p.playing ? "pause" : "play", "#000000", 16);
    }

    const dur = p.durationSecs > 0 ? p.durationSecs : 0;
    const pos = this.draggingSeek ? this.seekPreviewFrac * dur : p.positionSecs;
    const frac = dur > 0 ? Math.min(1, Math.max(0, pos / dur)) : 0;
    this.posEl.textContent = clock(pos);
    this.durEl.textContent = clock(dur);
    if (!this.draggingSeek) {
      this.setSliderVisual(this.seekFill, this.seekKnob, frac);
    }

    const vol = this.draggingVol ? this.volPreview : p.volume;
    if (!this.draggingVol) {
      if (vol > 0.01) this.lastNonZeroVol = vol;
      this.setSliderVisual(this.volFill, this.volKnob, Math.min(1, Math.max(0, vol)));
      this.updateVolIcon(vol);
    }

    const coverGen = this.store.library.coverGeneration;
    const rev = idx !== null ? this.store.coverRev(idx) : 0;
    if (!track) {
      this.artEl.style.background = "";
    }
    if (
      !forceCover &&
      idx === this.currentTrackIdx &&
      coverGen === this.currentCoverGen &&
      rev === this.currentRev
    ) {
      return;
    }
    this.currentTrackIdx = idx;
    this.currentCoverGen = coverGen;
    this.currentRev = rev;

    if (track && idx !== null) {
      this.artEl.style.background = coverColor(track.path);
      const nextSrc = coverUrl(idx, coverGen, rev);
      if (this.imgEl.src !== nextSrc) {
        this.imgEl.classList.remove("is-loaded");
        this.imgEl.style.display = "none";
        this.fallbackEl.style.display = "flex";
        this.imgEl.src = nextSrc;
      } else if (this.imgEl.complete && this.imgEl.naturalWidth > 0) {
        this.imgEl.style.display = "block";
        this.imgEl.classList.add("is-loaded");
        this.fallbackEl.style.display = "none";
      }
    } else {
      this.artEl.style.background = "";
      this.imgEl.removeAttribute("src");
      this.imgEl.style.display = "none";
      this.imgEl.classList.remove("is-loaded");
      this.fallbackEl.style.display = "flex";
    }
  }

  toggleMute(): void {
    const cur = this.store.playback.volume;
    if (cur > 0.01) {
      this.lastNonZeroVol = cur;
      void api.previewVolume(0);
    } else {
      void api.previewVolume(this.lastNonZeroVol > 0.05 ? this.lastNonZeroVol : 0.7);
    }
    void api.commitVolume();
  }

  refreshCovers(updatedIndices: Set<number>): void {
    if (this.currentTrackIdx === null) return;
    if (!updatedIndices.has(this.currentTrackIdx) && this.imgEl.style.display === "block") return;
    this.render(true);
  }

  private updateVolIcon(vol: number): void {
    const key = vol <= 0.01 ? "volMute" : vol < 0.45 ? "volLow" : "volHigh";
    if (key === this.lastVolIcon) return;
    this.lastVolIcon = key;
    this.muteBtn.innerHTML = iconSvg(key, "currentColor", 16);
  }

  private setSliderVisual(fill: HTMLDivElement, knob: HTMLDivElement, frac: number): void {
    const pct = `${(Math.min(1, Math.max(0, frac)) * 100).toFixed(2)}%`;
    fill.style.width = pct;
    knob.style.left = pct;
  }
}

function makeSlider(): { el: HTMLDivElement; fill: HTMLDivElement; knob: HTMLDivElement } {
  const el = document.createElement("div");
  el.className = "neo-slider";
  const track = document.createElement("div");
  track.className = "neo-slider-track";
  const fill = document.createElement("div");
  fill.className = "neo-slider-fill";
  const knob = document.createElement("div");
  knob.className = "neo-slider-knob";
  track.append(fill, knob);
  el.appendChild(track);
  return { el, fill, knob };
}

function bindSlider(
  el: HTMLDivElement,
  onChange: (frac: number) => void,
  onEnd: () => void
): void {
  const fracFrom = (ev: PointerEvent) => {
    const rect = el.getBoundingClientRect();
    return Math.min(1, Math.max(0, (ev.clientX - rect.left) / Math.max(1, rect.width)));
  };
  el.addEventListener("pointerdown", (ev) => {
    if (ev.button !== 0) return;
    ev.preventDefault();
    el.setPointerCapture(ev.pointerId);
    el.classList.add("is-dragging");
    onChange(fracFrom(ev));
  });
  el.addEventListener("pointermove", (ev) => {
    if (!el.hasPointerCapture(ev.pointerId)) return;
    onChange(fracFrom(ev));
  });
  const end = (ev: PointerEvent) => {
    if (!el.hasPointerCapture(ev.pointerId)) return;
    el.releasePointerCapture(ev.pointerId);
    el.classList.remove("is-dragging");
    onEnd();
  };
  el.addEventListener("pointerup", end);
  el.addEventListener("pointercancel", end);
}
