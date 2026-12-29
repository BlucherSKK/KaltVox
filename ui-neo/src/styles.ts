// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { BASE_CSS } from "./styles/base";
import { OVERLAYS_CSS } from "./styles/overlays";
import { SHELL_CSS } from "./styles/shell";
import { VIEWS_CSS } from "./styles/views";

const STYLE_TEXT = `${BASE_CSS}\n${SHELL_CSS}\n${VIEWS_CSS}\n${OVERLAYS_CSS}`;

let injected = false;

export function injectStyles(): void {
  if (injected) return;
  injected = true;
  const style = document.createElement("style");
  style.textContent = STYLE_TEXT;
  document.head.appendChild(style);
}
