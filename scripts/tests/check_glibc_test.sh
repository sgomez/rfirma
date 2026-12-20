#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
gate="$root/scripts/check-glibc.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cat >"$work/stub.map" <<'MAP'
GLIBC_2.30 { global: old_call; };
GLIBC_2.39 { global: floor_call; weak_floor; } GLIBC_2.30;
GLIBC_2.40 { global: high_call; weak_high; } GLIBC_2.39;
MAP
printf 'void old_call(void){}\nvoid floor_call(void){}\nvoid weak_floor(void){}\nvoid high_call(void){}\nvoid weak_high(void){}\n' >"$work/stub.c"
gcc -shared -fPIC -Wl,--version-script="$work/stub.map" -o "$work/libstub.so" "$work/stub.c"

# executable CALLS... ; prefix a name with "weak:" to link it as a weak reference
elf() {
    local out="$work/$1" src="$work/$1.c" call
    shift
    : >"$src"
    for call in "$@"; do
        case "$call" in
        weak:*) printf 'extern void %s(void) __attribute__((weak));\n' "${call#weak:}" >>"$src" ;;
        *) printf 'extern void %s(void);\n' "$call" >>"$src" ;;
        esac
    done
    printf 'int main(void){\n' >>"$src"
    for call in "$@"; do printf '    %s();\n' "${call#weak:}" >>"$src"; done
    printf '    return 0;\n}\n' >>"$src"
    gcc -o "$out" "$src" -L"$work" -lstub -Wl,-rpath,"$work"
    printf '%s\n' "$out"
}

at_floor="$(elf at_floor old_call floor_call)"
strong_above="$(elf strong_above floor_call high_call)"
weak_above="$(elf weak_above floor_call weak:weak_high)"

if ! "$gate" "$at_floor" 2.39 obligatorias >"$work/out" 2>&1; then
    echo "FALLO (maximo igual al suelo): la puerta lo rechaza" >&2
    cat "$work/out" >&2
    exit 1
fi

if "$gate" "$strong_above" 2.39 obligatorias >"$work/out" 2>&1; then
    echo "FALLO (obligatoria por encima): la puerta lo acepta" >&2
    exit 1
fi
if ! grep -q 'high_call' "$work/out"; then
    echo "FALLO (obligatoria por encima): la salida no nombra el simbolo" >&2
    cat "$work/out" >&2
    exit 1
fi

if ! "$gate" "$weak_above" 2.39 obligatorias >"$work/out" 2>&1; then
    echo "FALLO (debil por encima): la puerta la cuenta" >&2
    cat "$work/out" >&2
    exit 1
fi

if "$gate" "$weak_above" 2.39 >"$work/out" 2>&1; then
    echo "FALLO (biblioteca): una referencia debil por encima deberia contar" >&2
    exit 1
fi
