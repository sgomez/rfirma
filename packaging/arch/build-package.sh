#!/usr/bin/env bash
# Hace el paquete de Arch con el contenido de un .deb ya construido, sin compilar nada (ADR-0004).
#
# Uso: packaging/arch/build-package.sh <paquete.deb> <directorio de salida>
set -euo pipefail

if [ "$#" -ne 2 ] || [ ! -f "$1" ] || [ ! -d "$2" ]; then
    echo "uso: packaging/arch/build-package.sh <paquete.deb> <directorio de salida>" >&2
    exit 2
fi
deb="$1"
out="$2"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

lab="$(mktemp -d)"
trap 'rm -rf "$lab"' EXIT

VERSION="$(dpkg-deb -f "$deb" Version)"
if [[ "$VERSION" == *[-~]* ]]; then
    echo "una candidata no produce paquete de Arch: $VERSION" >&2
    exit 1
fi

dpkg-deb -e "$deb" "$lab/control"
scripts="$(find "$lab/control" -type f ! -name control ! -name md5sums ! -name conffiles -printf '%f ')"
if [ -n "$scripts" ]; then
    echo "el .deb trae ${scripts% }, que el paquete de Arch no traslada" >&2
    exit 1
fi

PAYLOAD="$lab/payload"
mkdir "$PAYLOAD"
dpkg-deb -x "$deb" "$PAYLOAD"
MAINTAINER="$(dpkg-deb -f "$deb" Maintainer)"
SOURCE_DATE_EPOCH="$(stat -c %Y "$PAYLOAD/usr/bin/rfirma")"
export VERSION PAYLOAD MAINTAINER SOURCE_DATE_EPOCH

nfpm package --config "$here/nfpm.yaml" --packager archlinux --target "$out/"
