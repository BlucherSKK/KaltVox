// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const OVERLAYS_CSS = `
.kv-drop-line {
  position: fixed;
  height: 2px;
  background: var(--kv-amber);
  pointer-events: none;
  z-index: 4000;
}
.kv-drop-line::before,
.kv-drop-line::after {
  content: "";
  position: absolute;
  top: -2px;
  width: 6px;
  height: 6px;
  background: var(--kv-amber);
}
.kv-drop-line::before { left: 0; }
.kv-drop-line::after { right: 0; }
.kv-drag-badge {
  position: fixed;
  z-index: 7000;
  background: var(--kv-header-bg);
  border: 1px solid var(--kv-amber);
  color: var(--kv-text);
  font-size: 12px;
  padding: 4px 8px;
  pointer-events: none;
  white-space: nowrap;
}

.kv-ctx-menu {
  position: fixed;
  z-index: 5000;
  min-width: 216px;
  width: max-content;
  max-width: 320px;
  background: var(--kv-panel-bg);
  border: 2px solid var(--kv-border);
  padding: 4px;
}
.kv-ctx-submenu {
  position: fixed;
  z-index: 5001;
  min-width: 220px;
  width: max-content;
  max-width: 320px;
  max-height: 340px;
  overflow-y: auto;
  background: var(--kv-panel-bg);
  border: 2px solid var(--kv-border);
  padding: 4px;
}
.kv-ctx-header {
  height: 22px;
  display: flex;
  align-items: center;
  padding: 0 8px;
  font-size: 12px;
  color: var(--kv-text-muted);
  border-bottom: 1px solid var(--kv-border);
  margin-bottom: 2px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kv-ctx-item {
  height: 28px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 10px;
  font-size: 13px;
  color: var(--kv-text);
  cursor: pointer;
}
.kv-ctx-item:hover {
  background: var(--kv-row-active);
  color: var(--kv-amber);
}
.kv-check-row {
  height: 28px;
  display: flex;
  align-items: center;
  padding: 0 8px;
  gap: 8px;
  cursor: pointer;
  font-size: 13px;
  color: var(--kv-text);
}
.kv-check-row:hover {
  background: var(--kv-row-active);
  color: var(--kv-amber);
}
.kv-check-row.is-all { color: var(--kv-amber); }
.kv-checkbox {
  width: 14px;
  height: 14px;
  background: var(--kv-slot-bg);
  border: 1px solid var(--kv-border);
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}
.kv-check-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kv-check-count {
  font-size: 12px;
  color: var(--kv-text-muted);
  flex-shrink: 0;
}

.kv-scrim {
  position: fixed;
  inset: 0;
  z-index: 4500;
  background: rgba(0, 0, 0, 0.52);
  display: flex;
  align-items: center;
  justify-content: center;
}
.kv-dialog {
  display: flex;
  flex-direction: column;
  background: var(--kv-panel-bg);
  border: 2px solid var(--kv-border);
  max-width: calc(100vw - 32px);
  max-height: calc(100vh - 32px);
  overflow: hidden;
}
.kv-dialog-header {
  height: 26px;
  flex-shrink: 0;
  background: var(--kv-header-bg);
  border-bottom: 1px solid var(--kv-border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-left: 10px;
  font-size: 13px;
  color: var(--kv-amber);
  text-transform: uppercase;
}
.kv-dialog-close {
  width: 26px;
  height: 26px;
  background: transparent;
  border: none;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
}
.kv-dialog-close:hover { background: rgba(255, 255, 255, 0.08); }
.kv-dialog-body {
  flex: 1 1 auto;
  min-height: 0;
  padding: 10px 12px 12px 12px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.kv-dialog-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding-top: 8px;
  flex-shrink: 0;
}
.kv-dialog-footer-right {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}
.kv-field-label {
  font-size: 12px;
  color: var(--kv-text-muted);
  margin-bottom: 2px;
}
.kv-field {
  display: flex;
  flex-direction: column;
  margin-bottom: 6px;
}
.kv-slider-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.kv-slider-row .kv-meter { flex: 1 1 auto; }
.kv-slider-row input { width: 54px; text-align: right; }
.kv-slider-unit { width: 22px; font-size: 12px; color: var(--kv-text-muted); }

.kv-select-btn {
  width: 100%;
  height: 28px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 8px;
  background: var(--kv-slot-bg);
  color: var(--kv-text);
  border: 1px solid var(--kv-border);
  font-family: inherit;
  font-size: 13px;
  cursor: pointer;
  outline: none;
  text-align: left;
}
.kv-select-btn:hover { border-color: var(--kv-scroll-thumb-hover); }
.kv-select-btn:focus,
.kv-select-btn.is-open { border-color: var(--kv-accent); }
.kv-select-label {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kv-select-caret {
  flex-shrink: 0;
  transition: transform 120ms ease;
}
.kv-select-btn.is-open .kv-select-caret { transform: rotate(180deg); }
.kv-select-menu {
  position: fixed;
  z-index: 5200;
  background: var(--kv-panel-bg);
  border: 2px solid var(--kv-border);
  padding: 3px;
  max-height: 240px;
  overflow-y: auto;
}
.kv-select-option {
  height: 26px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 8px;
  font-size: 13px;
  color: var(--kv-text);
  cursor: pointer;
}
.kv-select-option:hover {
  background: var(--kv-row-active);
  color: var(--kv-amber);
}
.kv-select-option.is-selected {
  background: var(--kv-row-selected);
  color: var(--kv-amber);
  box-shadow: inset 2px 0 0 var(--kv-accent);
}
.kv-select-option-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kv-select-code {
  flex-shrink: 0;
  font-size: 11px;
  color: var(--kv-text-muted);
  text-transform: uppercase;
}
.kv-select-option:hover .kv-select-code,
.kv-select-option.is-selected .kv-select-code {
  color: var(--kv-amber);
}

.kv-meta-layout {
  display: flex;
  gap: 16px;
  flex: 1 1 auto;
  min-height: 0;
  overflow: hidden;
}
.kv-meta-left {
  width: 208px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  overflow-y: auto;
}
.kv-meta-cover {
  width: 196px;
  height: 196px;
  background: var(--kv-slot-bg);
  border: 1px solid var(--kv-border);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;
  color: var(--kv-text-muted);
  overflow: hidden;
  flex-shrink: 0;
}
.kv-meta-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.kv-meta-info { font-size: 11px; color: var(--kv-text-muted); line-height: 1.45; }
.kv-meta-filename {
  font-size: 12px;
  color: var(--kv-text);
  word-break: break-all;
  margin-top: 4px;
}
.kv-meta-right {
  flex: 1 1 auto;
  min-width: 0;
  overflow-y: auto;
  padding-right: 6px;
}
.kv-meta-row-inline {
  display: flex;
  align-items: flex-end;
  gap: 12px;
  margin-bottom: 6px;
}
.kv-meta-pair {
  display: flex;
  align-items: center;
  gap: 4px;
}
.kv-error-text {
  font-size: 12px;
  color: var(--kv-danger-hover);
  padding-top: 4px;
  min-height: 18px;
}

.kv-accent-grid {
  display: flex;
  flex-wrap: nowrap;
  gap: 8px;
  margin-top: 6px;
  padding: 4px 4px 2px 4px;
}
.kv-accent-swatch {
  width: 22px;
  height: 22px;
  padding: 0;
  flex-shrink: 0;
  border: 1px solid rgba(0, 0, 0, 0.45);
  cursor: pointer;
}
.kv-accent-swatch:hover {
  outline: 1px solid var(--kv-text-sec);
  outline-offset: 1px;
}
.kv-accent-swatch.is-selected {
  outline: 2px solid var(--kv-text);
  outline-offset: 1px;
}
`;
