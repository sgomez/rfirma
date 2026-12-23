#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
gate="$root/scripts/check-macos-floor.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# macho NAME COMMAND MINOS: a 64-bit arm64 Mach-O whose only load command is COMMAND (build or version-min)
macho() {
    python3 - "$work/$1" "$2" "$3" <<'PY'
import struct, sys
path, command, minos = sys.argv[1], sys.argv[2], sys.argv[3]
major, minor = (int(part) for part in minos.split("."))
encoded = (major << 16) | (minor << 8)
if command == "build":
    load = struct.pack("<6I", 0x32, 24, 1, encoded, encoded, 0)
else:
    load = struct.pack("<4I", 0x24, 16, encoded, encoded)
header = struct.pack("<7I", 0xFEEDFACF, 0x0100000C, 0, 6, 1, len(load), 0) + struct.pack("<I", 0)
with open(path, "wb") as out:
    out.write(header + load)
PY
    printf '%s\n' "$work/$1"
}

at_floor="$(macho at_floor build 15.4)"
below="$(macho below build 11.0)"
above="$(macho above build 26.0)"
legacy_above="$(macho legacy_above version-min 26.0)"
printf 'not a Mach-O' >"$work/not_macho"

if ! "$gate" "$at_floor" 15.4 >"$work/out" 2>&1; then
    echo "FALLO (minos igual al suelo): la puerta lo rechaza" >&2
    cat "$work/out" >&2
    exit 1
fi

if ! "$gate" "$below" 15.4 >"$work/out" 2>&1; then
    echo "FALLO (minos por debajo): la puerta lo rechaza" >&2
    cat "$work/out" >&2
    exit 1
fi

if "$gate" "$above" 15.4 >"$work/out" 2>&1; then
    echo "FALLO (minos por encima): la puerta lo acepta" >&2
    exit 1
fi
if ! grep -q '26.0' "$work/out"; then
    echo "FALLO (minos por encima): la salida no nombra el minos" >&2
    cat "$work/out" >&2
    exit 1
fi

if "$gate" "$legacy_above" 15.4 >"$work/out" 2>&1; then
    echo "FALLO (LC_VERSION_MIN_MACOSX por encima): la puerta lo acepta" >&2
    exit 1
fi

if "$gate" "$work/not_macho" 15.4 >"$work/out" 2>&1; then
    echo "FALLO (no es Mach-O): la puerta lo acepta" >&2
    exit 1
fi
