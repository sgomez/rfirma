#!/usr/bin/env bash
# Las pruebas de `build-package.sh`: un .deb de mentira, el nfpm de verdad y la puerta del contenido.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
build="$root/packaging/arch/build-package.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FALLO  $*" >&2
    exit 1
}

deb() {
    local out="$1" version="$2" staging
    staging="$(mktemp -d "$tmp/deb.XXXX")"
    mkdir -p "$staging/DEBIAN" "$staging/usr/bin" "$staging/usr/lib/rfirma" "$staging/usr/share/doc/rfirma/licenses"
    printf 'Package: rfirma\nVersion: %s\nArchitecture: amd64\nMaintainer: pruebas\nDepends: libpcsclite1, libxslt1.1\nRecommends: opensc, pcscd\nDescription: pruebas\n' \
        "$version" > "$staging/DEBIAN/control"
    echo binario > "$staging/usr/bin/rfirma"
    chmod 755 "$staging/usr/bin/rfirma"
    echo biblioteca > "$staging/usr/lib/rfirma/librfirma_crypto.so"
    touch "$staging/usr/share/doc/rfirma/licenses/"{EUPL-1.1.pdf,EUPL-1.2.md,heroicons-MIT.txt}
    [ -z "${3-}" ] || install -m755 /dev/stdin "$staging/DEBIAN/$3" <<< '#!/bin/sh'
    dpkg-deb --build --root-owner-group "$staging" "$out" > /dev/null
}

delivery="$tmp/delivery"
mkdir "$delivery"
deb "$delivery/rfirma_1.2.3_amd64.deb" 1.2.3
"$build" "$delivery/rfirma_1.2.3_amd64.deb" "$delivery"
package="$delivery/rfirma-1.2.3-1-x86_64.pkg.tar.zst"
[ -f "$package" ] || fail "el paquete se llama como lo llamaría makepkg: $(ls "$delivery")"
"$root/scripts/packages-manifest.sh" write "$delivery"
"$root/packaging/verify-packages.sh" "$delivery" > /dev/null || fail "el paquete no pasa la puerta del contenido"

info="$(bsdtar -xOf "$package" .PKGINFO)"
for line in 'pkgname = rfirma' 'pkgver = 1.2.3-1' 'arch = x86_64'; do
    grep -qxF "$line" <<< "$info" || fail "al .PKGINFO le falta «$line»: $info"
done
grep -q -- '-rwxr-xr-x.* usr/bin/rfirma$' <<< "$(bsdtar -tvf "$package")" || fail "el ejecutable pierde su permiso"

mkdir "$tmp/again"
"$build" "$delivery/rfirma_1.2.3_amd64.deb" "$tmp/again"
cmp "$package" "$tmp/again/${package##*/}" || fail "el mismo .deb da otro paquete"

refuses() {
    local name="$1" message="$2" package="$3" out="$tmp/out-$1"
    mkdir "$out"
    if "$build" "$package" "$out" 2> "$tmp/err"; then fail "$name: tenía que fallar"; fi
    grep -qF -- "$message" "$tmp/err" || fail "$name: esperaba «$message» y dijo: $(cat "$tmp/err")"
    [ -z "$(ls "$out")" ] || fail "$name: deja un paquete"
}

deb "$tmp/candidate.deb" 1.2.3-rc.1
refuses candidate "una candidata no produce paquete de Arch" "$tmp/candidate.deb"
deb "$tmp/scripted.deb" 1.2.3 postinst
refuses scripted "postinst" "$tmp/scripted.deb"

echo "OK  build-package"
