#!/usr/bin/env bash
# Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail

NEO_JS="/usr/share/kaltvox/styles/neo/ui.js"
CFG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/kaltvox"
TARGET_JS="${CFG_DIR}/ui.js"
BACKUP_JS="${CFG_DIR}/ui.js.pre-neo.bak"

if [ "${1:-}" = "--restore" ]; then
    if [ -f "${BACKUP_JS}" ]; then
        mv -f "${BACKUP_JS}" "${TARGET_JS}"
        echo "Restored previous KaltVox UI to ${TARGET_JS}."
    else
        rm -f "${TARGET_JS}"
        echo "Removed ${TARGET_JS}. KaltVox will regenerate the default UI on next launch."
    fi
    exit 0
fi

if [ ! -f "${NEO_JS}" ]; then
    echo "error: ${NEO_JS} not found" >&2
    exit 1
fi

mkdir -p "${CFG_DIR}"
if [ -f "${TARGET_JS}" ] && [ ! -f "${BACKUP_JS}" ] && ! cmp -s "${TARGET_JS}" "${NEO_JS}"; then
    cp -p "${TARGET_JS}" "${BACKUP_JS}"
fi
cp -f "${NEO_JS}" "${TARGET_JS}"
echo "Applied KaltVox Neo style to ${TARGET_JS}."
