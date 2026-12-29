// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const OVERLAYS_CSS = `
.neo-drop-line {
  position: fixed;
  height: 2px;
  background: var(--neo-accent);
  box-shadow: 0 0 8px var(--neo-accent-glow);
  border-radius: 9999px;
  pointer-events: none;
  z-index: 4000;
}
.neo-drop-line::before {
  content: "";
  position: absolute;
  left: -3px;
  top: -3px;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--neo-accent);
}
.neo-drag-badge {
  position: fixed;
  z-index: 7000;
  background: var(--neo-menu-bg);
  border: 1px solid rgba(var(--neo-accent-rgb), 0.55);
  border-radius: var(--neo-radius-pill);
  color: var(--neo-text);
  font-size: 12px;
  font-weight: 600;
  padding: 6px 12px;
  box-shadow: 0 12px 28px rgba(0, 0, 0, 0.6);
  pointer-events: none;
  white-space: nowrap;
}

.neo-ctx-menu,
.neo-ctx-submenu {
  position: fixed;
  background: var(--neo-menu-bg);
  border: 1px solid rgba(255, 255, 255, 0.09);
  border-radius: var(--neo-radius-md);
  padding: 4px;
  box-shadow: 0 16px 36px rgba(0, 0, 0, 0.62);
  animation: neo-pop 140ms var(--neo-ease-out);
}
.neo-ctx-menu {
  z-index: 5000;
  min-width: 210px;
  width: max-content;
  max-width: 320px;
}
.neo-ctx-submenu {
  z-index: 5001;
  min-width: 216px;
  width: max-content;
  max-width: 320px;
  max-height: 320px;
  overflow-y: auto;
}
.neo-ctx-header {
  height: 28px;
  display: flex;
  align-items: center;
  padding: 0 10px;
  font-size: 11px;
  font-weight: 600;
  color: var(--neo-text-muted);
  border-bottom: 1px solid var(--neo-border);
  margin-bottom: 4px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.neo-ctx-item {
  height: 34px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 0 10px;
  border-radius: var(--neo-radius-sm);
  font-size: 13px;
  color: var(--neo-text);
  cursor: pointer;
  transition: background 110ms ease, color 110ms ease;
}
.neo-ctx-item:hover {
  background: rgba(255, 255, 255, 0.12);
}
.neo-ctx-item.is-danger:hover {
  background: rgba(241, 94, 108, 0.18);
  color: var(--neo-danger);
}

.neo-check-row {
  height: 34px;
  display: flex;
  align-items: center;
  padding: 0 10px;
  gap: 10px;
  border-radius: var(--neo-radius-sm);
  cursor: pointer;
  font-size: 13px;
  color: var(--neo-text);
  transition: background 110ms ease;
}
.neo-check-row:hover {
  background: rgba(255, 255, 255, 0.1);
}
.neo-check-row.is-all {
  color: var(--neo-accent);
}
.neo-checkbox {
  width: 16px;
  height: 16px;
  border-radius: 4px;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(255, 255, 255, 0.25);
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: background 140ms ease, border-color 140ms ease;
}
.neo-check-row.is-all .neo-checkbox {
  background: var(--neo-accent);
  border-color: var(--neo-accent);
  color: var(--neo-accent-ink);
}
.neo-check-row.is-some .neo-checkbox {
  border-color: var(--neo-accent);
  color: var(--neo-accent);
}
.neo-check-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.neo-check-count {
  font-size: 12px;
  color: var(--neo-text-muted);
  flex-shrink: 0;
}

.neo-scrim {
  position: fixed;
  inset: 0;
  z-index: 4500;
  background: rgba(0, 0, 0, 0.68);
  backdrop-filter: blur(6px);
  display: flex;
  align-items: center;
  justify-content: center;
  animation: neo-scrim-in 160ms ease;
}
.neo-dialog {
  display: flex;
  flex-direction: column;
  background: var(--neo-elevated);
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: var(--neo-radius-lg);
  box-shadow: 0 24px 64px rgba(0, 0, 0, 0.78);
  max-width: calc(100vw - 32px);
  max-height: calc(100vh - 32px);
  overflow: hidden;
  animation: neo-pop 210ms var(--neo-ease-out);
}
.neo-dialog-header {
  height: 52px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 12px 0 22px;
  border-bottom: 1px solid var(--neo-border);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.01em;
  color: var(--neo-text);
}
.neo-dialog-body {
  flex: 1 1 auto;
  min-height: 0;
  padding: 18px 22px 18px 22px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.neo-dialog-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-top: 16px;
  margin-top: 6px;
  border-top: 1px solid var(--neo-border);
  flex-shrink: 0;
}
.neo-dialog-footer-right {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}

.neo-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  margin-bottom: 10px;
}
.neo-field-label {
  font-size: 12px;
  font-weight: 600;
  color: var(--neo-text-sec);
}
.neo-field-hint {
  font-size: 12px;
  color: var(--neo-text-muted);
}
.neo-slider-row {
  display: flex;
  align-items: center;
  gap: 12px;
}
.neo-slider-row input {
  width: 58px;
  text-align: right;
  padding: 5px 8px;
}
.neo-slider-unit {
  width: 20px;
  font-size: 12px;
  color: var(--neo-text-muted);
}

/* Custom dark dropdown (no native GTK select) */
.neo-select-btn {
  width: 100%;
  height: 36px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 0 12px;
  background: #242424;
  color: var(--neo-text);
  border: 1px solid var(--neo-border);
  border-radius: var(--neo-radius-md);
  font-family: inherit;
  font-size: 13px;
  cursor: pointer;
  outline: none;
  text-align: left;
  transition: background 140ms ease, border-color 140ms ease, box-shadow 140ms ease;
}
.neo-select-btn:hover {
  background: #2a2a2a;
  border-color: var(--neo-border-strong);
}
.neo-select-btn:focus,
.neo-select-btn.is-open {
  background: #2a2a2a;
  border-color: rgba(255, 255, 255, 0.35);
  box-shadow: 0 0 0 2px rgba(var(--neo-accent-rgb), 0.22);
}
.neo-select-label {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.neo-select-caret {
  flex-shrink: 0;
  color: var(--neo-text-sec);
  transition: transform 160ms var(--neo-ease-out);
}
.neo-select-btn.is-open .neo-select-caret {
  transform: rotate(180deg);
  color: var(--neo-accent);
}
.neo-select-menu {
  position: fixed;
  z-index: 5200;
  background: var(--neo-menu-bg);
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: var(--neo-radius-md);
  padding: 4px;
  max-height: 240px;
  overflow-y: auto;
  box-shadow: 0 18px 40px rgba(0, 0, 0, 0.7);
  animation: neo-pop 140ms var(--neo-ease-out);
}
.neo-select-option {
  height: 32px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 10px;
  border-radius: var(--neo-radius-sm);
  font-size: 13px;
  color: var(--neo-text);
  cursor: pointer;
  transition: background 110ms ease, color 110ms ease;
}
.neo-select-option:hover {
  background: rgba(255, 255, 255, 0.1);
}
.neo-select-option.is-selected {
  background: rgba(var(--neo-accent-rgb), 0.14);
  color: var(--neo-accent);
  font-weight: 600;
}
.neo-select-option-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.neo-select-code {
  flex-shrink: 0;
  font-size: 11px;
  color: var(--neo-text-muted);
  text-transform: uppercase;
}
.neo-select-option.is-selected .neo-select-code {
  color: var(--neo-accent);
}

/* Metadata editor */
.neo-meta-layout {
  display: flex;
  gap: 20px;
  flex: 1 1 auto;
  min-height: 0;
  overflow: hidden;
}
.neo-meta-left {
  width: 212px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  overflow-y: auto;
}
.neo-meta-cover {
  width: 200px;
  height: 200px;
  border-radius: var(--neo-radius-card);
  background: #242424;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;
  color: var(--neo-text-muted);
  overflow: hidden;
  flex-shrink: 0;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.45);
}
.neo-meta-cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.neo-meta-filename {
  font-size: 12px;
  font-weight: 600;
  color: var(--neo-text);
  word-break: break-all;
  margin-top: 4px;
}
.neo-meta-info {
  font-size: 11px;
  color: var(--neo-text-muted);
  line-height: 1.55;
}
.neo-meta-right {
  flex: 1 1 auto;
  min-width: 0;
  overflow-y: auto;
  padding-right: 6px;
}
.neo-meta-row-inline {
  display: flex;
  align-items: flex-end;
  gap: 12px;
  margin-bottom: 10px;
}
.neo-meta-pair {
  display: flex;
  align-items: center;
  gap: 6px;
}
.neo-error-text {
  font-size: 12px;
  color: var(--neo-danger);
  padding-top: 6px;
  min-height: 18px;
}

.neo-accent-grid {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  margin-top: 8px;
}
.neo-accent-swatch {
  width: 28px;
  height: 28px;
  padding: 0;
  border: 2px solid rgba(255, 255, 255, 0.16);
  border-radius: 50%;
  cursor: pointer;
  box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.28);
  transition: transform 140ms var(--neo-ease-spring), border-color 140ms ease, box-shadow 140ms ease;
}
.neo-accent-swatch:hover {
  transform: scale(1.08);
  border-color: rgba(255, 255, 255, 0.55);
}
.neo-accent-swatch.is-selected {
  border-color: #ffffff;
  box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.28), inset 0 0 0 1px rgba(0, 0, 0, 0.28);
}
`;
