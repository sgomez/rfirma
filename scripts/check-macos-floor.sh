#!/usr/bin/env bash
set -euo pipefail

file="$1"
suelo="$2"
[[ "$suelo" == *.*.* ]] || suelo="$suelo.0"
if [ ! -f "$file" ]; then
    echo "no existe $file" >&2
    exit 1
fi

minos="$(python3 - "$file" <<'PY'
import struct, sys
LC_BUILD_VERSION, LC_VERSION_MIN_MACOSX = 0x32, 0x24
with open(sys.argv[1], "rb") as f:
    data = f.read()
if len(data) < 32 or struct.unpack_from("<I", data)[0] != 0xFEEDFACF:
    sys.exit("no es un Mach-O de 64 bits")
ncmds = struct.unpack_from("<I", data, 16)[0]
offset = 32
for _ in range(ncmds):
    cmd, size = struct.unpack_from("<2I", data, offset)
    if cmd in (LC_BUILD_VERSION, LC_VERSION_MIN_MACOSX):
        field = offset + (12 if cmd == LC_BUILD_VERSION else 8)
        version = struct.unpack_from("<I", data, field)[0]
        print(f"{version >> 16}.{(version >> 8) & 0xFF}.{version & 0xFF}")
        sys.exit(0)
    offset += size
sys.exit("sin LC_BUILD_VERSION ni LC_VERSION_MIN_MACOSX")
PY
)" || { echo "no se puede leer el minos de $file" >&2; exit 1; }

echo "minos de $file: $minos (suelo prometido: $suelo)"
mayor="$(printf '%s\n%s\n' "$suelo" "$minos" | sort -V | tail -1)"
if [ "$mayor" != "$suelo" ]; then
    echo "SUBE el suelo de macOS: $file exige $minos > $suelo (minimumSystemVersion)" >&2
    exit 1
fi
echo "OK  dentro del suelo prometido"
