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
  | "right";

export function iconSvg(name: IconName, color = "currentColor", size = 14): string {
  const body = (() => {
    switch (name) {
      case "min":
        return `<line x1="2" y1="8" x2="14" y2="8" stroke="${color}" stroke-width="1.7"/>`;
      case "max":
        return `<rect x="2.5" y="2.5" width="11" height="11" fill="none" stroke="${color}" stroke-width="1.6"/>`;
      case "close":
        return `<line x1="2.5" y1="2.5" x2="13.5" y2="13.5" stroke="${color}" stroke-width="1.7"/><line x1="13.5" y1="2.5" x2="2.5" y2="13.5" stroke="${color}" stroke-width="1.7"/>`;
      case "gear": {
        const teeth: string[] = [];
        for (let i = 0; i < 8; i++) {
          const a = (i * Math.PI) / 4;
          const x1 = (8 + Math.cos(a) * 4.2).toFixed(2);
          const y1 = (8 + Math.sin(a) * 4.2).toFixed(2);
          const x2 = (8 + Math.cos(a) * 6.8).toFixed(2);
          const y2 = (8 + Math.sin(a) * 6.8).toFixed(2);
          teeth.push(`<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${color}" stroke-width="1.9"/>`);
        }
        return `<circle cx="8" cy="8" r="3.4" fill="none" stroke="${color}" stroke-width="1.6"/>${teeth.join("")}`;
      }
      case "play":
        return `<polygon points="3,2 3,14 14,8" fill="${color}"/>`;
      case "pause":
        return `<rect x="3" y="2" width="3.8" height="12" fill="${color}"/><rect x="9.2" y="2" width="3.8" height="12" fill="${color}"/>`;
      case "prev":
        return `<rect x="2" y="2" width="2.5" height="12" fill="${color}"/><polygon points="14,2 14,14 5.5,8" fill="${color}"/>`;
      case "next":
        return `<rect x="11.5" y="2" width="2.5" height="12" fill="${color}"/><polygon points="2,2 2,14 10.5,8" fill="${color}"/>`;
      case "plus":
        return `<line x1="2" y1="8" x2="14" y2="8" stroke="${color}" stroke-width="1.8"/><line x1="8" y1="2" x2="8" y2="14" stroke="${color}" stroke-width="1.8"/>`;
      case "pencil":
        return `<polygon points="3.5,10.5 11.5,2.5 14,5 6,13" fill="${color}"/><polygon points="2,14 3.2,10.8 5.2,12.8" fill="${color}"/>`;
      case "more":
        return `<circle cx="3.5" cy="8" r="1.4" fill="${color}"/><circle cx="8" cy="8" r="1.4" fill="${color}"/><circle cx="12.5" cy="8" r="1.4" fill="${color}"/>`;
      case "down":
        return `<polygon points="3,5 13,5 8,12" fill="${color}"/>`;
      case "right":
        return `<polygon points="5,3 5,13 12,8" fill="${color}"/>`;
    }
  })();
  return `<svg viewBox="0 0 16 16" width="${size}" height="${size}" aria-hidden="true" style="display:block;flex-shrink:0">${body}</svg>`;
}
