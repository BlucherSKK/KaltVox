// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { coverUrl } from "./api";
import { coverColor } from "./format";
import { iconSvg } from "./icons";

export interface CoverMountOptions {
  trackIdx: number;
  coverGen: number;
  rev: number;
  fallbackKey: string;
  iconSize?: number;
  blurPx?: number;
  onLoad?: (img: HTMLImageElement) => void;
}

function coverFx(blurPx: number | undefined): HTMLDivElement {
  const blur = Math.min(8, Math.max(0, blurPx ?? 0));
  const fx = document.createElement("div");
  fx.className = "neo-cover-fx";
  if (blur > 0.01) {
    fx.style.filter = `blur(${blur}px)`;
    fx.style.transform = "scale(1.08)";
  }
  return fx;
}

export function mountTrackCover(container: HTMLElement, opts: CoverMountOptions): HTMLImageElement {
  container.classList.add("neo-cover-box");
  container.style.background = `linear-gradient(135deg, ${coverColor(opts.fallbackKey)} 0%, #171717 100%)`;

  const fx = coverFx(opts.blurPx);

  const fallback = document.createElement("div");
  fallback.className = "neo-cover-fallback";
  fallback.innerHTML = iconSvg("musicNote", "rgba(255,255,255,0.52)", opts.iconSize ?? 18);

  const img = document.createElement("img");
  img.dataset.coverTrack = String(opts.trackIdx);
  img.alt = "";
  img.className = "neo-fade-in-img neo-cover-img";
  img.addEventListener("load", () => {
    img.classList.add("is-loaded");
    fallback.classList.add("is-hidden");
    opts.onLoad?.(img);
  });
  img.addEventListener("error", () => {
    img.classList.remove("is-loaded");
    fallback.classList.remove("is-hidden");
  });
  img.src = coverUrl(opts.trackIdx, opts.coverGen, opts.rev);
  if (img.complete && img.naturalWidth > 0) {
    img.classList.add("is-loaded");
    fallback.classList.add("is-hidden");
    opts.onLoad?.(img);
  }

  fx.append(fallback, img);
  container.innerHTML = "";
  container.appendChild(fx);
  return img;
}

export function mountCollage(
  container: HTMLElement,
  trackIndices: number[],
  coverGen: number,
  revOf: (trackIdx: number) => number,
  fallbackKey: string,
  iconSize = 24,
  onFirstLoad?: (img: HTMLImageElement) => void,
  blurPx = 0
): void {
  const first4 = trackIndices.slice(0, 4);
  container.innerHTML = "";
  if (first4.length >= 4) {
    const grid = document.createElement("div");
    grid.className = "neo-collage-mini";
    first4.forEach((tIdx, i) => {
      const cell = document.createElement("div");
      cell.className = "neo-collage-cell";
      mountTrackCover(cell, {
        trackIdx: tIdx,
        coverGen,
        rev: revOf(tIdx),
        fallbackKey: `${fallbackKey}:${i}`,
        iconSize: Math.max(12, Math.round(iconSize * 0.5)),
        onLoad: i === 0 ? onFirstLoad : undefined,
      });
      grid.appendChild(cell);
    });
    container.classList.add("neo-cover-box");
    const fx = coverFx(blurPx);
    fx.appendChild(grid);
    container.appendChild(fx);
  } else if (first4.length > 0) {
    mountTrackCover(container, {
      trackIdx: first4[0],
      coverGen,
      rev: revOf(first4[0]),
      fallbackKey,
      iconSize,
      blurPx,
      onLoad: onFirstLoad,
    });
  } else {
    container.classList.add("neo-cover-box");
    container.style.background = `linear-gradient(135deg, ${coverColor(fallbackKey)} 0%, #171717 100%)`;
    const fallback = document.createElement("div");
    fallback.className = "neo-cover-fallback";
    fallback.innerHTML = iconSvg("musicNote", "rgba(255,255,255,0.52)", iconSize);
    const fx = coverFx(blurPx);
    fx.appendChild(fallback);
    container.appendChild(fx);
  }
}
