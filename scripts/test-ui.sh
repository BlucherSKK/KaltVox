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

tsc -p ui/tsconfig.json --noEmit
tsc -p ui/tsconfig.test.json --noEmit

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

rm -rf ui/dist/tests
mkdir -p ui/dist/tests

test_bundles=()
for src in ui/tests/*.test.ts; do
    base="$(basename "${src}" .test.ts)"
    out="ui/dist/tests/${base}.test.mjs"
    "${ESBUILD[@]}" "${src}" \
        --bundle \
        --platform=node \
        --format=esm \
        --target=node20 \
        --outfile="${out}"
    test_bundles+=("${out}")
done

node --test "${test_bundles[@]}"

./scripts/build-ui.sh
node --check ui/dist/ui.js

tsc -p ui-neo/tsconfig.json --noEmit
tsc -p ui-neo/tsconfig.test.json --noEmit

rm -rf ui-neo/dist/tests
mkdir -p ui-neo/dist/tests

neo_test_bundles=()
for src in ui-neo/tests/*.test.ts; do
    base="$(basename "${src}" .test.ts)"
    out="ui-neo/dist/tests/${base}.test.mjs"
    "${ESBUILD[@]}" "${src}" \
        --bundle \
        --platform=node \
        --format=esm \
        --target=node20 \
        --outfile="${out}"
    neo_test_bundles+=("${out}")
done

node --test "${neo_test_bundles[@]}"

./scripts/build-ui.sh --neo
node --check ui-neo/dist/ui.js
