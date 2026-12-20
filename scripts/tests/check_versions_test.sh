#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
guard="$root/scripts/check-versions.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

tree() {
    local dir="$work/$1"
    mkdir -p "$dir/.github/workflows" "$dir/scripts" "$dir/rfirma-native-bridge/testbench/reference-signer"
    printf '%s\n' '[tools]' 'java = "graalvm-community-innovation-25.0.4.1"' 'node = "24.22.2"' 'maven = "3.9.12"' \
        'rust = { version = "1.99.0", components = "clippy" }' 'ruff = "0.16.6"' \
        '"cargo:cargo-llvm-cov" = "latest"' '' '[settings]' 'lockfile = true' >"$dir/mise.toml"
    printf 'autofirma_version := `sed -n p rfirma-native-bridge/pom.xml`\n' >"$dir/justfile"
    printf 'env:\n  Y: 10.16.6\n  Z: 0.16.60\n  W: 24\n' >"$dir/.github/workflows/ci.yml"
    printf 'echo "autoscript-$autofirma.js"\n' >"$dir/scripts/a.sh"
    local pom
    for pom in rfirma-native-bridge/pom.xml rfirma-native-bridge/testbench/reference-signer/pom.xml; do
        printf '<properties>\n    <autofirma.version>1.9.2</autofirma.version>\n</properties>\n' >"$dir/$pom"
    done
    printf '%s\n' "$dir"
}

passes() {
    local case="$1" dir="$2"
    if ! "$guard" "$dir" >"$work/out" 2>&1; then
        echo "FALLO ($case): la guarda rechaza un arbol coherente" >&2
        cat "$work/out" >&2
        exit 1
    fi
}

fails_naming() {
    local case="$1" dir="$2" expected="$3"
    if "$guard" "$dir" >"$work/out" 2>&1; then
        echo "FALLO ($case): la guarda deja pasar el arbol" >&2
        exit 1
    fi
    if ! grep -qF -- "$expected" "$work/out"; then
        echo "FALLO ($case): esperaba '$expected' en" >&2
        cat "$work/out" >&2
        exit 1
    fi
}

passes "arbol coherente" "$(tree ok)"

dir="$(tree workflow)"
printf '        run: pipx install "ruff==0.16.6"\n' >>"$dir/.github/workflows/ci.yml"
fails_naming "literal en un workflow" "$dir" ".github/workflows/ci.yml:5:"

dir="$(tree etiqueta)"
printf 'url="https://example.org/v1.9.2/autoscript.js"\n' >>"$dir/scripts/a.sh"
fails_naming "etiqueta en un script" "$dir" "literal de autofirma.version"

dir="$(tree nombre)"
printf 'destino="autoscript-1.9.2.js"\n' >>"$dir/justfile"
fails_naming "version dentro de un nombre de fichero" "$dir" "justfile:2:"

dir="$(tree pom)"
sed -i 's/1\.9\.2/1.9.1/' "$dir/rfirma-native-bridge/testbench/reference-signer/pom.xml"
fails_naming "pom desincronizado" "$dir" "reference-signer/pom.xml: autofirma.version vale '1.9.1'"

dir="$(tree graalvm)"
printf '        run: echo "jdk-25.0.4.1"\n' >>"$dir/.github/workflows/ci.yml"
fails_naming "version de una herramienta con prefijo de distribucion" "$dir" "literal de java"

dir="$(tree tabla)"
printf '        toolchain: 1.99.0\n' >>"$dir/.github/workflows/ci.yml"
fails_naming "version dentro de una tabla de mise.toml" "$dir" "literal de rust"

dir="$(tree maven)"
printf 'maven := "mvn 3.9.12"\n' >>"$dir/justfile"
fails_naming "version de Maven fuera de mise.toml" "$dir" "literal de maven"

dir="$(tree otro-gestor)"
printf 'ruff 0.16.6\n' >"$dir/.tool-versions"
fails_naming "fichero de versiones de otro gestor" "$dir" ".tool-versions: las herramientas se fijan en mise.toml"

dir="$(tree corepack)"
mkdir -p "$dir/app"
printf '{\n  "packageManager": "pnpm@11.25.0"\n}\n' >"$dir/app/package.json"
fails_naming "pnpm fijado en un package.json" "$dir" "app/package.json: packageManager"

echo "check-versions: correcto"
