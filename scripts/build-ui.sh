#!/usr/bin/env bash
# Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# This file is part of KaltVox.
#
# KaltVox is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# KaltVox is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with KaltVox. If not, see <https://www.gnu.org/licenses/>.

set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--check" ]; then
    tsc -p ui/tsconfig.json --noEmit
fi

mkdir -p ui/dist

if command -v esbuild >/dev/null 2>&1; then
    ESBUILD=(esbuild)
elif command -v npx >/dev/null 2>&1; then
    ESBUILD=(npx --no-install esbuild)
elif command -v bun >/dev/null 2>&1; then
    ESBUILD=(bun x esbuild)
else
    echo "error: esbuild not found in PATH" >&2
    exit 1
fi

"${ESBUILD[@]}" ui/src/main.ts \
    --bundle \
    --minify \
    --format=iife \
    --target=es2022 \
    --outfile=ui/dist/ui.js
