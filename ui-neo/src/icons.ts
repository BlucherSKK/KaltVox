// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export type IconName =
  | "gear"
  | "min"
  | "max"
  | "close"
  | "prev"
  | "play"
  | "pause"
  | "next"
  | "plus"
  | "pencil"
  | "more"
  | "down"
  | "right"
  | "back"
  | "forward"
  | "home"
  | "search"
  | "library"
  | "musicNote"
  | "volHigh"
  | "volLow"
  | "volMute"
  | "visualizer"
  | "nowPlaying"
  | "grid"
  | "list"
  | "clock"
  | "trash"
  | "edit"
  | "check"
  | "panelLeft"
  | "panelRight";

export function iconSvg(name: IconName, color = "currentColor", size = 16): string {
  const body = (() => {
    switch (name) {
      case "min":
        return `<line x1="3" y1="8" x2="13" y2="8" stroke="${color}" stroke-width="1.5" stroke-linecap="round"/>`;
      case "max":
        return `<rect x="3" y="3" width="10" height="10" rx="1.5" fill="none" stroke="${color}" stroke-width="1.4"/>`;
      case "close":
        return `<line x1="3.5" y1="3.5" x2="12.5" y2="12.5" stroke="${color}" stroke-width="1.5" stroke-linecap="round"/><line x1="12.5" y1="3.5" x2="3.5" y2="12.5" stroke="${color}" stroke-width="1.5" stroke-linecap="round"/>`;
      case "gear":
        return `<circle cx="8" cy="8" r="2.2" fill="none" stroke="${color}" stroke-width="1.4"/><path d="M8 1.8v1.6M8 12.6v1.6M1.8 8h1.6M12.6 8h1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1" stroke="${color}" stroke-width="1.5" stroke-linecap="round"/><circle cx="8" cy="8" r="4.6" fill="none" stroke="${color}" stroke-width="1.1" stroke-dasharray="1.8 1.8"/>`;
      case "play":
        return `<path d="M4.2 2.6a.6.6 0 0 1 .9-.52l8.6 5.4a.6.6 0 0 1 0 1.04l-8.6 5.4a.6.6 0 0 1-.9-.52V2.6z" fill="${color}"/>`;
      case "pause":
        return `<rect x="3.5" y="2.5" width="3.2" height="11" rx="1" fill="${color}"/><rect x="9.3" y="2.5" width="3.2" height="11" rx="1" fill="${color}"/>`;
      case "prev":
        return `<rect x="2.6" y="2.8" width="1.8" height="10.4" rx=".8" fill="${color}"/><path d="M13.2 3.2a.5.5 0 0 0-.77-.42L5.5 7.58a.5.5 0 0 0 0 .84l6.93 4.8a.5.5 0 0 0 .77-.42V3.2z" fill="${color}"/>`;
      case "next":
        return `<rect x="11.6" y="2.8" width="1.8" height="10.4" rx=".8" fill="${color}"/><path d="M2.8 3.2a.5.5 0 0 1 .77-.42l6.93 4.8a.5.5 0 0 1 0 .84l-6.93 4.8a.5.5 0 0 1-.77-.42V3.2z" fill="${color}"/>`;
      case "plus":
        return `<line x1="8" y1="2.5" x2="8" y2="13.5" stroke="${color}" stroke-width="1.6" stroke-linecap="round"/><line x1="2.5" y1="8" x2="13.5" y2="8" stroke="${color}" stroke-width="1.6" stroke-linecap="round"/>`;
      case "pencil":
      case "edit":
        return `<path d="M11.3 2.3a1.2 1.2 0 0 1 1.7 0l.7.7a1.2 1.2 0 0 1 0 1.7L6.2 12.2l-3.4.9.9-3.4 7.6-7.4z" fill="none" stroke="${color}" stroke-width="1.35" stroke-linejoin="round"/>`;
      case "more":
        return `<circle cx="3.2" cy="8" r="1.3" fill="${color}"/><circle cx="8" cy="8" r="1.3" fill="${color}"/><circle cx="12.8" cy="8" r="1.3" fill="${color}"/>`;
      case "down":
        return `<path d="M3.5 5.8L8 10.3l4.5-4.5" fill="none" stroke="${color}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>`;
      case "right":
        return `<path d="M5.8 3.5L10.3 8l-4.5 4.5" fill="none" stroke="${color}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>`;
      case "back":
        return `<path d="M10.2 3L5.2 8l5 5" fill="none" stroke="${color}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>`;
      case "forward":
        return `<path d="M5.8 3l5 5-5 5" fill="none" stroke="${color}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>`;
      case "home":
        return `<path d="M2.5 7.4L8 2.6l5.5 4.8v5.5a.9.9 0 0 1-.9.9H9.8V9.9a.6.6 0 0 0-.6-.6H6.8a.6.6 0 0 0-.6.6v3.9H3.4a.9.9 0 0 1-.9-.9V7.4z" fill="none" stroke="${color}" stroke-width="1.4" stroke-linejoin="round"/>`;
      case "search":
        return `<circle cx="7" cy="7" r="4.5" fill="none" stroke="${color}" stroke-width="1.5"/><line x1="10.4" y1="10.4" x2="13.8" y2="13.8" stroke="${color}" stroke-width="1.6" stroke-linecap="round"/>`;
      case "library":
        return `<line x1="3" y1="2.8" x2="3" y2="13.2" stroke="${color}" stroke-width="1.6" stroke-linecap="round"/><line x1="6.8" y1="2.8" x2="6.8" y2="13.2" stroke="${color}" stroke-width="1.6" stroke-linecap="round"/><path d="M10.2 3.2l3.1 9.6" stroke="${color}" stroke-width="1.6" stroke-linecap="round"/>`;
      case "musicNote":
        return `<path d="M6.5 11.8V4.2l6.2-1.4v7.6" fill="none" stroke="${color}" stroke-width="1.35" stroke-linejoin="round"/><circle cx="4.8" cy="11.8" r="1.7" fill="${color}"/><circle cx="11" cy="10.4" r="1.7" fill="${color}"/>`;
      case "volHigh":
        return `<path d="M2.5 6.2h2.6L8.6 3.2v9.6L5.1 9.8H2.5a.5.5 0 0 1-.5-.5V6.7a.5.5 0 0 1 .5-.5z" fill="${color}"/><path d="M10.8 5.6a3.4 3.4 0 0 1 0 4.8M12.6 3.6a6 6 0 0 1 0 8.8" fill="none" stroke="${color}" stroke-width="1.35" stroke-linecap="round"/>`;
      case "volLow":
        return `<path d="M2.5 6.2h2.6L8.6 3.2v9.6L5.1 9.8H2.5a.5.5 0 0 1-.5-.5V6.7a.5.5 0 0 1 .5-.5z" fill="${color}"/><path d="M10.9 5.6a3.4 3.4 0 0 1 0 4.8" fill="none" stroke="${color}" stroke-width="1.35" stroke-linecap="round"/>`;
      case "volMute":
        return `<path d="M2.5 6.2h2.6L8.6 3.2v9.6L5.1 9.8H2.5a.5.5 0 0 1-.5-.5V6.7a.5.5 0 0 1 .5-.5z" fill="${color}"/><line x1="10.8" y1="5.8" x2="14.2" y2="10.2" stroke="${color}" stroke-width="1.4" stroke-linecap="round"/><line x1="14.2" y1="5.8" x2="10.8" y2="10.2" stroke="${color}" stroke-width="1.4" stroke-linecap="round"/>`;
      case "visualizer":
        return `<line x1="2.8" y1="9.5" x2="2.8" y2="13" stroke="${color}" stroke-width="1.7" stroke-linecap="round"/><line x1="6.2" y1="5" x2="6.2" y2="13" stroke="${color}" stroke-width="1.7" stroke-linecap="round"/><line x1="9.6" y1="2.8" x2="9.6" y2="13" stroke="${color}" stroke-width="1.7" stroke-linecap="round"/><line x1="13" y1="7" x2="13" y2="13" stroke="${color}" stroke-width="1.7" stroke-linecap="round"/>`;
      case "nowPlaying":
        return `<rect x="2.2" y="2.6" width="11.6" height="10.8" rx="1.6" fill="none" stroke="${color}" stroke-width="1.35"/><path d="M6.4 5.7l4 2.3-4 2.3V5.7z" fill="${color}"/>`;
      case "grid":
        return `<rect x="2.2" y="2.2" width="4.8" height="4.8" rx="1" fill="${color}"/><rect x="9" y="2.2" width="4.8" height="4.8" rx="1" fill="${color}"/><rect x="2.2" y="9" width="4.8" height="4.8" rx="1" fill="${color}"/><rect x="9" y="9" width="4.8" height="4.8" rx="1" fill="${color}"/>`;
      case "list":
        return `<line x1="2.5" y1="4" x2="13.5" y2="4" stroke="${color}" stroke-width="1.5" stroke-linecap="round"/><line x1="2.5" y1="8" x2="13.5" y2="8" stroke="${color}" stroke-width="1.5" stroke-linecap="round"/><line x1="2.5" y1="12" x2="13.5" y2="12" stroke="${color}" stroke-width="1.5" stroke-linecap="round"/>`;
      case "clock":
        return `<circle cx="8" cy="8" r="5.6" fill="none" stroke="${color}" stroke-width="1.35"/><path d="M8 4.8V8l2.2 1.6" fill="none" stroke="${color}" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>`;
      case "trash":
        return `<path d="M3 4.5h10M6.2 4.5V3a.8.8 0 0 1 .8-.8h2a.8.8 0 0 1 .8.8v1.5M4.5 4.5l.6 8.3a1 1 0 0 0 1 .9h3.8a1 1 0 0 0 1-.9l.6-8.3" fill="none" stroke="${color}" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>`;
      case "check":
        return `<path d="M3 8.2l3.2 3.2L13 4.6" fill="none" stroke="${color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>`;
      case "panelLeft":
        return `<rect x="2" y="2.6" width="12" height="10.8" rx="1.6" fill="none" stroke="${color}" stroke-width="1.35"/><line x1="6" y1="2.8" x2="6" y2="13.2" stroke="${color}" stroke-width="1.35"/>`;
      case "panelRight":
        return `<rect x="2" y="2.6" width="12" height="10.8" rx="1.6" fill="none" stroke="${color}" stroke-width="1.35"/><line x1="10" y1="2.8" x2="10" y2="13.2" stroke="${color}" stroke-width="1.35"/>`;
    }
  })();
  return `<svg viewBox="0 0 16 16" width="${size}" height="${size}" aria-hidden="true" style="display:block;flex-shrink:0">${body}</svg>`;
}
