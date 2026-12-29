// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const LAYOUT_CSS = `
.kv-titlebar {
  display: flex;
  align-items: center;
  height: 100%;
  width: 100%;
  gap: 10px;
}
.kv-title-caption {
  font-size: 15px;
  font-weight: 500;
  white-space: nowrap;
  pointer-events: none;
}
.kv-title-spacer {
  flex: 1 1 auto;
  height: 100%;
}
.kv-title-notice {
  font-size: 13px;
  color: var(--kv-text-sec);
  max-width: 45%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  pointer-events: none;
}
.kv-title-controls {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-shrink: 0;
}

.kv-tabs {
  display: flex;
  align-items: flex-start;
  height: 100%;
  gap: 6px;
}
.kv-tab {
  display: flex;
  align-items: flex-start;
  justify-content: center;
  height: 22px;
  padding-top: 2px;
  background: var(--kv-dark-bg);
  color: var(--kv-text-sec);
  font-size: 13px;
  cursor: pointer;
  border-style: solid;
  border-width: 2px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  padding-left: 8px;
  padding-right: 8px;
  flex-shrink: 0;
}
.kv-tab.is-active {
  border-bottom-width: 0;
  color: var(--kv-amber);
}

.kv-pl-dock {
  display: flex;
  flex-direction: column;
  align-items: center;
  height: 100%;
  width: 100%;
  padding-top: 4px;
}
.kv-pl-dock-empty {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 16px;
  color: var(--kv-text-sec);
}
.kv-pl-collage {
  display: grid;
  grid-template-columns: 1fr 1fr;
  grid-template-rows: 1fr 1fr;
  gap: 6px;
  margin-bottom: 8px;
}
.kv-pl-collage-cell {
  background: var(--kv-slot-bg);
  overflow: hidden;
}
.kv-pl-collage-cell img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.kv-pl-dock-name {
  font-size: 22px;
  color: var(--kv-text);
  text-align: center;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  margin-bottom: 4px;
}
.kv-pl-dock-meta {
  font-size: 11px;
  color: var(--kv-text-muted);
  text-align: center;
  margin-bottom: 16px;
}
.kv-pl-dock-actions {
  display: flex;
  align-items: center;
  gap: 18px;
}

.kv-np {
  display: flex;
  flex-direction: column;
  height: 100%;
  width: 100%;
  position: relative;
}
.kv-np-art {
  margin: 0 auto 10px auto;
  background: var(--kv-slot-bg);
  border: 1px solid var(--kv-border);
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  flex-shrink: 0;
}
.kv-np-art img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.kv-np-swatch {
  width: 25%;
  height: 25%;
  max-width: 60px;
  max-height: 60px;
}
.kv-np-title {
  font-size: 14px;
  color: var(--kv-text);
  margin: 0 2px 4px 2px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kv-np-meta {
  font-size: 12px;
  color: var(--kv-text-muted);
  margin: 0 2px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kv-np-add {
  position: absolute;
  left: 2px;
  bottom: 0;
}

.kv-transport {
  display: flex;
  align-items: center;
  height: 100%;
  width: 100%;
  padding: 0 6px;
  gap: 16px;
}
.kv-tr-buttons {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
.kv-tr-seek-group {
  flex: 1 1 auto;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  min-width: 140px;
}
.kv-tr-time {
  font-size: 13px;
  font-variant-numeric: tabular-nums;
  width: 52px;
  flex-shrink: 0;
}
.kv-tr-time-left { color: var(--kv-text-sec); text-align: right; }
.kv-tr-time-right { color: var(--kv-text); text-align: left; }
.kv-tr-vol-group {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
.kv-tr-vol-label {
  font-size: 13px;
  color: var(--kv-text-sec);
}
.kv-tr-vol-pct {
  font-size: 13px;
  color: var(--kv-text);
  width: 40px;
  font-variant-numeric: tabular-nums;
}
.kv-meter {
  position: relative;
  height: 16px;
  background: var(--kv-slot-bg);
  border: 1px solid var(--kv-border);
  cursor: pointer;
  flex-shrink: 0;
}
.kv-meter-fill {
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  background: var(--kv-accent);
  pointer-events: none;
}

.kv-scan {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  height: 100%;
  width: 100%;
  padding: 8px 8px 4px 8px;
  gap: 8px;
}
.kv-scan-title {
  font-size: 14px;
  color: var(--kv-amber);
  flex-shrink: 0;
}
.kv-scan-donut-wrap {
  flex: 1 1 auto;
  min-height: 0;
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}
.kv-scan-donut {
  margin: 0;
  font-family: "JetBrains Mono", "Fira Code", "DejaVu Sans Mono", monospace;
  line-height: 1.05;
  color: var(--kv-amber);
  white-space: pre;
  pointer-events: none;
}
.kv-scan-bar {
  width: 100%;
  height: 14px;
  background: var(--kv-slot-bg);
  border: 1px solid var(--kv-border);
  position: relative;
  flex-shrink: 0;
}
.kv-scan-bar-fill {
  position: absolute;
  top: 1px;
  bottom: 1px;
  background: var(--kv-accent);
}
.kv-scan-caption {
  font-size: 12px;
  color: var(--kv-text-sec);
  flex-shrink: 0;
}

.kv-viz {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
}
.kv-viz canvas {
  display: block;
  width: 100%;
  height: 100%;
}
.kv-viz-tooltip {
  position: fixed;
  z-index: 6000;
  background: var(--kv-panel-bg);
  border: 1px solid var(--kv-border);
  color: var(--kv-amber);
  font-size: 12px;
  padding: 3px 7px;
  pointer-events: none;
  display: none;
}
`;
