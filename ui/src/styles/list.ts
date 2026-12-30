// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const LIST_CSS = `
.kv-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  position: relative;
}
.kv-vspacer {
  position: relative;
  width: 100%;
}
.kv-vrow {
  position: absolute;
  left: 0;
  right: 0;
}
.kv-disclosure {
  display: flex;
  align-items: center;
  width: 100%;
  height: 100%;
  cursor: pointer;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.kv-disclosure:hover {
  background: rgba(255, 255, 255, 0.05);
}
.kv-disclosure-artist {
  padding-left: 2px;
  font-size: 15px;
  color: var(--kv-amber);
  gap: 6px;
}
.kv-disclosure-album {
  padding-left: 18px;
  font-size: 13px;
  color: var(--kv-text-sec);
  gap: 6px;
}
.kv-track-row {
  display: flex;
  align-items: center;
  height: 100%;
  width: 100%;
  padding-left: 8px;
  padding-right: 12px;
  gap: 10px;
  cursor: pointer;
  position: relative;
  overflow: hidden;
}
.kv-track-row.is-lib {
  margin-left: 20px;
  width: calc(100% - 20px);
}
.kv-track-row:hover {
  background: rgba(255, 255, 255, 0.047);
}
.kv-track-row.is-selected {
  background: var(--kv-row-selected);
  box-shadow: inset 2px 0 0 var(--kv-amber), inset 0 0 0 1px rgba(var(--kv-accent-rgb), 0.35);
}
.kv-track-row.is-playing {
  background: var(--kv-row-active);
  box-shadow: inset 3px 0 0 var(--kv-accent);
}
.kv-track-row.is-playing.is-selected {
  box-shadow: inset 3px 0 0 var(--kv-accent), inset 0 0 0 1px rgba(var(--kv-accent-rgb), 0.47);
}
.kv-track-row.is-dragged {
  opacity: 0.45;
}
.kv-thumb {
  flex-shrink: 0;
  background: var(--kv-slot-bg);
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
}
.kv-thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
.kv-track-info {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 1px;
}
.kv-track-title {
  font-size: 14px;
  color: var(--kv-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.kv-track-row.is-playing .kv-track-title {
  color: var(--kv-amber);
}
.kv-track-artist {
  font-size: 12px;
  color: var(--kv-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.kv-track-time {
  flex-shrink: 0;
  font-size: 13px;
  color: var(--kv-text-sec);
  font-variant-numeric: tabular-nums;
}

.kv-pl-create {
  display: flex;
  gap: 8px;
  margin-bottom: 6px;
  flex-shrink: 0;
}
.kv-pl-create input {
  flex: 1 1 auto;
  height: 26px;
}
.kv-pl-create button {
  min-width: 72px;
  width: auto;
  padding: 0 12px;
  height: 26px;
}
.kv-list-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 28px;
  padding: 0 12px;
  cursor: pointer;
  gap: 8px;
}
.kv-list-row:hover { background: rgba(255, 255, 255, 0.047); }
.kv-list-row.is-selected {
  background: var(--kv-row-active);
  box-shadow: inset 3px 0 0 var(--kv-accent);
  color: var(--kv-amber);
}
.kv-list-row-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kv-list-row-count {
  color: var(--kv-text-muted);
  font-variant-numeric: tabular-nums;
  flex-shrink: 0;
}
.kv-empty-hint {
  font-size: 14px;
  color: var(--kv-text-muted);
  padding: 6px 2px;
}
`;
