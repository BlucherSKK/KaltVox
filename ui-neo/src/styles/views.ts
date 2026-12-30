// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const VIEWS_CSS = `
.neo-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  position: relative;
}
.neo-vspacer {
  position: relative;
  width: 100%;
}
.neo-vrow {
  position: absolute;
  left: 0;
  right: 0;
}

/* Hero header */
.neo-hero {
  display: flex;
  align-items: flex-end;
  gap: 20px;
  padding: 20px 24px 12px 24px;
  flex-shrink: 0;
}
.neo-hero-art {
  width: 152px;
  height: 152px;
  border-radius: 6px;
  background: #242424;
  overflow: hidden;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 12px 36px rgba(0, 0, 0, 0.55);
}
.neo-hero-art.is-library {
  background: linear-gradient(135deg, var(--neo-accent) 0%, var(--neo-accent-dark) 100%);
  color: var(--neo-accent-ink);
}
.neo-hero-art img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-hero-meta {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-bottom: 4px;
}
.neo-hero-eyebrow {
  font-size: 12px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  color: rgba(255, 255, 255, 0.85);
}
.neo-hero-title {
  font-size: clamp(28px, 3.8vw, 52px);
  font-weight: 800;
  letter-spacing: -0.03em;
  line-height: 1.06;
  color: var(--neo-text);
  overflow: hidden;
  text-overflow: ellipsis;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}
.neo-hero-sub {
  font-size: 13px;
  color: rgba(255, 255, 255, 0.78);
  margin-top: 2px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* Action bar */
.neo-action-bar {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 8px 24px 14px 24px;
  flex-shrink: 0;
}
.neo-play-fab {
  width: 52px;
  height: 52px;
  border-radius: 50%;
  border: none;
  background: var(--neo-accent);
  color: var(--neo-accent-ink);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  flex-shrink: 0;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
  transition: transform 180ms var(--neo-ease-spring), background 140ms ease, box-shadow 180ms ease;
}
.neo-play-fab:hover {
  transform: scale(1.06);
  background: var(--neo-accent-hover);
  box-shadow: 0 12px 28px rgba(var(--neo-accent-rgb), 0.3);
}
.neo-play-fab:active {
  transform: scale(0.94);
}
.neo-action-spacer {
  flex: 1 1 auto;
}
.neo-mode-toggle {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  background: rgba(255, 255, 255, 0.06);
  border-radius: var(--neo-radius-pill);
  padding: 3px;
}
.neo-mode-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 26px;
  border: none;
  border-radius: var(--neo-radius-pill);
  background: transparent;
  color: var(--neo-text-sec);
  cursor: pointer;
  transition: background 150ms ease, color 150ms ease;
}
.neo-mode-btn:hover { color: var(--neo-text); }
.neo-mode-btn.is-active {
  background: rgba(255, 255, 255, 0.18);
  color: var(--neo-text);
}

/* Section / Artist / Album headers */
.neo-disclosure {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 100%;
  margin: 0 16px;
  padding: 0 8px;
  border-radius: var(--neo-radius-sm);
  cursor: pointer;
  transition: background 130ms ease;
  overflow: hidden;
}
.neo-disclosure:hover {
  background: rgba(255, 255, 255, 0.06);
}
.neo-disclosure-chevron {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: var(--neo-text-sec);
  transition: transform 180ms var(--neo-ease-out);
  flex-shrink: 0;
}
.neo-disclosure-chevron.is-open {
  transform: rotate(90deg);
}
.neo-disclosure-artist {
  font-size: 16px;
  font-weight: 700;
  color: var(--neo-text);
  letter-spacing: -0.01em;
}
.neo-disclosure-album {
  padding-left: 26px;
  font-size: 13px;
  font-weight: 600;
  color: var(--neo-text-sec);
}
.neo-disclosure-label {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-disclosure-count {
  margin-left: auto;
  font-size: 12px;
  font-weight: 400;
  color: var(--neo-text-muted);
  flex-shrink: 0;
}
.neo-album-open-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--neo-text-muted);
  cursor: pointer;
  opacity: 0;
  flex-shrink: 0;
  transition: opacity 120ms ease, background 120ms ease, color 120ms ease;
}
.neo-disclosure:hover .neo-album-open-btn {
  opacity: 1;
}
.neo-album-open-btn:hover {
  background: rgba(255, 255, 255, 0.12);
  color: var(--neo-text);
}

/* Tracklist table header */
.neo-track-cols {
  display: flex;
  align-items: center;
  height: 32px;
  margin: 0 16px 6px 16px;
  padding: 0 12px;
  gap: 12px;
  border-bottom: 1px solid var(--neo-border);
  font-size: 12px;
  font-weight: 500;
  color: var(--neo-text-muted);
  text-transform: uppercase;
  letter-spacing: 0.06em;
  flex-shrink: 0;
}
.neo-col-idx {
  width: 28px;
  text-align: center;
  flex-shrink: 0;
}
.neo-col-title {
  flex: 1 1 auto;
  min-width: 0;
}
.neo-col-time {
  width: 52px;
  display: flex;
  justify-content: flex-end;
  flex-shrink: 0;
}

/* Track row */
.neo-track-row {
  display: flex;
  align-items: center;
  height: 100%;
  margin: 0 16px;
  padding: 0 12px;
  gap: 12px;
  border-radius: var(--neo-radius-sm);
  cursor: pointer;
  position: relative;
  overflow: hidden;
  transition: background 120ms ease;
}
.neo-track-row.is-tree {
  margin-left: 34px;
  margin-right: 16px;
}
.neo-track-row:hover {
  background: rgba(255, 255, 255, 0.08);
}
.neo-track-row.is-selected {
  background: rgba(255, 255, 255, 0.14);
}
.neo-track-row.is-playing {
  background: rgba(var(--neo-accent-rgb), 0.08);
}
.neo-track-row.is-playing.is-selected {
  background: rgba(var(--neo-accent-rgb), 0.16);
}
.neo-track-row.is-dragged {
  opacity: 0.4;
}

.neo-row-idx {
  width: 28px;
  height: 28px;
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  color: var(--neo-text-muted);
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.neo-row-idx .neo-row-play { display: none; color: var(--neo-text); }
.neo-track-row:hover .neo-row-idx .neo-row-num,
.neo-track-row:hover .neo-row-idx .neo-eq {
  display: none;
}
.neo-track-row:hover .neo-row-idx .neo-row-play {
  display: inline-flex;
}

.neo-thumb {
  flex-shrink: 0;
  background: #242424;
  border-radius: 4px;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
}
.neo-thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-track-info {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 2px;
}
.neo-track-title {
  font-size: 14px;
  font-weight: 500;
  color: var(--neo-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-track-row.is-playing .neo-track-title {
  color: var(--neo-accent);
}
.neo-track-sub {
  font-size: 12px;
  color: var(--neo-text-sec);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-row-actions {
  display: flex;
  align-items: center;
  gap: 2px;
  opacity: 0;
  transition: opacity 140ms ease;
  flex-shrink: 0;
}
.neo-track-row:hover .neo-row-actions {
  opacity: 1;
}
.neo-row-actions .neo-icon-btn {
  width: 28px;
  height: 28px;
}
.neo-track-time {
  width: 48px;
  text-align: right;
  font-size: 13px;
  color: var(--neo-text-sec);
  font-variant-numeric: tabular-nums;
  flex-shrink: 0;
}

/* Card grid (Albums & Playlists) */
.neo-section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 20px 24px 12px 24px;
  flex-shrink: 0;
}
.neo-section-title {
  font-size: 26px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: var(--neo-text);
}
.neo-pl-form {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 24px 16px 24px;
  flex-shrink: 0;
}
.neo-pl-form input {
  width: min(320px, 60%);
  height: 34px;
  border-radius: var(--neo-radius-pill);
  padding: 0 14px;
}
.neo-card-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(176px, 1fr));
  gap: 18px;
  padding: 0 24px 28px 24px;
}
.neo-card {
  background: var(--neo-elevated);
  border-radius: var(--neo-radius-card);
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  cursor: pointer;
  transition: background 180ms ease, transform 200ms var(--neo-ease-out);
}
.neo-card:hover {
  background: #282828;
  transform: translateY(-2px);
}
.neo-card-art {
  width: 100%;
  aspect-ratio: 1 / 1;
  border-radius: 6px;
  background: #222222;
  overflow: hidden;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.42);
}
.neo-card-art img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-card-play {
  position: absolute;
  z-index: 2;
  right: 8px;
  bottom: 8px;
  width: 44px;
  height: 44px;
  border-radius: 50%;
  border: none;
  background: var(--neo-accent);
  color: var(--neo-accent-ink);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  box-shadow: 0 8px 20px rgba(0, 0, 0, 0.55);
  opacity: 0;
  transform: translateY(10px) scale(0.95);
  transition: opacity 200ms ease, transform 220ms var(--neo-ease-spring), background 140ms ease;
}
.neo-card:hover .neo-card-play {
  opacity: 1;
  transform: translateY(0) scale(1);
}
.neo-card-play:hover {
  transform: translateY(0) scale(1.07);
  background: var(--neo-accent-hover);
}
.neo-card-title {
  font-size: 14px;
  font-weight: 700;
  color: var(--neo-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-card-sub {
  font-size: 12px;
  color: var(--neo-text-sec);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* Empty state & Scan / Donut */
.neo-empty-state {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  padding: 36px;
  text-align: center;
}
.neo-empty-title {
  font-size: 22px;
  font-weight: 700;
  color: var(--neo-text);
}
.neo-empty-sub {
  font-size: 14px;
  color: var(--neo-text-sec);
  max-width: 360px;
}
.neo-empty-inline {
  padding: 16px 24px;
  font-size: 14px;
  color: var(--neo-text-sec);
}

.neo-scan {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  height: 100%;
  width: 100%;
  padding: 28px 32px 24px 32px;
  gap: 14px;
}
.neo-scan-title {
  font-size: 15px;
  font-weight: 700;
  color: var(--neo-accent);
  letter-spacing: 0.02em;
}
.neo-scan-donut-wrap {
  flex: 1 1 auto;
  min-height: 0;
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}
.neo-scan-donut {
  margin: 0;
  font-family: "JetBrains Mono", "Fira Code", "DejaVu Sans Mono", monospace;
  line-height: 1.05;
  color: var(--neo-accent);
  text-shadow: 0 0 18px rgba(var(--neo-accent-rgb), 0.35);
  white-space: pre;
  pointer-events: none;
}
.neo-scan-bar {
  width: min(460px, 100%);
  height: 6px;
  border-radius: 9999px;
  background: rgba(255, 255, 255, 0.12);
  position: relative;
  overflow: hidden;
  flex-shrink: 0;
}
.neo-scan-bar-fill {
  position: absolute;
  top: 0;
  bottom: 0;
  border-radius: 9999px;
  background: var(--neo-accent);
  box-shadow: 0 0 12px var(--neo-accent-glow);
  transition: width 160ms ease;
}
.neo-scan-caption {
  font-size: 13px;
  color: var(--neo-text-sec);
  flex-shrink: 0;
}

/* Full visualizer */
.neo-viz-stage {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  padding: 20px 24px 24px 24px;
  gap: 14px;
  min-height: 0;
}
.neo-viz {
  position: relative;
  flex: 1 1 auto;
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
}
.neo-viz canvas {
  display: block;
  width: 100%;
  height: 100%;
}
.neo-viz-tooltip {
  position: fixed;
  z-index: 6000;
  background: rgba(24, 24, 24, 0.92);
  backdrop-filter: blur(8px);
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: var(--neo-radius-pill);
  color: var(--neo-accent);
  font-size: 12px;
  font-weight: 600;
  padding: 4px 10px;
  pointer-events: none;
  display: none;
  box-shadow: 0 8px 20px rgba(0, 0, 0, 0.5);
}
`;
