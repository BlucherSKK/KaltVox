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

check=0
neo=0
for arg in "$@"; do
    case "${arg}" in
        --check)
            check=1
            ;;
        --neo)
            neo=1
            ;;
        *)
            echo "error: unknown flag '${arg}' (expected --check or --neo)" >&2
            exit 1
            ;;
    esac
done

if [ "${neo}" -eq 1 ]; then
    tsconfig="ui-neo/tsconfig.json"
    entry="ui-neo/src/main.ts"
    outdir="ui-neo/dist"
else
    tsconfig="ui/tsconfig.json"
    entry="ui/src/main.ts"
    outdir="ui/dist"
fi

if [ "${check}" -eq 1 ]; then
    tsc -p "${tsconfig}" --noEmit
fi

mkdir -p "${outdir}"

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

"${ESBUILD[@]}" "${entry}" \
    --bundle \
    --minify \
    --format=iife \
    --target=es2022 \
    --outfile="${outdir}/ui.js"
