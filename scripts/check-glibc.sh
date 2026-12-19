#!/usr/bin/env bash
set -euo pipefail

file="$1"
suelo="${2:-2.34}"
solo_obligatorias="${3:-}"
if [ ! -f "$file" ]; then
    echo "no existe $file; construyelo antes (just native, just bundle)" >&2
    exit 1
fi

# Una linea por referencia: "<version> <simbolo>"; las debiles no cuentan si se pide.
referencias="$(objdump -T "$file" | awk -v solo="$solo_obligatorias" '
    match($0, /\(GLIBC_[0-9.]+\)/) {
        if (solo != "" && $2 == "w") next
        print substr($0, RSTART + 7, RLENGTH - 8), $NF
    }' | sort -V)"
if [ -z "$referencias" ]; then
    echo "objdump no encontro ningun simbolo GLIBC_* en $file" >&2
    exit 1
fi
maximo="$(printf '%s\n' "$referencias" | tail -1 | cut -d' ' -f1)"
echo "GLIBC_* maximo en $file: $maximo (suelo prometido: $suelo)"
mayor="$(printf '%s\n%s\n' "$suelo" "$maximo" | sort -V | tail -1)"
if [ "$mayor" != "$suelo" ]; then
    echo "SUBE el suelo de glibc: $maximo > $suelo" >&2
    printf '%s\n' "$referencias" | awk -v suelo="$suelo" '
        { cmd = "printf \"%s\\n%s\\n\" " suelo " " $1 " | sort -V | tail -1"
          cmd | getline mayor; close(cmd)
          if (mayor != suelo) print "  GLIBC_" $1 " " $2 > "/dev/stderr" }'
    echo "revisa docs/research/glibc-libreria-nativa.md; si el suelo ha" >&2
    echo "subido de verdad, sube el pin de esta receta a la vez" >&2
    exit 1
fi
echo "OK  dentro del suelo prometido"
