// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

export const BASE_CSS = `
:root {
  --neo-canvas: #000000;
  --neo-surface: #121212;
  --neo-elevated: #181818;
  --neo-menu-bg: #282828;
  --neo-hover: #242424;
  --neo-active: #2a2a2a;
  --neo-border: rgba(255, 255, 255, 0.08);
  --neo-border-strong: rgba(255, 255, 255, 0.16);
  --neo-text: #ffffff;
  --neo-text-sec: #b3b3b3;
  --neo-text-muted: #727272;
  --neo-accent: #1ed760;
  --neo-accent-dim: #1db954;
  --neo-accent-dark: #0d5430;
  --neo-accent-hover: #3be477;
  --neo-accent-light: #79f5a4;
  --neo-accent-rgb: 30, 215, 96;
  --neo-accent-glow: rgba(30, 215, 96, 0.28);
  --neo-accent-ink: #000000;
  --neo-danger: #f15e6c;
  --neo-danger-bg: #c93b4b;
  --neo-ambient-rgb: 30, 122, 72;
  --neo-ease-out: cubic-bezier(0.22, 1, 0.36, 1);
  --neo-ease-spring: cubic-bezier(0.34, 1.56, 0.64, 1);
  --neo-radius-card: 8px;
  --neo-radius-sm: 4px;
  --neo-radius-md: 6px;
  --neo-radius-lg: 12px;
  --neo-radius-pill: 9999px;
}

@keyframes neo-fade-up {
  from { opacity: 0; transform: translateY(10px); }
  to { opacity: 1; transform: translateY(0); }
}

@keyframes neo-pop {
  from { opacity: 0; transform: scale(0.95) translateY(6px); }
  to { opacity: 1; transform: scale(1) translateY(0); }
}

@keyframes neo-scrim-in {
  from { opacity: 0; }
  to { opacity: 1; }
}

@keyframes neo-shimmer {
  0% { background-position: -200% 0; }
  100% { background-position: 200% 0; }
}

@keyframes neo-eq-1 {
  0%, 100% { transform: scaleY(0.32); }
  50% { transform: scaleY(1); }
}
@keyframes neo-eq-2 {
  0%, 100% { transform: scaleY(0.92); }
  50% { transform: scaleY(0.28); }
}
@keyframes neo-eq-3 {
  0%, 100% { transform: scaleY(0.45); }
  35% { transform: scaleY(0.98); }
  70% { transform: scaleY(0.22); }
}

*, *::before, *::after {
  box-sizing: border-box;
}

html, body, #app {
  margin: 0;
  padding: 0;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: transparent !important;
  color: var(--neo-text);
  font-family: "Inter", "Cantarell", "Noto Sans", "Segoe UI", system-ui, sans-serif;
  font-size: 14px;
  -webkit-font-smoothing: antialiased;
  user-select: none;
  -webkit-user-select: none;
}
#app {
  position: relative;
  border-radius: var(--kv-window-radius, 0px);
  clip-path: inset(0 round var(--kv-window-radius, 0px));
}
html::after {
  content: "";
  position: fixed;
  inset: 0;
  border-radius: var(--kv-window-radius, 0px);
  box-shadow: inset 0 0 0 var(--kv-window-border-width, 0px) var(--kv-window-border-color, transparent);
  pointer-events: none;
  z-index: 100000;
}
html.is-maximized,
html.is-maximized #app {
  border-radius: 0;
  clip-path: none;
}
html.is-maximized::after {
  inset: 0;
  border-radius: 0;
  box-shadow: none;
}

input, textarea {
  user-select: text;
  -webkit-user-select: text;
  font-family: inherit;
  font-size: 13px;
  color: var(--neo-text);
  background: #242424;
  border: 1px solid var(--neo-border);
  border-radius: var(--neo-radius-md);
  padding: 7px 10px;
  outline: none;
  transition: border-color 150ms ease, background 150ms ease, box-shadow 150ms ease;
}

input::placeholder, textarea::placeholder {
  color: var(--neo-text-muted);
}

input:hover, textarea:hover {
  background: #2a2a2a;
}

input:focus, textarea:focus {
  background: #2a2a2a;
  border-color: rgba(255, 255, 255, 0.35);
  box-shadow: 0 0 0 2px rgba(var(--neo-accent-rgb), 0.22);
}

::-webkit-scrollbar {
  width: 10px;
  height: 10px;
}
::-webkit-scrollbar-track {
  background: transparent;
}
::-webkit-scrollbar-thumb {
  background: rgba(255, 255, 255, 0.16);
  border: 2px solid transparent;
  background-clip: padding-box;
  border-radius: 9999px;
  min-height: 28px;
}
::-webkit-scrollbar-thumb:hover {
  background: rgba(255, 255, 255, 0.3);
  border: 2px solid transparent;
  background-clip: padding-box;
}
::-webkit-scrollbar-thumb:active {
  background: rgba(255, 255, 255, 0.45);
  border: 2px solid transparent;
  background-clip: padding-box;
}

.neo-resize-handle {
  position: fixed;
  z-index: 9999;
}
.neo-resize-n { top: 0; left: 14px; right: 14px; height: 5px; cursor: ns-resize; }
.neo-resize-s { bottom: 0; left: 14px; right: 14px; height: 5px; cursor: ns-resize; }
.neo-resize-w { left: 0; top: 14px; bottom: 14px; width: 5px; cursor: ew-resize; }
.neo-resize-e { right: 0; top: 14px; bottom: 14px; width: 5px; cursor: ew-resize; }
.neo-resize-nw { top: 0; left: 0; width: 9px; height: 9px; cursor: nwse-resize; }
.neo-resize-ne { top: 0; right: 0; width: 9px; height: 9px; cursor: nesw-resize; }
.neo-resize-sw { bottom: 0; left: 0; width: 9px; height: 9px; cursor: nesw-resize; }
.neo-resize-se { bottom: 0; right: 0; width: 9px; height: 9px; cursor: nwse-resize; }

.neo-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 34px;
  padding: 0 18px;
  border-radius: var(--neo-radius-pill);
  border: 1px solid rgba(255, 255, 255, 0.14);
  background: rgba(255, 255, 255, 0.06);
  color: var(--neo-text);
  font-family: inherit;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: transform 160ms var(--neo-ease-spring), background 140ms ease, border-color 140ms ease, color 140ms ease;
}
.neo-btn:hover {
  background: rgba(255, 255, 255, 0.12);
  border-color: rgba(255, 255, 255, 0.28);
  transform: scale(1.02);
}
.neo-btn:active {
  transform: scale(0.97);
}
.neo-btn:disabled {
  opacity: 0.45;
  cursor: default;
  transform: none;
}

.neo-btn-primary {
  background: var(--neo-accent);
  border-color: transparent;
  color: var(--neo-accent-ink);
  font-weight: 700;
}
.neo-btn-primary:hover {
  background: var(--neo-accent-hover);
  border-color: transparent;
  color: var(--neo-accent-ink);
}

.neo-btn-ghost {
  background: transparent;
  border-color: transparent;
  color: var(--neo-text-sec);
}
.neo-btn-ghost:hover {
  background: rgba(255, 255, 255, 0.08);
  border-color: transparent;
  color: var(--neo-text);
}

.neo-btn-danger {
  background: rgba(241, 94, 108, 0.14);
  border-color: rgba(241, 94, 108, 0.4);
  color: var(--neo-danger);
}
.neo-btn-danger:hover {
  background: var(--neo-danger-bg);
  border-color: var(--neo-danger-bg);
  color: #ffffff;
}

.neo-icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--neo-text-sec);
  cursor: pointer;
  flex-shrink: 0;
  position: relative;
  transition: background 140ms ease, color 140ms ease, transform 150ms var(--neo-ease-spring);
}
.neo-icon-btn:hover {
  background: rgba(255, 255, 255, 0.1);
  color: var(--neo-text);
  transform: scale(1.06);
}
.neo-icon-btn:active {
  transform: scale(0.92);
}
.neo-icon-btn:disabled {
  opacity: 0.32;
  cursor: default;
  transform: none;
  background: transparent;
}
.neo-icon-btn.is-active {
  color: var(--neo-accent);
}
.neo-icon-btn.is-active::after {
  content: "";
  position: absolute;
  bottom: 2px;
  left: 50%;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--neo-accent);
  transform: translateX(-50%);
}

.neo-eq {
  display: inline-flex;
  align-items: flex-end;
  justify-content: center;
  gap: 2px;
  width: 14px;
  height: 14px;
}
.neo-eq i {
  display: block;
  width: 3px;
  height: 100%;
  border-radius: 2px;
  background: var(--neo-accent);
  transform-origin: bottom center;
}
.neo-eq i:nth-child(1) { animation: neo-eq-1 0.85s ease-in-out infinite; }
.neo-eq i:nth-child(2) { animation: neo-eq-2 0.72s ease-in-out infinite; }
.neo-eq i:nth-child(3) { animation: neo-eq-3 0.96s ease-in-out infinite; }
.neo-eq.is-paused i {
  animation-play-state: paused;
  transform: scaleY(0.28);
}

.neo-skeleton {
  background: linear-gradient(90deg, #1d1d1d 25%, #2a2a2a 50%, #1d1d1d 75%);
  background-size: 200% 100%;
  animation: neo-shimmer 1.6s ease-in-out infinite;
  border-radius: var(--neo-radius-sm);
}

.neo-fade-in-img {
  opacity: 0;
}
.neo-fade-in-img.is-loaded {
  opacity: 1;
}

.kv-boot-error {
  box-sizing: border-box;
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 32px;
  text-align: center;
  gap: 12px;
  background: var(--neo-canvas);
}

@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0.001ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.001ms !important;
  }
}
`;
