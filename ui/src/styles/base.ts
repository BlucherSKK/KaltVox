// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const BASE_CSS = `
:root {
  --kv-bg: #1e1a16;
  --kv-dark-bg: #2a241e;
  --kv-panel-bg: #3c342c;
  --kv-header-bg: #4a3f33;
  --kv-border: #120e0b;
  --kv-slot-bg: #16120e;
  --kv-row-active: #5c4324;
  --kv-row-selected: #4c4134;
  --kv-text: #f3e6d0;
  --kv-text-sec: #c4b49a;
  --kv-text-muted: #a89880;
  --kv-amber: #ffb143;
  --kv-accent: #ff9f1c;
  --kv-accent-rgb: 255, 159, 28;
  --kv-scroll-thumb: #6e6254;
  --kv-scroll-thumb-hover: #857766;
  --kv-dark-ink: #1c1208;
  --kv-btn-face: #4a4036;
  --kv-btn-hover: #5c5144;
  --kv-danger: #a83226;
  --kv-danger-hover: #c93e30;
}

*, *::before, *::after {
  box-sizing: border-box;
  border-radius: 0 !important;
}

html, body, #app {
  margin: 0;
  padding: 0;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: var(--kv-bg);
  color: var(--kv-text);
  font-family: "Inter", "Segoe UI", system-ui, sans-serif;
  font-size: 14px;
  user-select: none;
  -webkit-user-select: none;
}

input, textarea, select {
  user-select: text;
  -webkit-user-select: text;
  font-family: inherit;
  font-size: 13px;
  color: var(--kv-text);
  background: var(--kv-slot-bg);
  border: 1px solid var(--kv-border);
  padding: 4px 7px;
  outline: none;
}

select {
  -webkit-appearance: none;
  appearance: none;
}

select option {
  background: var(--kv-panel-bg);
  color: var(--kv-text);
}

input:focus, textarea:focus, select:focus {
  border-color: var(--kv-accent);
}

::-webkit-scrollbar {
  width: 10px;
  height: 10px;
}
::-webkit-scrollbar-track {
  background: var(--kv-slot-bg);
  border-left: 1px solid var(--kv-border);
}
::-webkit-scrollbar-thumb {
  background: var(--kv-scroll-thumb);
  border: 1px solid var(--kv-border);
  min-height: 24px;
}
::-webkit-scrollbar-thumb:hover {
  background: var(--kv-scroll-thumb-hover);
}
::-webkit-scrollbar-thumb:active {
  background: var(--kv-accent);
}

.kv-resize-handle {
  position: fixed;
  z-index: 9999;
}
.kv-resize-n { top: 0; left: 6px; right: 6px; height: 5px; cursor: ns-resize; }
.kv-resize-s { bottom: 0; left: 6px; right: 6px; height: 5px; cursor: ns-resize; }
.kv-resize-w { left: 0; top: 6px; bottom: 6px; width: 5px; cursor: ew-resize; }
.kv-resize-e { right: 0; top: 6px; bottom: 6px; width: 5px; cursor: ew-resize; }
.kv-resize-nw { top: 0; left: 0; width: 8px; height: 8px; cursor: nwse-resize; }
.kv-resize-ne { top: 0; right: 0; width: 8px; height: 8px; cursor: nesw-resize; }
.kv-resize-sw { bottom: 0; left: 0; width: 8px; height: 8px; cursor: nesw-resize; }
.kv-resize-se { bottom: 0; right: 0; width: 8px; height: 8px; cursor: nwse-resize; }

.kv-panel {
  position: absolute;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-style: solid;
}
.kv-panel-header {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 0 0 10px;
  border-bottom: 1px solid var(--kv-border);
  text-transform: uppercase;
  font-weight: 500;
  letter-spacing: 0.02em;
  white-space: nowrap;
  overflow: hidden;
}
.kv-panel-content {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.kv-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--kv-btn-face);
  color: var(--kv-text);
  border: 1px solid var(--kv-border);
  font-family: inherit;
  font-size: 13px;
  padding: 0 10px;
  height: 28px;
  cursor: pointer;
  white-space: nowrap;
}
.kv-btn:hover { background: var(--kv-btn-hover); }
.kv-btn:active { background: var(--kv-accent); color: var(--kv-dark-ink); }
.kv-btn-accent { background: var(--kv-accent); color: var(--kv-dark-ink); font-weight: 600; }
.kv-btn-accent:hover { background: var(--kv-amber); }
.kv-btn-danger { background: var(--kv-danger); color: var(--kv-text); }
.kv-btn-danger:hover { background: var(--kv-danger-hover); }
.kv-icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--kv-btn-face);
  border: 1px solid var(--kv-border);
  padding: 0;
  cursor: pointer;
  flex-shrink: 0;
}
.kv-icon-btn:hover { background: var(--kv-btn-hover); }
.kv-icon-btn-accent { background: var(--kv-accent); }
.kv-icon-btn-accent:hover { background: var(--kv-amber); }
`;
