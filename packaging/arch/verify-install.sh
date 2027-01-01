#!/usr/bin/env bash
# Un Arch actualizado se da de alta en el repositorio exigiendo firma, instala rFirma, la arranca y la desinstala.
#
# Uso: packaging/arch/verify-install.sh <árbol | URL> <huella> [<árboles que pacman debe rechazar>]
set -euo pipefail

usage="uso: packaging/arch/verify-install.sh <árbol | URL> <huella> [<árboles que pacman debe rechazar>]"
site="${1:?$usage}"
fingerprint="${2:?$usage}"

volumes=()
if [ -d "$site" ]; then
    volumes+=(--volume "$(realpath "$site"):/mnt/site:ro")
    site=file:///mnt/site
fi
if [ -n "${3-}" ]; then
    volumes+=(--volume "$(realpath "$3"):/mnt/rejected:ro")
fi

podman run --rm --interactive --pull newer "${volumes[@]}" \
    docker.io/library/archlinux:latest bash -s -- "${site%/}" "$fingerprint" <<'CONTAINER'
set -euo pipefail
export LC_ALL=C.UTF-8
site="$1"
fingerprint="$2"

fail() {
    echo "FALLO  $*" >&2
    exit 1
}

use_pacman() {
    pacman --noconfirm --noprogressbar --disable-sandbox "$@" < /dev/null
}

serve_from() {
    sed -i '/^\[rfirma\]$/,$d' /etc/pacman.conf
    printf '[rfirma]\nSigLevel = Required\nServer = %s/arch/\n' "$1" >> /etc/pacman.conf
    rm -f /var/lib/pacman/sync/rfirma.* /var/cache/pacman/pkg/rfirma-*
}

enroll() {
    curl -fsS -o /tmp/rfirma.asc "$site/rfirma.asc" || fail "$site/rfirma.asc no responde"
    local served
    served="$(gpg --show-keys --with-colons /tmp/rfirma.asc | awk -F: '$1 == "fpr" { print $10; exit }')"
    [ "$served" = "$fingerprint" ] || fail "la clave servida es $served y se esperaba $fingerprint"
    pacman-key --init
    pacman-key --populate
    pacman-key --add /tmp/rfirma.asc
    pacman-key --lsign-key "$fingerprint"
    serve_from "$site"
}

check_libraries() {
    local missing
    missing="$(pacman -Qlq rfirma | while read -r file; do
        [ -f "$file" ] || continue
        [ "$(head -c 4 "$file" | tr -d '\0')" = $'\x7fELF' ] || continue
        ldd "$file" 2> /dev/null | sed -n "s|^[[:space:]]*\(.* => not found\)|$file: \1|p"
    done)"
    [ -z "$missing" ] || fail "bibliotecas sin resolver: $missing"
    echo "OK  ninguna biblioteca sin resolver"
}

# --version solo localiza la biblioteca nativa; quien la carga es --debug-info.
check_launch() {
    local version report
    version="$(rfirma --version)"
    echo "$version"
    grep -qF 'lib: /usr/lib/rfirma/librfirma_crypto.so' <<< "$version" || fail "--version no encuentra la biblioteca nativa"
    report="$(rfirma --debug-info)"
    grep -qE '^ *Biblioteca nativa: cargada$' <<< "$report" || fail "la biblioteca nativa no carga: $report"
    grep -qE '^ *Instalación: pacman$' <<< "$report" || fail "--debug-info no dice que se instaló con pacman: $report"
    echo "OK  la biblioteca nativa carga y --debug-info dice pacman"
}

check_removal() {
    local path left=()
    pacman -Qlq rfirma > /tmp/installed
    use_pacman -R rfirma
    while read -r path; do
        if [ -d "$path" ]; then
            pacman -Qo "$path" > /dev/null 2>&1 || left+=("$path")
        elif [ -e "$path" ] || [ -L "$path" ]; then
            left+=("$path")
        fi
    done < /tmp/installed
    [ "${#left[@]}" -eq 0 ] || fail "la desinstalación deja: ${left[*]}"
    echo "OK  la desinstalación no deja nada del paquete"
}

check_rejected() {
    local tree="$1" reason="$2"
    serve_from "file:///mnt/rejected/$tree"
    if use_pacman -Sy rfirma > /tmp/pacman.log 2>&1 || pacman -Q rfirma > /dev/null 2>&1; then
        fail "pacman acepta $tree"
    fi
    grep -qF -- "$reason" /tmp/pacman.log || fail "pacman rechaza $tree por otro motivo: $(cat /tmp/pacman.log)"
    echo "OK  pacman rechaza $tree"
}

enroll
use_pacman -Syu
use_pacman -S rfirma
check_libraries
check_launch
check_removal
if [ -d /mnt/rejected ]; then
    check_rejected altered-package 'PGP signature'
    check_rejected unsigned-index "failed retrieving file 'rfirma.db.sig'"
    check_rejected altered-index 'PGP signature'
fi
CONTAINER
echo "OK  rFirma se instala en Arch desde su repositorio, arranca y se desinstala"
