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
cd "$(dirname "$0")"

neo=0
features="testui"
cargo_args=()
while [ "$#" -gt 0 ]; do
    case "$1" in
        --neo)
            neo=1
            ;;
        --features)
            shift
            if [ "$#" -eq 0 ]; then
                echo "error: --features requires an argument" >&2
                exit 1
            fi
            features="${features} $1"
            ;;
        --features=*)
            features="${features} ${1#--features=}"
            ;;
        *)
            cargo_args+=("$1")
            ;;
    esac
    shift
done

if [ "${neo}" -eq 1 ]; then
    ./scripts/build-ui.sh --neo
    export KALTVOX_UI_JS="${PWD}/ui-neo/dist/ui.js"
else
    ./scripts/build-ui.sh
    unset KALTVOX_UI_JS
fi

exec cargo run --features "${features}" "${cargo_args[@]}"
