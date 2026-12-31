// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const SHELL_CSS = `
.neo-shell {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  background: var(--neo-canvas);
  border-radius: inherit;
  overflow: hidden;
}

/* Cache splash: Neo canvas and donut only, then fades out over the shell. */
.neo-boot-splash {
  position: absolute;
  inset: 0;
  z-index: 8000;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--neo-canvas);
  border-radius: inherit;
  overflow: hidden;
  opacity: 1;
  transition: opacity 480ms var(--neo-ease-out);
}
.neo-boot-splash.is-leaving {
  opacity: 0;
  pointer-events: none;
}
.neo-boot-splash-ambient {
  position: absolute;
  left: 0;
  right: 0;
  top: 0;
  height: 62%;
  pointer-events: none;
  background: linear-gradient(
    180deg,
    rgba(var(--neo-ambient-rgb), 0.56) 0%,
    rgba(var(--neo-ambient-rgb), 0.14) 52%,
    rgba(18, 18, 18, 0) 100%
  );
}
.neo-boot-splash .neo-scan-donut-wrap {
  position: relative;
  z-index: 1;
  flex: none;
  width: min(680px, 88%);
  height: min(440px, 72%);
}

/* Top bar */
.neo-topbar {
  height: 56px;
  flex-shrink: 0;
  display: grid;
  grid-template-columns: minmax(140px, 1fr) minmax(200px, 460px) minmax(140px, 1fr);
  align-items: center;
  gap: 12px;
  padding: 0 12px;
  background: var(--neo-canvas);
}
.neo-topbar-left {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.neo-brand {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding-left: 4px;
  margin-right: 6px;
  font-size: 14px;
  font-weight: 700;
  letter-spacing: -0.01em;
  color: var(--neo-text);
  pointer-events: none;
}
.neo-brand-dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: var(--neo-accent);
  box-shadow: 0 0 10px var(--neo-accent-glow);
}
.neo-nav-circle {
  width: 32px;
  height: 32px;
  border-radius: 50%;
  border: none;
  background: rgba(255, 255, 255, 0.08);
  color: var(--neo-text);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  flex-shrink: 0;
  transition: background 140ms ease, transform 150ms var(--neo-ease-spring), opacity 140ms ease;
}
.neo-nav-circle:hover {
  background: rgba(255, 255, 255, 0.16);
  transform: scale(1.06);
}
.neo-nav-circle:active { transform: scale(0.92); }
.neo-nav-circle:disabled {
  opacity: 0.35;
  cursor: default;
  transform: none;
  background: rgba(255, 255, 255, 0.05);
}

.neo-topbar-center {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-width: 0;
}
.neo-home-btn {
  width: 40px;
  height: 40px;
  border-radius: 50%;
  border: none;
  background: #1f1f1f;
  color: var(--neo-text-sec);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  flex-shrink: 0;
  transition: background 150ms ease, color 150ms ease, transform 150ms var(--neo-ease-spring);
}
.neo-home-btn:hover {
  background: #2a2a2a;
  color: var(--neo-text);
  transform: scale(1.05);
}
.neo-home-btn.is-active {
  color: var(--neo-text);
  background: #2a2a2a;
}

.neo-search-pill {
  flex: 1 1 auto;
  min-width: 0;
  height: 40px;
  border-radius: var(--neo-radius-pill);
  background: #1f1f1f;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 12px 0 14px;
  transition: background 150ms ease, box-shadow 150ms ease;
}
.neo-search-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  color: var(--neo-text-sec);
  line-height: 0;
}
.neo-search-pill:hover {
  background: #2a2a2a;
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
}
.neo-search-pill:focus-within {
  background: #2a2a2a;
  box-shadow: inset 0 0 0 2px #ffffff;
}
.neo-search-pill input {
  flex: 1 1 auto;
  min-width: 0;
  background: transparent !important;
  border: none !important;
  box-shadow: none !important;
  padding: 0 !important;
  color: var(--neo-text);
  font-size: 14px;
}
.neo-search-clear {
  width: 24px;
  height: 24px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--neo-text-sec);
  display: none;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  padding: 0;
  flex-shrink: 0;
}
.neo-search-clear:hover {
  color: var(--neo-text);
  background: rgba(255, 255, 255, 0.12);
}
.neo-search-pill.has-value .neo-search-clear {
  display: inline-flex;
}

.neo-topbar-right {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
  min-width: 0;
}
.neo-notice {
  font-size: 12px;
  color: var(--neo-accent);
  background: rgba(var(--neo-accent-rgb), 0.1);
  border: 1px solid rgba(var(--neo-accent-rgb), 0.25);
  border-radius: var(--neo-radius-pill);
  padding: 4px 10px;
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  margin-right: 4px;
  pointer-events: none;
}
.neo-notice:empty {
  display: none;
}
.neo-win-divider {
  width: 1px;
  height: 18px;
  background: rgba(255, 255, 255, 0.12);
  margin: 0 4px;
  flex-shrink: 0;
}
.neo-win-btn {
  width: 30px;
  height: 30px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--neo-text-sec);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  flex-shrink: 0;
  transition: background 130ms ease, color 130ms ease;
}
.neo-win-btn:hover {
  background: rgba(255, 255, 255, 0.12);
  color: var(--neo-text);
}
.neo-win-btn.is-close:hover {
  background: #e53935;
  color: #ffffff;
}

/* Workspace grid */
.neo-workspace {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  gap: 8px;
  padding: 0 8px;
  overflow: hidden;
}

/* Left sidebar */
.neo-sidebar {
  width: 280px;
  flex-shrink: 0;
  background: var(--neo-surface);
  border-radius: var(--neo-radius-card);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  transition: width 240ms var(--neo-ease-out);
}
.neo-sidebar.is-collapsed {
  width: 72px;
}
.neo-sidebar-head {
  height: 52px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 12px 0 16px;
  gap: 6px;
}
.neo-sidebar.is-collapsed .neo-sidebar-head {
  padding: 0;
  justify-content: center;
}
.neo-sidebar-title-btn {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  border: none;
  background: transparent;
  color: var(--neo-text-sec);
  font-family: inherit;
  font-size: 14px;
  font-weight: 700;
  cursor: pointer;
  padding: 6px 8px;
  border-radius: var(--neo-radius-md);
  min-width: 0;
  transition: color 140ms ease, background 140ms ease;
}
.neo-sidebar-title-btn:hover {
  color: var(--neo-text);
}
.neo-sidebar-title-text {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-sidebar.is-collapsed .neo-sidebar-title-text,
.neo-sidebar.is-collapsed .neo-sidebar-add-btn,
.neo-sidebar.is-collapsed .neo-sidebar-create,
.neo-sidebar.is-collapsed .neo-lib-item-text,
.neo-sidebar.is-collapsed .neo-lib-item-eq {
  display: none;
}

.neo-sidebar-create {
  display: flex;
  gap: 6px;
  padding: 0 12px;
  max-height: 0;
  opacity: 0;
  overflow: hidden;
  transition: max-height 220ms var(--neo-ease-out), opacity 180ms ease, margin 220ms var(--neo-ease-out);
}
.neo-sidebar-create.is-open {
  max-height: 46px;
  opacity: 1;
  margin-bottom: 10px;
}
.neo-sidebar-create input {
  flex: 1 1 auto;
  min-width: 0;
  height: 32px;
  padding: 0 10px;
  border-radius: var(--neo-radius-pill);
}
.neo-sidebar-create .neo-btn {
  height: 32px;
  padding: 0 12px;
  font-size: 12px;
}

.neo-sidebar-list {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 4px 8px 10px 8px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.neo-lib-item {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 7px 8px;
  border-radius: var(--neo-radius-md);
  cursor: pointer;
  flex-shrink: 0;
  transition: background 140ms ease, transform 120ms ease;
}
.neo-sidebar.is-collapsed .neo-lib-item {
  justify-content: center;
  padding: 6px;
}
.neo-lib-item:hover {
  background: rgba(255, 255, 255, 0.06);
}
.neo-lib-item.is-active {
  background: rgba(255, 255, 255, 0.11);
}
.neo-lib-item:active {
  transform: scale(0.985);
}
.neo-lib-art {
  width: 48px;
  height: 48px;
  border-radius: 5px;
  overflow: hidden;
  background: #282828;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}
.neo-lib-art-all {
  background: linear-gradient(135deg, var(--neo-accent-dim) 0%, var(--neo-accent-dark) 100%);
  color: var(--neo-accent-ink);
}
.neo-lib-art-viz {
  background: linear-gradient(135deg, #2b2b2b 0%, rgba(var(--neo-accent-rgb), 0.25) 100%);
  color: var(--neo-accent);
}
.neo-cover-box {
  position: relative;
  overflow: hidden;
}
.neo-cover-fx {
  position: absolute;
  inset: 0;
}
.neo-cover-fallback {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  pointer-events: none;
}
.neo-cover-fallback.is-hidden {
  opacity: 0;
}
.neo-cover-img {
  position: relative;
  z-index: 1;
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-collage-mini {
  width: 100%;
  height: 100%;
  display: grid;
  grid-template-columns: 1fr 1fr;
  grid-template-rows: 1fr 1fr;
  background: #202020;
}
.neo-cover-fx > .neo-collage-mini {
  position: absolute;
  inset: 0;
}
.neo-collage-cell {
  width: 100%;
  height: 100%;
  position: relative;
  overflow: hidden;
}
.neo-collage-mini img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-collage-single {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-lib-item-text {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.neo-lib-item-name {
  font-size: 14px;
  font-weight: 500;
  color: var(--neo-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-lib-item.is-active .neo-lib-item-name,
.neo-lib-item.is-playing .neo-lib-item-name {
  color: var(--neo-accent);
}
.neo-lib-item-sub {
  font-size: 12px;
  color: var(--neo-text-sec);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-lib-item-eq {
  flex-shrink: 0;
  padding-right: 4px;
}

/* Main stage */
.neo-stage {
  flex: 1 1 auto;
  min-width: 0;
  background: var(--neo-surface);
  border-radius: var(--neo-radius-card);
  position: relative;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}
.neo-ambient {
  position: absolute;
  left: 0;
  right: 0;
  top: 0;
  height: 360px;
  pointer-events: none;
  z-index: 0;
  background: linear-gradient(180deg, rgba(var(--neo-ambient-rgb), 0.56) 0%, rgba(var(--neo-ambient-rgb), 0.14) 52%, rgba(18, 18, 18, 0) 100%);
  transition: background 650ms ease;
}
.neo-stage-inner {
  position: relative;
  z-index: 1;
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.neo-view-enter {
  animation: neo-fade-up 240ms var(--neo-ease-out);
}

/* Right Now Playing panel */
.neo-right-panel {
  width: 292px;
  flex-shrink: 0;
  background: var(--neo-surface);
  border-radius: var(--neo-radius-card);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  transition: width 250ms var(--neo-ease-out), opacity 200ms ease, margin-left 250ms var(--neo-ease-out);
}
.neo-right-panel.is-closed {
  width: 0;
  opacity: 0;
  margin-left: -8px;
  pointer-events: none;
}
.neo-rp-head {
  height: 52px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 10px 0 16px;
}
.neo-rp-title {
  font-size: 14px;
  font-weight: 700;
  color: var(--neo-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-rp-body {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 4px 16px 16px 16px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.neo-rp-art {
  width: 100%;
  aspect-ratio: 1 / 1;
  border-radius: var(--neo-radius-card);
  background: #242424;
  overflow: hidden;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 14px 36px rgba(0, 0, 0, 0.55);
  flex-shrink: 0;
}
.neo-rp-art img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-rp-art-fallback {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  color: rgba(255, 255, 255, 0.45);
  background: linear-gradient(145deg, var(--neo-accent-dark) 0%, #141414 100%);
}
.neo-rp-info {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
}
.neo-rp-text {
  min-width: 0;
  flex: 1 1 auto;
}
.neo-rp-track {
  font-size: 20px;
  font-weight: 700;
  line-height: 1.25;
  color: var(--neo-text);
  letter-spacing: -0.02em;
  overflow: hidden;
  text-overflow: ellipsis;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}
.neo-rp-artist {
  font-size: 14px;
  color: var(--neo-text-sec);
  margin-top: 4px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-rp-album {
  font-size: 12px;
  color: var(--neo-text-muted);
  margin-top: 2px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-rp-actions {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}
.neo-rp-badges {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.neo-badge {
  font-size: 11px;
  font-weight: 600;
  color: var(--neo-text-sec);
  background: rgba(255, 255, 255, 0.08);
  padding: 4px 8px;
  border-radius: var(--neo-radius-sm);
  letter-spacing: 0.02em;
}
.neo-rp-viz-card {
  background: var(--neo-elevated);
  border-radius: var(--neo-radius-card);
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex-shrink: 0;
}
.neo-rp-viz-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
  font-weight: 700;
  color: var(--neo-text-sec);
}
.neo-rp-viz-box {
  height: 76px;
  width: 100%;
}

/* Bottom player bar */
.neo-player-bar {
  height: 84px;
  flex-shrink: 0;
  padding: 0 16px;
  display: grid;
  grid-template-columns: minmax(180px, 1fr) minmax(280px, 1.45fr) minmax(180px, 1fr);
  align-items: center;
  gap: 16px;
  background: var(--neo-canvas);
}
.neo-pb-left {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.neo-pb-art {
  width: 56px;
  height: 56px;
  border-radius: 6px;
  overflow: hidden;
  background: linear-gradient(145deg, var(--neo-accent-dark) 0%, #141414 100%);
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: transform 160ms var(--neo-ease-spring);
}
.neo-pb-art:hover {
  transform: scale(1.04);
}
.neo-pb-art img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-pb-meta {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.neo-pb-title {
  font-size: 14px;
  font-weight: 500;
  color: var(--neo-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.neo-pb-artist {
  font-size: 12px;
  color: var(--neo-text-sec);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.neo-pb-center {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  width: 100%;
  max-width: 660px;
  margin: 0 auto;
}
.neo-pb-controls {
  display: flex;
  align-items: center;
  gap: 12px;
}
.neo-pb-play {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  border: none;
  background: #ffffff;
  color: #000000;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  flex-shrink: 0;
  transition: transform 160ms var(--neo-ease-spring), background 140ms ease;
}
.neo-pb-play:hover {
  transform: scale(1.08);
  background: #f2f2f2;
}
.neo-pb-play:active {
  transform: scale(0.93);
}
.neo-pb-seek {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
}
.neo-pb-time {
  font-size: 11px;
  color: var(--neo-text-sec);
  font-variant-numeric: tabular-nums;
  width: 40px;
  flex-shrink: 0;
}
.neo-pb-time.is-left { text-align: right; }
.neo-pb-time.is-right { text-align: left; }

.neo-slider {
  position: relative;
  height: 16px;
  flex: 1 1 auto;
  display: flex;
  align-items: center;
  cursor: pointer;
  touch-action: none;
}
.neo-slider-track {
  position: relative;
  width: 100%;
  height: 4px;
  border-radius: 9999px;
  background: rgba(255, 255, 255, 0.22);
}
.neo-slider-fill {
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  border-radius: 9999px;
  background: #ffffff;
  transition: background 140ms ease;
}
.neo-slider-knob {
  position: absolute;
  top: 50%;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #ffffff;
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.5);
  transform: translate(-50%, -50%) scale(0);
  transition: transform 140ms var(--neo-ease-spring);
  pointer-events: none;
}
.neo-slider:hover .neo-slider-fill,
.neo-slider.is-dragging .neo-slider-fill {
  background: var(--neo-accent);
}
.neo-slider:hover .neo-slider-knob,
.neo-slider.is-dragging .neo-slider-knob {
  transform: translate(-50%, -50%) scale(1);
}

.neo-pb-right {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
}
.neo-vol-wrap {
  display: flex;
  align-items: center;
  gap: 4px;
  width: 132px;
}

@media (max-width: 1080px) {
  .neo-sidebar { width: 224px; }
  .neo-right-panel { width: 248px; }
  .neo-topbar {
    grid-template-columns: minmax(110px, 1fr) minmax(180px, 380px) minmax(110px, 1fr);
  }
  .neo-player-bar {
    grid-template-columns: minmax(150px, 1fr) minmax(240px, 1.3fr) minmax(150px, 1fr);
    gap: 10px;
    padding: 0 12px;
  }
  .neo-vol-wrap { width: 108px; }
}
`;
