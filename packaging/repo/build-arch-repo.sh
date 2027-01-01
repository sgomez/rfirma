#!/usr/bin/env bash
# Firma los paquetes de Arch de un directorio y genera allí el índice firmado del repositorio (ADR-0015).
#
# Uso: packaging/repo/build-arch-repo.sh <directorio> <huella | SIN-FIRMA-SOLO-PRUEBAS> <paquete>...
#   <paquete>  nombre dentro del directorio, de la versión más antigua a la más nueva
#
# Variables: GPG_PASSPHRASE_FILE, como en build-tree.sh.
set -euo pipefail

if [ "$#" -lt 3 ] || [ ! -d "$1" ]; then
    echo "uso: packaging/repo/build-arch-repo.sh <directorio> <huella> <paquete>..." >&2
    exit 2
fi
fingerprint="$2"
cd "$1"
shift 2

# Pacman no admite la firma en armadura.
sign() {
    [ "$fingerprint" != "SIN-FIRMA-SOLO-PRUEBAS" ] || return 0
    local args=(--batch --yes --local-user "$fingerprint")
    if [ -n "${GPG_PASSPHRASE_FILE:-}" ]; then
        args+=(--pinentry-mode loopback --passphrase-file "$GPG_PASSPHRASE_FILE")
    fi
    gpg "${args[@]}" --no-armor --detach-sign --output "$1.sig" "$1"
}

for package in "$@"; do
    sign "$package"
done

# El índice de pacman guarda una sola versión por paquete: la última que se añade.
repo-add --quiet rfirma.db.tar.gz "$@"
for index in db files; do
    # `repo-add` deja `rfirma.db` como enlace; se sirve el fichero.
    mv -f "rfirma.$index.tar.gz" "rfirma.$index"
    sign "rfirma.$index"
done
