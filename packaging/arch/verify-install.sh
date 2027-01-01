#!/usr/bin/env bash
# Instala el paquete en un contenedor de Arch actualizado y comprueba que arranca con solo sus dependencias declaradas.
#
# Uso: packaging/arch/verify-install.sh <paquete.pkg.tar.zst>
set -euo pipefail

package="$(realpath "${1:?uso: packaging/arch/verify-install.sh <paquete.pkg.tar.zst>}")"
[ -f "$package" ] || { echo "no existe $package" >&2; exit 2; }

podman run --rm --interactive --pull newer --volume "$package:/mnt/${package##*/}:ro" \
    docker.io/library/archlinux:latest bash -s -- "/mnt/${package##*/}" <<'CONTAINER'
set -euo pipefail
pacman -Syu --noconfirm --noprogressbar --disable-sandbox < /dev/null
pacman -U --noconfirm --noprogressbar --disable-sandbox "$1" < /dev/null

missing="$(pacman -Qlq rfirma | while read -r file; do
    [ -f "$file" ] || continue
    [ "$(head -c 4 "$file" | tr -d '\0')" = $'\x7fELF' ] || continue
    ldd "$file" 2> /dev/null | sed -n "s|^[[:space:]]*\(.* => not found\)|$file: \1|p"
done)"
if [ -n "$missing" ]; then
    printf 'bibliotecas sin resolver:\n%s\n' "$missing" >&2
    exit 1
fi
echo "OK  ninguna biblioteca sin resolver"

# --version solo localiza la biblioteca nativa; quien la carga es --debug-info.
version="$(rfirma --version)"
echo "$version"
grep -qF 'lib: /usr/lib/rfirma/librfirma_crypto.so' <<< "$version" || { echo "--version no encuentra la biblioteca nativa" >&2; exit 1; }
report="$(rfirma --debug-info)"
grep -qE '^ *Biblioteca nativa: cargada$' <<< "$report" || { printf 'la biblioteca nativa no carga:\n%s\n' "$report" >&2; exit 1; }
echo "OK  la biblioteca nativa carga"
CONTAINER
echo "OK  ${package##*/} se instala en Arch y arranca"
