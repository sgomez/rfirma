#!/usr/bin/env bash
# Prueba el repositorio de Arch ya publicado, si la última Release estable trae paquete de Arch.
#
# Uso: packaging/arch/verify-published.sh <huella>
# Necesita GH_TOKEN.
set -euo pipefail

fingerprint="${1:?uso: packaging/arch/verify-published.sh <huella>}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

release="$(mktemp -d)"
trap 'rm -rf "$release"' EXIT
# Sin etiqueta, gh baja de la última Release que no es candidata ni borrador.
gh release download --pattern paquetes.json --dir "$release"

if [ -z "$("$root/scripts/packages-manifest.sh" files "$release" arch)" ]; then
    echo "La última Release estable no trae paquete de Arch: no hay nada que probar."
    exit 0
fi

"$root/packaging/arch/verify-install.sh" https://rfirma.com "$fingerprint"
