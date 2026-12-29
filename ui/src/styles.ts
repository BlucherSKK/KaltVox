// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import { BASE_CSS } from "./styles/base";
import { LAYOUT_CSS } from "./styles/layout";
import { LIST_CSS } from "./styles/list";
import { OVERLAYS_CSS } from "./styles/overlays";

export function injectStyles(): void {
  if (document.getElementById("kaltvox-styles")) return;
  const style = document.createElement("style");
  style.id = "kaltvox-styles";
  style.textContent = BASE_CSS + LAYOUT_CSS + LIST_CSS + OVERLAYS_CSS;
  document.head.appendChild(style);
}
