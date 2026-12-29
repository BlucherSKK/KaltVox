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

./scripts/build-ui.sh

features="testui"
cargo_args=()
while [ "$#" -gt 0 ]; do
    case "$1" in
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

exec cargo run --features "${features}" "${cargo_args[@]}"
