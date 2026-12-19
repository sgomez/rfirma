#!/usr/bin/env bash
# Guarda de versiones (ADR-0053): las herramientas solo en mise.toml, la AutoFirma solo en los pom.
#
# Uso: check-versions.sh [raiz]
set -euo pipefail

root="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
cd "$root"

config=mise.toml
pom=rfirma-native-bridge/pom.xml
other_poms=(rfirma-native-bridge/testbench/reference-signer/pom.xml)
stray_pins=(.tool-versions .nvmrc .node-version rust-toolchain rust-toolchain.toml)
failures=0

fail() {
    echo "$*" >&2
    failures=$((failures + 1))
}

tooling_files() {
    local f
    for f in justfile lefthook.yml packaging/repo/Dockerfile; do
        [ ! -f "$f" ] || echo "$f"
    done
    [ ! -d .github ] || find .github -type f
    find scripts rfirma-native-bridge/testbench -maxdepth 1 -name '*.sh' 2>/dev/null || true
}

literal_pattern() {
    printf '(^|[^0-9.])%s(\\.?[^0-9.]|$)' "$(printf '%s' "$1" | sed 's/\./\\./g')"
}

# `herramienta version` de cada linea de [tools] con una version de al menos dos componentes.
pinned_tools() {
    awk '
        /^\[/ { inside = ($0 == "[tools]"); next }
        inside && /=/ {
            name = $0; sub(/[[:space:]]*=.*/, "", name); gsub(/"/, "", name)
            value = $0; sub(/^[^=]*=[[:space:]]*/, "", value)
            if (value ~ /^\{/) { if (!match(value, /version[[:space:]]*=[[:space:]]*"[^"]*"/)) next; value = substr(value, RSTART, RLENGTH); sub(/^[^"]*"/, "", value) }
            else sub(/^"/, "", value)
            sub(/".*/, "", value)
            sub(/^[a-z-]*-/, "", value)
            if (value ~ /^[0-9]+(\.[0-9]+)+$/) print name, value
        }
    ' "$config"
}

forbid_literal() {
    local name="$1" value="$2" source="$3" hit
    [ -n "$files" ] || return 0
    while IFS= read -r hit; do
        fail "$hit"
        fail "    literal de $name: se lee de $source"
    done < <(printf '%s\n' "$files" | xargs grep -nE "$(literal_pattern "$value")" /dev/null || true)
}

if [ ! -f "$config" ]; then
    echo "falta $config" >&2
    exit 1
fi
for stray in "${stray_pins[@]}"; do
    [ ! -e "$stray" ] || fail "$stray: las herramientas se fijan en $config"
done
while IFS= read -r manifest; do
    fail "$manifest: packageManager fija pnpm fuera de $config"
done < <(find . \( -name node_modules -o -name target -o -name .git -o -name .claude \) -prune -o -name package.json -print |
    xargs -r grep -l '"packageManager"' || true)

files="$(tooling_files | sort)"
while read -r name value; do
    forbid_literal "$name" "$value" "$config"
done < <(pinned_tools)

autofirma="$(sed -n 's:.*<autofirma.version>\(.*\)</autofirma.version>.*:\1:p' "$pom" 2>/dev/null || true)"
if [ -z "$autofirma" ]; then
    fail "$pom no fija autofirma.version"
else
    forbid_literal autofirma.version "$autofirma" "$pom"
fi
for other in "${other_poms[@]}"; do
    if [ ! -f "$other" ]; then
        fail "falta $other"
        continue
    fi
    default="$(sed -n 's:.*<autofirma.version>\(.*\)</autofirma.version>.*:\1:p' "$other")"
    [ "$default" = "$autofirma" ] ||
        fail "$other: autofirma.version vale '$default' y $pom fija '$autofirma'"
done

[ "$failures" -eq 0 ] || exit 1
echo "OK  versiones fijadas: las herramientas solo en $config, y los pom con AutoFirma $autofirma"
