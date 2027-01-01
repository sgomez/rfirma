#!/usr/bin/env bash
# Las comprobaciones de `build-tree.sh`. La que de verdad importa es la del
# ID-173: RECONSTRUIR NO OBLIGA A NADIE A REDESCARGAR, y eso solo es cierto
# mientras el commit de ostree salga identico al reimportar los bundles en un
# repositorio vacio. Aqui se construye el arbol DOS VECES, en dos directorios
# distintos, y se comparan los commits.
#
# La otra mitad es que las ordenes de alta que enseña la landing sigan
# describiendo lo que hay servido: `Suites: stable` no funciona sobre un
# repositorio plano y la URL literal de dnf no funciona si el arbol la escribe
# con `$basearch`. Las dos cosas se comprueban contra el componente de la
# landing que las publica, que es de donde la gente las copia.
#
# CASI TODO SE CONSTRUYE SIN FIRMAR, en el modo `SIN-FIRMA-SOLO-PRUEBAS`, que
# `.github/check-workflows.sh` prohibe que aparezca en un workflow. Las firmas de
# apt, dnf y Arch se prueban en un arbol aparte, con una clave desechable.
#
# HERRAMIENTAS: el arbol necesita ostree, flatpak, dpkg-dev, apt-utils,
# createrepo-c, rpm, libarchive-tools, pacman-package-manager y makepkg. Si
# falta alguna, la pata del arbol avisa y se salta —como la de `rrsync` en `publish-tree.test.sh`— y las comprobaciones que no
# necesitan herramientas siguen corriendo.
#
# Uso: packaging/repo/build-tree.test.sh
set -euo pipefail

raiz="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
construye="$raiz/packaging/repo/build-tree.sh"
landing="$raiz/packaging/repo/site/src/components/Install.astro"
SIN_FIRMA="SIN-FIRMA-SOLO-PRUEBAS"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fallos=0
fail() { echo "FALLO  $*" >&2; fallos=$((fallos + 1)); }
ok() { echo "OK  $*"; }

# UNA CLAVE DESECHABLE Y NINGUNA DE VERDAD: las claves de rFirma las crea una
# persona (packaging/repo/README.md). El arbol se construye sin firmar, pero
# `flatpak remote-add` importa la clave del `.flatpakrepo`, asi que tiene que
# ser una clave de verdad, en armadura —el `.flatpakref` la lleva desempaquetada—.
mkdir -m 700 "$tmp/gnupg"
GNUPGHOME="$tmp/gnupg" gpg --batch --passphrase "" --quick-gen-key "rfirma prueba <prueba@example.invalid>" \
    ed25519 sign never > /dev/null 2>&1
GNUPGHOME="$tmp/gnupg" gpg --armor --export > "$tmp/rfirma.asc"
GNUPGHOME="$tmp/gnupg" gpgconf --kill gpg-agent > /dev/null 2>&1 || true

versiones=(0.4.0 0.4.2 0.4.10)

# ---------------------------------------------------------------------------
# Las herramientas
# ---------------------------------------------------------------------------
faltan=()
for herramienta in gpg ostree flatpak dpkg-deb dpkg-scanpackages apt-ftparchive createrepo_c rpmbuild rpm repo-add bsdtar; do
    command -v "$herramienta" > /dev/null 2>&1 || faltan+=("$herramienta")
done

# ---------------------------------------------------------------------------
# Las comprobaciones que no necesitan ninguna herramienta: son las que paran la
# publicacion ANTES de tocar nada, asi que corren siempre.
# ---------------------------------------------------------------------------
paquetes_de_pega() {
    local dir="$1" version="$2"
    mkdir -p "$dir"
    echo "flatpak $version" > "$dir/rfirma-$version.flatpak"
    echo "deb $version" > "$dir/rfirma_${version}_amd64.deb"
    echo "rpm $version" > "$dir/rfirma-$version.x86_64.rpm"
    instalador_de_pega "$dir" "$version"
}

instalador_de_pega() {
    local dir="$1" version="$2"
    echo "exe $version" > "$dir/rFirma_${version}_x64-setup.exe"
    printf 'firma de %s\n' "$version" > "$dir/rFirma_${version}_x64-setup.exe.sig"
    "$raiz/scripts/packages-manifest.sh" write "$dir"
}

actualizacion_de_macos_de_pega() {
    local dir="$1" version="$2"
    echo "app $version" > "$dir/rFirma_${version}_aarch64.app.tar.gz"
    printf 'firma mac de %s\n' "$version" > "$dir/rFirma_${version}_aarch64.app.tar.gz.sig"
    echo "dmg $version" > "$dir/rFirma_${version}_aarch64.dmg"
    "$raiz/scripts/packages-manifest.sh" write "$dir"
}

sin_actualizacion_de_macos() {
    local dir="$1"
    rm -f "$dir"/*.app.tar.gz "$dir"/*.app.tar.gz.sig "$dir"/*.dmg
    jq 'map(select(.platform != "macos"))' "$dir/paquetes.json" > "$dir/paquetes.json.nuevo"
    mv "$dir/paquetes.json.nuevo" "$dir/paquetes.json"
}

# an_incomplete_series_stops_the_publication
incompleta="$tmp/incompleta"
paquetes_de_pega "$incompleta/v0.4.0" "0.4.0"
rm "$incompleta/v0.4.0"/*.rpm
if "$construye" "$incompleta" "$tmp/arbol-malo" "$tmp/rfirma.asc" "$SIN_FIRMA" > /dev/null 2>&1; then
    fail "una version sin los tres paquetes no detiene la publicacion"
else
    ok "una version sin los tres paquetes detiene la publicacion"
fi

# a_manifest_without_a_format_stops_the_publication
sin_nombre="$tmp/sin-nombre"
paquetes_de_pega "$sin_nombre/v0.4.0" "0.4.0"
jq 'map(select(.format != "deb"))' "$sin_nombre/v0.4.0/paquetes.json" > "$tmp/sin-deb.json"
mv "$tmp/sin-deb.json" "$sin_nombre/v0.4.0/paquetes.json"
if salida="$("$construye" "$sin_nombre" "$tmp/arbol-malo" "$tmp/rfirma.asc" "$SIN_FIRMA" 2>&1)"; then
    fail "un manifiesto sin el deb no detiene la publicacion"
elif grep -q "ningun paquete deb" <<< "$salida"; then
    ok "un manifiesto sin el deb detiene la publicacion y dice cual"
else
    fail "un manifiesto sin el deb se para por otro motivo: $salida"
fi

# a_package_outside_the_manifest_stops_the_publication
de_mas="$tmp/de-mas"
paquetes_de_pega "$de_mas/v0.4.0" "0.4.0"
echo "de mas" > "$de_mas/v0.4.0/subido-a-mano.rpm"
if salida="$("$construye" "$de_mas" "$tmp/arbol-malo" "$tmp/rfirma.asc" "$SIN_FIRMA" 2>&1)"; then
    fail "un rpm fuera del manifiesto no detiene la publicacion"
elif grep -q "subido-a-mano.rpm" <<< "$salida"; then
    ok "un rpm fuera del manifiesto detiene la publicacion y dice cual"
else
    fail "un rpm fuera del manifiesto se para por otro motivo: $salida"
fi

# an_arch_package_named_by_the_manifest_and_missing_stops_the_publication
sin_arch="$tmp/sin-arch"
mkdir -p "$sin_arch/v0.4.0"
echo "arch 0.4.0" > "$sin_arch/v0.4.0/rfirma-0.4.0-1-x86_64.pkg.tar.zst"
paquetes_de_pega "$sin_arch/v0.4.0" "0.4.0"
rm "$sin_arch/v0.4.0"/*.pkg.tar.zst
if salida="$("$construye" "$sin_arch" "$tmp/arbol-malo" "$tmp/rfirma.asc" "$SIN_FIRMA" 2>&1)"; then
    fail "un paquete de Arch que nombra el manifiesto y falta no detiene la publicacion"
elif grep -q "nombra rfirma-0.4.0-1-x86_64.pkg.tar.zst y no esta" <<< "$salida"; then
    ok "un paquete de Arch que nombra el manifiesto y falta detiene la publicacion"
else
    fail "el paquete de Arch que falta para la publicacion por otro motivo: $salida"
fi

# an_arch_package_outside_the_manifest_stops_the_publication
arch_de_mas="$tmp/arch-de-mas"
paquetes_de_pega "$arch_de_mas/v0.4.0" "0.4.0"
echo "de mas" > "$arch_de_mas/v0.4.0/subido-a-mano.pkg.tar.zst"
if salida="$("$construye" "$arch_de_mas" "$tmp/arbol-malo" "$tmp/rfirma.asc" "$SIN_FIRMA" 2>&1)"; then
    fail "un paquete de Arch fuera del manifiesto no detiene la publicacion"
elif grep -q "trae subido-a-mano.pkg.tar.zst y el manifiesto no lo nombra" <<< "$salida"; then
    ok "un paquete de Arch fuera del manifiesto detiene la publicacion y dice cual"
else
    fail "el paquete de Arch de mas para la publicacion por otro motivo: $salida"
fi

# an_empty_series_stops_the_publication
mkdir -p "$tmp/vacia"
if "$construye" "$tmp/vacia" "$tmp/arbol-vacio" "$tmp/rfirma.asc" "$SIN_FIRMA" > /dev/null 2>&1; then
    fail "una serie vacia no detiene la publicacion"
else
    ok "una serie vacia detiene la publicacion"
fi

# a_version_without_the_windows_installer_stops_the_publication
sin_exe="$tmp/sin-exe"
paquetes_de_pega "$sin_exe/v0.4.0" "0.4.0"
rm "$sin_exe/v0.4.0"/*-setup.exe
if salida="$("$construye" "$sin_exe" "$tmp/arbol-malo" "$tmp/rfirma.asc" "$SIN_FIRMA" 2>&1)"; then
    fail "una version sin el .exe de Windows no detiene la publicacion"
elif grep -q "no estan en la Release" <<< "$salida"; then
    ok "una version sin el .exe de Windows detiene la publicacion"
else
    fail "una version sin el .exe de Windows se para por otro motivo: $salida"
fi

# a_version_without_the_windows_signature_stops_the_publication
sin_sig="$tmp/sin-sig"
paquetes_de_pega "$sin_sig/v0.4.0" "0.4.0"
rm "$sin_sig/v0.4.0"/*.sig
if salida="$("$construye" "$sin_sig" "$tmp/arbol-malo" "$tmp/rfirma.asc" "$SIN_FIRMA" 2>&1)"; then
    fail "una version sin el .sig de Windows no detiene la publicacion"
elif grep -q "no estan en la Release" <<< "$salida"; then
    ok "una version sin el .sig de Windows detiene la publicacion"
else
    fail "una version sin el .sig de Windows se para por otro motivo: $salida"
fi

# the_public_key_has_to_exist
if "$construye" "$incompleta" "$tmp/arbol-malo" "$tmp/no-esta.asc" "$SIN_FIRMA" > /dev/null 2>&1; then
    fail "una clave publica que no existe no detiene la publicacion"
else
    ok "una clave publica que no existe detiene la publicacion"
fi

# a_macos_update_without_its_signature_stops_the_publication
mac_sin_sig="$tmp/mac-sin-sig"
paquetes_de_pega "$mac_sin_sig/v0.4.0" "0.4.0"
actualizacion_de_macos_de_pega "$mac_sin_sig/v0.4.0" "0.4.0"
rm "$mac_sin_sig/v0.4.0"/*.app.tar.gz.sig
"$raiz/scripts/packages-manifest.sh" write "$mac_sin_sig/v0.4.0"
if salida="$("$construye" "$mac_sin_sig" "$tmp/arbol-malo" "$tmp/rfirma.asc" "$SIN_FIRMA" 2>&1)"; then
    fail "una actualizacion de macOS sin su .sig no detiene la publicacion"
elif grep -q "actualizacion de macOS" <<< "$salida"; then
    ok "una actualizacion de macOS sin su .sig detiene la publicacion"
else
    fail "una actualizacion de macOS sin su .sig se para por otro motivo: $salida"
fi

# ---------------------------------------------------------------------------
# Las ordenes de alta de la landing: no necesitan construir nada y son la
# unica atadura entre lo que se sirve y lo que la gente copia.
# ---------------------------------------------------------------------------
# the_landing_promises_the_suite_and_the_literal_url
if grep -q '^Suites: stable' "$landing" && grep -q 'baseurl=https://rfirma.com/rpm/' "$landing"; then
    ok "la landing sigue prometiendo la suite stable y la URL literal de dnf"
else
    fail "la landing ya no promete lo que construye build-tree.sh"
fi

# the_caddyfile_treats_arch_as_a_repository_wherever_it_lists_the_others
caddyfile="$raiz/packaging/repo/Caddyfile"
listas="$(grep -c '^[^#]*path .*/rpm/\*' "$caddyfile" || true)"
if [ "$listas" -eq 3 ] && [ "$(grep '^[^#]*path .*/rpm/\*' "$caddyfile" | grep -c ' /arch/\*')" -eq "$listas" ]; then
    ok "el Caddyfile trata /arch/* como repositorio en el servicio, el dominio viejo y el 404"
else
    fail "el Caddyfile no trata /arch/* como a los demas repositorios"
fi

if [ "${#faltan[@]}" -ne 0 ]; then
    echo
    echo "AVISO: faltan ${faltan[*]}: la pata del arbol se salta." >&2
    echo "       sudo apt-get install -y ostree flatpak dpkg-dev apt-utils createrepo-c rpm libarchive-tools pacman-package-manager makepkg" >&2
    echo
    if [ "$fallos" -ne 0 ]; then
        echo "$fallos comprobacion(es) del arbol han fallado" >&2
        exit 1
    fi
    echo "OK  la publicacion se detiene ante una serie que no vale (arbol sin comprobar)"
    exit 0
fi

# ---------------------------------------------------------------------------
# La serie de mentira, con paquetes de verdad: un bundle de flatpak que no sea
# un bundle no se importa, y un `.rpm` que no sea un `.rpm` no se indexa.
# ---------------------------------------------------------------------------
serie="$tmp/serie"
export FLATPAK_USER_DIR="$tmp/flatpak-user"

bundle_de_prueba() {
    local version="$1" destino="$2" obra="$tmp/obra/$version"
    rm -rf "$obra"
    mkdir -p "$obra/app/files/bin" "$obra/app/export/share/applications"
    cat > "$obra/app/metadata" <<EOF
[Application]
name=me.sgomez.rfirma
runtime=org.gnome.Platform/x86_64/48
sdk=org.gnome.Sdk/x86_64/48
command=rfirma
EOF
    printf '#!/bin/sh\necho %s\n' "$version" > "$obra/app/files/bin/rfirma"
    chmod +x "$obra/app/files/bin/rfirma"
    printf '[Desktop Entry]\nName=rFirma\nExec=rfirma\nType=Application\n' \
        > "$obra/app/export/share/applications/me.sgomez.rfirma.desktop"
    ostree init --mode=archive --repo="$obra/repo" > /dev/null
    flatpak build-export "$obra/repo" "$obra/app" stable > /dev/null 2>&1
    flatpak build-bundle "$obra/repo" "$destino" me.sgomez.rfirma stable > /dev/null 2>&1
    ostree --repo="$obra/repo" rev-parse app/me.sgomez.rfirma/x86_64/stable
}

deb_de_prueba() {
    local version="$1" destino="$2" obra="$tmp/obra/deb-$version"
    rm -rf "$obra"
    mkdir -p "$obra/DEBIAN" "$obra/usr/bin"
    printf '#!/bin/sh\necho %s\n' "$version" > "$obra/usr/bin/rfirma"
    chmod +x "$obra/usr/bin/rfirma"
    cat > "$obra/DEBIAN/control" <<EOF
Package: rfirma
Version: $version
Architecture: amd64
Maintainer: rFirma <no@example.invalid>
Description: paquete de prueba
EOF
    dpkg-deb --build --root-owner-group "$obra" "$destino" > /dev/null
}

rpm_de_prueba() {
    local version="$1" destino="$2" obra="$tmp/obra/rpm-$version"
    rm -rf "$obra"
    mkdir -p "$obra"
    cat > "$obra/rfirma.spec" <<EOF
Name: rfirma
Version: $version
Release: 1
Summary: paquete de prueba
License: GPL-3.0-or-later
BuildArch: x86_64
%description
paquete de prueba
%install
mkdir -p %{buildroot}/usr/bin
printf '#!/bin/sh\n' > %{buildroot}/usr/bin/rfirma
chmod +x %{buildroot}/usr/bin/rfirma
%files
/usr/bin/rfirma
EOF
    rpmbuild --quiet --define "_topdir $obra/top" -bb "$obra/rfirma.spec" > /dev/null 2>&1
    cp "$obra/top/RPMS/x86_64/rfirma-$version-1.x86_64.rpm" "$destino"
}

arch_de_prueba() {
    local version="$1" destino="$2" obra="$tmp/obra/arch-$version"
    rm -rf "$obra"
    mkdir -p "$obra/usr/bin"
    printf '#!/bin/sh\necho %s\n' "$version" > "$obra/usr/bin/rfirma"
    printf 'pkgname = rfirma\npkgbase = rfirma\npkgver = %s-1\npkgdesc = paquete de prueba\narch = x86_64\nsize = 1\n' \
        "$version" > "$obra/.PKGINFO"
    bsdtar --zstd -cf "$destino" -C "$obra" .PKGINFO usr
}

declare -A commit_de
for version in "${versiones[@]}"; do
    dir="$serie/v$version"
    mkdir -p "$dir"
    commit_de[$version]="$(bundle_de_prueba "$version" "$dir/rfirma-$version.flatpak")"
    deb_de_prueba "$version" "$dir/rfirma_${version}_amd64.deb"
    rpm_de_prueba "$version" "$dir/rfirma-$version.x86_64.rpm"
    # La primera version es de antes del canal de Arch.
    [ "$version" = 0.4.0 ] || arch_de_prueba "$version" "$dir/rfirma-$version-1-x86_64.pkg.tar.zst"
    instalador_de_pega "$dir" "$version"
    # La primera version es de antes de macOS: no trae su actualizacion.
    [ "$version" = 0.4.0 ] || actualizacion_de_macos_de_pega "$dir" "$version"
done

# Assets subidos a mano a la Release DESPUES del manifiesto: no estan en el.
echo "de mas" > "$serie/v0.4.10/rFirma_9.9.9_x64-setup.exe"
echo "de mas" > "$serie/v0.4.10/rFirma_9.9.9_x64-setup.exe.sig"
echo "de mas" > "$serie/v0.4.10/subido-a-mano.exe"
echo "de mas" > "$serie/v0.4.10/rFirma_9.9.9_aarch64.app.tar.gz"
echo "de mas" > "$serie/v0.4.10/rFirma_9.9.9_aarch64.app.tar.gz.sig"
echo "de mas" > "$serie/v0.4.10/rFirma_9.9.9_aarch64.dmg"

# ---------------------------------------------------------------------------
# El arbol, dos veces y en dos directorios distintos
# ---------------------------------------------------------------------------
"$construye" "$serie" "$tmp/arbol" "$tmp/rfirma.asc" "$SIN_FIRMA" > "$tmp/salida" 2>&1 \
    || { cat "$tmp/salida" >&2; fail "la construccion falla"; }
"$construye" "$serie" "$tmp/otro-arbol" "$tmp/rfirma.asc" "$SIN_FIRMA" > /dev/null 2>&1 \
    || fail "la segunda construccion falla"

# the_tree_has_the_shape_the_addition_commands_promise
if [ -f "$tmp/arbol/rfirma.asc" ] && [ -f "$tmp/arbol/rfirma.flatpakref" ] \
    && [ -f "$tmp/arbol/flatpak/config" ] \
    && [ -f "$tmp/arbol/apt/dists/stable/main/binary-amd64/Packages" ] \
    && [ -f "$tmp/arbol/rpm/repodata/repomd.xml" ]; then
    ok "el arbol tiene la clave, el flatpakref y los repositorios de flatpak, apt y dnf"
else
    fail "el arbol no tiene la forma que fija el ADR-0015"
fi

# the_versions_are_ordered_by_version_and_not_by_listing
# El orden en que se importan los bundles es la historia del ostree: v0.4.10 va
# DESPUES de v0.4.2, que es justo lo que el orden alfabetico no hace.
if grep -q "v0.4.0 v0.4.2 v0.4.10" "$tmp/salida"; then
    ok "las versiones se ordenan por version, no alfabeticamente"
else
    fail "las versiones no se ordenan por version: $(cat "$tmp/salida")"
fi

# ---------------------------------------------------------------------------
# ID-173: el ostree
# ---------------------------------------------------------------------------
ref="app/me.sgomez.rfirma/x86_64/stable"

# rebuilding_the_repository_keeps_the_same_ostree_commit
# LA COMPROBACION QUE SOSTIENE TODO EL MECANISMO: si el commit cambiara al
# reconstruir, cada publicacion obligaria a todo el mundo a redescargar la
# aplicacion entera.
uno="$(ostree --repo="$tmp/arbol/flatpak" rev-parse "$ref" 2>/dev/null || echo no)"
dos="$(ostree --repo="$tmp/otro-arbol/flatpak" rev-parse "$ref" 2>/dev/null || echo tampoco)"
if [ "$uno" = "$dos" ] && [ "$uno" != "no" ]; then
    ok "reconstruir el repositorio deja el mismo commit ($uno): nadie redescarga"
else
    fail "reconstruir el repositorio cambia el commit: $uno vs $dos"
fi

# the_head_is_the_newest_version_of_the_series
if [ "$uno" = "${commit_de[0.4.10]}" ]; then
    ok "el ref apunta al commit de la version mas nueva de la serie"
else
    fail "el ref no apunta a la version mas nueva: $uno"
fi

# every_bundle_of_the_series_is_imported_and_the_history_is_not_truncated
truncada=0
for version in "${versiones[@]}"; do
    ostree --repo="$tmp/arbol/flatpak" show "${commit_de[$version]}" > /dev/null 2>&1 \
        || { truncada=1; echo "  falta el commit de $version" >&2; }
done
if [ "$truncada" -eq 0 ]; then
    ok "todos los bundles de la serie estan importados"
else
    fail "la historia se ha truncado: falta algun bundle de la serie"
fi

# the_flatpakref_points_at_the_repository_and_carries_the_key
if grep -q '^Url=https://rfirma.com/flatpak/$' "$tmp/arbol/rfirma.flatpakref" \
    && grep -q '^Name=me.sgomez.rfirma$' "$tmp/arbol/rfirma.flatpakref" \
    && grep -q '^GPGKey=.\+' "$tmp/arbol/rfirma.flatpakref"; then
    ok "el flatpakref apunta al repositorio y lleva la clave dentro"
else
    fail "el flatpakref no sirve para instalar de un clic"
fi

# the_flatpakrepo_points_at_the_repository_and_carries_the_same_key_as_the_flatpakref
clave_de() { sed -n 's/^GPGKey=//p' "$1"; }
if [ -f "$tmp/arbol/rfirma.flatpakrepo" ] \
    && grep -q '^\[Flatpak Repo\]$' "$tmp/arbol/rfirma.flatpakrepo" \
    && grep -q '^Url=https://rfirma.com/flatpak/$' "$tmp/arbol/rfirma.flatpakrepo" \
    && [ -n "$(clave_de "$tmp/arbol/rfirma.flatpakrepo")" ] \
    && [ "$(clave_de "$tmp/arbol/rfirma.flatpakrepo")" = "$(clave_de "$tmp/arbol/rfirma.flatpakref")" ]; then
    ok "el flatpakrepo apunta al repositorio y lleva la misma clave que el flatpakref"
else
    fail "el flatpakrepo no sirve para dar de alta el remoto"
fi

# flatpak_accepts_the_flatpakrepo_as_a_remote
# `remote-add` baja el `summary` del remoto, asi que la `Url` apunta al repositorio del arbol.
casa_flatpak="$tmp/casa-flatpak"
mkdir -p "$casa_flatpak"
sed "s|^Url=.*|Url=file://$tmp/arbol/flatpak|" "$tmp/arbol/rfirma.flatpakrepo" > "$casa_flatpak/rfirma.flatpakrepo"
if XDG_DATA_HOME="$casa_flatpak/data" XDG_CONFIG_HOME="$casa_flatpak/config" \
    flatpak remote-add --user --no-gpg-verify --if-not-exists rfirma "$casa_flatpak/rfirma.flatpakrepo" > "$casa_flatpak/salida" 2>&1; then
    ok "flatpak remote-add acepta el flatpakrepo"
else
    cat "$casa_flatpak/salida" >&2
    fail "flatpak remote-add rechaza el flatpakrepo"
fi

# ---------------------------------------------------------------------------
# ID-175: apt con suite stable, dnf con URL literal
# ---------------------------------------------------------------------------
# apt_serves_the_stable_suite_and_not_a_flat_repository
if grep -q '^Suite: stable$' "$tmp/arbol/apt/dists/stable/Release" \
    && [ -f "$tmp/arbol/apt/dists/stable/main/binary-amd64/Packages.gz" ]; then
    ok "apt sirve la suite stable con su indice binary-amd64"
else
    fail "apt no sirve la suite stable: el .sources deb822 de la landing no valdria"
fi

# the_deb822_file_declares_signed_by
if grep -q '^Signed-By: /usr/share/keyrings/rfirma.asc$' "$tmp/arbol/apt/rfirma.sources" \
    && grep -q '^Suites: stable$' "$tmp/arbol/apt/rfirma.sources"; then
    ok "el fichero deb822 servido declara Signed-By y la suite stable"
else
    fail "el fichero deb822 servido no declara Signed-By"
fi

# every_version_of_the_series_is_installable_from_apt
faltantes=0
for version in "${versiones[@]}"; do
    grep -q "^Version: $version\$" "$tmp/arbol/apt/dists/stable/main/binary-amd64/Packages" \
        || { faltantes=1; echo "  falta $version en el indice de apt" >&2; }
done
[ "$faltantes" -eq 0 ] && ok "todas las versiones de la serie estan en el indice de apt" \
    || fail "el indice de apt no trae toda la serie"

# dnf_is_declared_with_the_literal_url_and_both_gpg_switches
repo="$tmp/arbol/rpm/rfirma.repo"
if grep -q '^baseurl=https://rfirma.com/rpm/$' "$repo" \
    && ! grep -q '\$basearch\|\$releasever' "$repo" \
    && grep -q '^gpgcheck=1$' "$repo" && grep -q '^repo_gpgcheck=1$' "$repo" \
    && grep -q '^gpgkey=https://rfirma.com/rfirma.asc$' "$repo"; then
    ok "dnf se declara con URL literal y con los dos interruptores de GPG a 1"
else
    fail "el .repo de dnf no es el que promete la landing"
fi

# every_version_of_the_series_is_in_the_dnf_index
# `zcat -f` porque `createrepo_c` deja el primario comprimido y con un prefijo
# de hash delante del nombre: ni la ruta ni la compresion son fijas.
primario="$(find "$tmp/arbol/rpm/repodata" -name '*primary.xml*' | head -1)"
if [ -n "$primario" ]; then
    # `grep -o`, no `grep -c`: el XML del primario no viene con un paquete por
    # linea y contar lineas daria uno.
    en_indice="$(zcat -f "$primario" | grep -o '<package type="rpm">' | wc -l)"
else
    en_indice=0
fi
servidos="$(find "$tmp/arbol/rpm" -maxdepth 1 -name '*.rpm' | wc -l)"
if [ "$en_indice" -eq "${#versiones[@]}" ] && [ "$servidos" -eq "${#versiones[@]}" ]; then
    ok "todas las versiones de la serie estan servidas por dnf"
else
    fail "el repositorio dnf no trae toda la serie: $en_indice en el indice, $servidos servidos"
fi

# unsigned_rpm_is_detected_as_having_no_signature
rpm_fmt='%|RSAHEADER?{%{RSAHEADER:pgpsig}}|%|DSAHEADER?{%{DSAHEADER:pgpsig}}|%|SIGGPG?{%{SIGGPG:pgpsig}}|%|SIGPGP?{%{SIGPGP:pgpsig}}|'
if [ -z "$(rpm -qp --nosignature --qf "$rpm_fmt" "$serie/v0.4.0/rfirma-0.4.0.x86_64.rpm" 2>/dev/null || true)" ]; then
    ok "un rpm sin firmar se detecta correctamente como vacio"
else
    fail "un rpm sin firmar parece firmado ante la consulta de rpm"
fi

# ---------------------------------------------------------------------------
# /arch/: los paquetes, sus firmas y el indice
# ---------------------------------------------------------------------------
nombres_en() { (cd "$1" 2> /dev/null && find . -mindepth 1 -printf '%P\n' | LC_ALL=C sort | xargs) || true; }
version_en_el_indice() { bsdtar -xOf "$1" '*/desc' 2> /dev/null | sed -n '/^%VERSION%$/{n;p;}'; }

# arch_has_every_package_the_series_brings_and_the_index_offers_the_newest
if [ "$(nombres_en "$tmp/arbol/arch")" = "rfirma-0.4.10-1-x86_64.pkg.tar.zst rfirma-0.4.2-1-x86_64.pkg.tar.zst rfirma.db rfirma.files" ] \
    && [ "$(version_en_el_indice "$tmp/arbol/arch/rfirma.db")" = "0.4.10-1" ]; then
    ok "arch/ trae los paquetes de las versiones que lo tienen y su indice ofrece la mas nueva"
else
    fail "arch/ no trae lo que dicen los manifiestos: $(nombres_en "$tmp/arbol/arch")"
fi

# arch_serves_the_same_bytes_of_the_release
if cmp "$serie/v0.4.2/rfirma-0.4.2-1-x86_64.pkg.tar.zst" "$tmp/arbol/arch/rfirma-0.4.2-1-x86_64.pkg.tar.zst" \
    && cmp "$serie/v0.4.10/rfirma-0.4.10-1-x86_64.pkg.tar.zst" "$tmp/arbol/arch/rfirma-0.4.10-1-x86_64.pkg.tar.zst"; then
    ok "los paquetes de arch/ son los mismos bytes que los de la Release"
else
    fail "los paquetes de arch/ no son los de la Release"
fi

# a_series_without_any_arch_package_still_builds_without_an_index
sin_canal_arch="$tmp/sin-canal-arch"
cp -r "$serie" "$sin_canal_arch"
for version in "${versiones[@]}"; do
    rm -f "$sin_canal_arch/v$version"/*.pkg.tar.zst
    jq 'map(select(.format != "arch"))' "$serie/v$version/paquetes.json" > "$sin_canal_arch/v$version/paquetes.json"
done
if "$construye" "$sin_canal_arch" "$tmp/arbol-sin-arch" "$tmp/rfirma.asc" "$SIN_FIRMA" > "$tmp/salida-sin-arch" 2>&1 \
    && [ -z "$(nombres_en "$tmp/arbol-sin-arch/arch")" ] \
    && grep -q "ninguna version trae paquete de Arch" "$tmp/salida-sin-arch"; then
    ok "una serie sin ningun paquete de Arch se construye, sin indice"
else
    cat "$tmp/salida-sin-arch" >&2
    fail "una serie sin ningun paquete de Arch no se construye"
fi

# arch_packages_and_index_carry_a_detached_signature_of_the_same_key_as_apt_and_dnf
firmada="$tmp/firmada"
cp -r "$serie" "$firmada"
export GNUPGHOME="$tmp/gnupg"
huella="$(gpg --with-colons --list-keys | awk -F: '$1=="fpr"{print $10; exit}')"
# rpm 6 firma en otra cabecera si no se le pide la de rpm 4, que es la que busca build-tree.sh.
formato_v4=()
grep -q -- --rpmv4 <<< "$(rpmsign --help)" && formato_v4=(--rpmv4)
rpmsign --define "__gpg $(command -v gpg)" --define "_gpg_name $huella" "${formato_v4[@]}" \
    --addsign "$firmada"/*/*.rpm > "$tmp/salida-firmada" 2>&1 \
    || { cat "$tmp/salida-firmada" >&2; fail "no se pueden firmar los rpm de prueba"; }
"$construye" "$firmada" "$tmp/arbol-firmado" "$tmp/rfirma.asc" "$huella" > "$tmp/salida-firmada" 2>&1 \
    || { cat "$tmp/salida-firmada" >&2; fail "la construccion firmada falla"; }
mal_firmados=0
for fichero in rfirma-0.4.2-1-x86_64.pkg.tar.zst rfirma-0.4.10-1-x86_64.pkg.tar.zst rfirma.db rfirma.files; do
    firma="$tmp/arbol-firmado/arch/$fichero.sig"
    if ! gpg --verify "$firma" "${firma%.sig}" > /dev/null 2>&1; then
        mal_firmados=1; echo "  la firma de $fichero no vale" >&2
    elif grep -q 'BEGIN PGP' "$firma"; then
        mal_firmados=1; echo "  la firma de $fichero va en armadura y pacman no la admite" >&2
    fi
done
gpg --verify "$tmp/arbol-firmado/apt/dists/stable/Release.gpg" "$tmp/arbol-firmado/apt/dists/stable/Release" > /dev/null 2>&1 \
    || { mal_firmados=1; echo "  apt no va firmado con esa clave" >&2; }
gpg --verify "$tmp/arbol-firmado/rpm/repodata/repomd.xml.asc" "$tmp/arbol-firmado/rpm/repodata/repomd.xml" > /dev/null 2>&1 \
    || { mal_firmados=1; echo "  dnf no va firmado con esa clave" >&2; }
gpgconf --kill gpg-agent > /dev/null 2>&1 || true
unset GNUPGHOME
if [ "$mal_firmados" -eq 0 ]; then
    ok "los paquetes y el indice de arch/ llevan su firma separada, con la clave de apt y dnf"
else
    fail "arch/ no va firmado como lo exige pacman"
fi

# ---------------------------------------------------------------------------
# /windows/: el instalador y latest.json
# ---------------------------------------------------------------------------
# windows_has_the_installer_and_signature_of_every_version_of_the_series
faltan_de_windows=0
for version in "${versiones[@]}"; do
    for fichero in "rFirma_${version}_x64-setup.exe" "rFirma_${version}_x64-setup.exe.sig"; do
        [ -f "$tmp/arbol/windows/$fichero" ] || { faltan_de_windows=1; echo "  falta $fichero" >&2; }
    done
done
[ "$faltan_de_windows" -eq 0 ] && ok "windows/ trae el .exe y el .sig de cada version de la serie" \
    || fail "windows/ no trae toda la serie"

# an_extra_asset_outside_the_manifest_never_reaches_windows
if [ ! -e "$tmp/arbol/windows/rFirma_9.9.9_x64-setup.exe" ] \
    && [ ! -e "$tmp/arbol/windows/rFirma_9.9.9_x64-setup.exe.sig" ] \
    && [ ! -e "$tmp/arbol/windows/subido-a-mano.exe" ]; then
    ok "un asset de mas que no esta en el manifiesto no llega a windows/"
else
    fail "un asset de mas llega a windows/: se toma por glob y no por nombre"
fi

# latest_json_announces_only_the_highest_version_and_matches_what_is_served
latest="$tmp/arbol/windows/latest.json"
exe_alto="rFirma_0.4.10_x64-setup.exe"
if [ "$(jq -r .version "$latest")" = "0.4.10" ] \
    && [ "$(jq -r '.platforms | keys | join(",")' "$latest")" = "windows-x86_64" ] \
    && [ "$(jq -r '.platforms["windows-x86_64"].url' "$latest")" = "https://rfirma.com/windows/$exe_alto" ] \
    && [ "$(jq -r '.platforms["windows-x86_64"].signature' "$latest")" = "$(cat "$tmp/arbol/windows/$exe_alto.sig")" ] \
    && jq -e '.pub_date != null and .notes != null' "$latest" > /dev/null \
    && [ -f "$tmp/arbol/windows/$exe_alto" ]; then
    ok "latest.json anuncia la version mas alta y su url y firma casan con lo servido"
else
    fail "latest.json no cumple el contrato del updater: $(cat "$latest")"
fi

# a_candidate_never_appears_in_windows_or_in_latest_json
con_candidata="$tmp/con-candidata"
cp -r "$serie" "$con_candidata"
cp -r "$serie/v0.4.10" "$con_candidata/v0.4.11-rc.1"
rm "$con_candidata/v0.4.11-rc.1"/rFirma_* "$con_candidata/v0.4.11-rc.1/subido-a-mano.exe" "$con_candidata/v0.4.11-rc.1/paquetes.json"
instalador_de_pega "$con_candidata/v0.4.11-rc.1" "0.4.11-rc.1"
"$construye" "$con_candidata" "$tmp/arbol-rc" "$tmp/rfirma.asc" "$SIN_FIRMA" > /dev/null 2>&1 \
    || fail "la construccion con una candidata en la serie falla"
if [ "$(jq -r .version "$tmp/arbol-rc/windows/latest.json")" = "0.4.10" ] \
    && [ -z "$(find "$tmp/arbol-rc/windows" -name '*rc*' -print -quit)" ]; then
    ok "una candidata no aparece en windows/ ni en latest.json"
else
    fail "una candidata aparece en windows/ o en latest.json"
fi

# ---------------------------------------------------------------------------
# /macos/: la actualizacion y latest.json
# ---------------------------------------------------------------------------
# macos_has_the_dmg_update_and_signature_of_every_version_that_brings_them
faltan_de_macos=0
for version in 0.4.2 0.4.10; do
    for fichero in "rFirma_${version}_aarch64.dmg" "rFirma_${version}_aarch64.app.tar.gz" "rFirma_${version}_aarch64.app.tar.gz.sig"; do
        [ -f "$tmp/arbol/macos/$fichero" ] || { faltan_de_macos=1; echo "  falta $fichero" >&2; }
    done
done
if [ "$faltan_de_macos" -eq 0 ] && [ -z "$(find "$tmp/arbol/macos" -name '*0.4.0*' -print -quit)" ] \
    && [ ! -e "$tmp/arbol/macos/rFirma_9.9.9_aarch64.app.tar.gz" ] \
    && [ ! -e "$tmp/arbol/macos/rFirma_9.9.9_aarch64.dmg" ]; then
    ok "macos/ trae el .dmg, la actualizacion y su .sig de cada version que los trae, y nada fuera del manifiesto"
else
    fail "macos/ no trae lo que dicen los manifiestos de la serie"
fi

# macos_latest_json_announces_the_darwin_aarch64_entry_of_the_highest_version
latest_mac="$tmp/arbol/macos/latest.json"
app_alta="rFirma_0.4.10_aarch64.app.tar.gz"
if [ -f "$latest_mac" ] \
    && [ "$(jq -r .version "$latest_mac")" = "0.4.10" ] \
    && [ "$(jq -r '.platforms | keys | join(",")' "$latest_mac")" = "darwin-aarch64" ] \
    && [ "$(jq -r '.platforms["darwin-aarch64"].url' "$latest_mac")" = "https://rfirma.com/macos/$app_alta" ] \
    && [ "$(jq -r '.platforms["darwin-aarch64"].signature' "$latest_mac")" = "$(cat "$tmp/arbol/macos/$app_alta.sig")" ] \
    && jq -e '.pub_date != null and .notes != null' "$latest_mac" > /dev/null; then
    ok "el latest.json de macos anuncia la entrada darwin-aarch64 de la version mas alta"
else
    fail "el latest.json de macos no cumple el contrato del updater: $(cat "$latest_mac" 2>&1)"
fi

# a_candidate_never_appears_in_macos
actualizacion_de_macos_de_pega "$con_candidata/v0.4.11-rc.1" "0.4.11-rc.1"
"$construye" "$con_candidata" "$tmp/arbol-rc-mac" "$tmp/rfirma.asc" "$SIN_FIRMA" > /dev/null 2>&1 \
    || fail "la construccion con una candidata de macOS en la serie falla"
if [ "$(jq -r .version "$tmp/arbol-rc-mac/macos/latest.json")" = "0.4.10" ] \
    && [ -z "$(find "$tmp/arbol-rc-mac/macos" -name '*-rc*' -print -quit)" ]; then
    ok "una candidata no aparece en macos/ ni en su latest.json"
else
    fail "una candidata aparece en macos/ o en su latest.json"
fi

# a_series_without_any_macos_update_still_builds_without_announcing_one
sin_mac="$tmp/sin-mac"
cp -r "$serie" "$sin_mac"
for version in "${versiones[@]}"; do
    sin_actualizacion_de_macos "$sin_mac/v$version"
done
if "$construye" "$sin_mac" "$tmp/arbol-sin-mac" "$tmp/rfirma.asc" "$SIN_FIRMA" > /dev/null 2>&1 \
    && [ ! -e "$tmp/arbol-sin-mac/macos/latest.json" ] \
    && [ -f "$tmp/arbol-sin-mac/windows/latest.json" ]; then
    ok "una serie sin actualizacion de macOS se construye y no anuncia ninguna"
else
    fail "una serie sin actualizacion de macOS no se construye o anuncia una"
fi

# the_caddyfile_serves_windows_from_the_current_link
if grep -E '^\s*@repositorio path .*/windows/\*' "$raiz/packaging/repo/Caddyfile" > /dev/null; then
    ok "el Caddyfile sirve /windows/* desde actual"
else
    fail "el Caddyfile no sirve /windows/*"
fi

# the_caddyfile_serves_macos_from_the_current_link
if grep -E '^\s*@repositorio path .*/macos/\*' "$raiz/packaging/repo/Caddyfile" > /dev/null \
    && grep -E '^\s*@web not path .*/macos/\*' "$raiz/packaging/repo/Caddyfile" > /dev/null; then
    ok "el Caddyfile sirve /macos/* desde actual"
else
    fail "el Caddyfile no sirve /macos/*"
fi

# ---------------------------------------------------------------------------
# Lo demas
# ---------------------------------------------------------------------------
# rebuilding_gives_the_same_packages_and_the_same_addition_files
# Los indices firmados (`InRelease`, `repomd.xml`, el `summary` de ostree)
# llevan fecha dentro y NO pueden ser identicos; lo que descarga un cliente si.
huella_estable() {
    (cd "$1" && find rfirma.asc rfirma.flatpakref rfirma.flatpakrepo apt/pool apt/rfirma.sources \
        rpm/rfirma.repo -maxdepth 4 -type f | LC_ALL=C sort \
        | while read -r f; do printf '%s %s\n' "$f" "$(sha256sum < "$f" | cut -d' ' -f1)"; done)
    (cd "$1" && find rpm arch -maxdepth 1 \( -name '*.rpm' -o -name '*.pkg.tar.zst' \) | LC_ALL=C sort \
        | while read -r f; do printf '%s %s\n' "$f" "$(sha256sum < "$f" | cut -d' ' -f1)"; done)
}
if [ "$(huella_estable "$tmp/arbol")" = "$(huella_estable "$tmp/otro-arbol")" ]; then
    ok "reconstruir deja los mismos paquetes y los mismos ficheros de alta"
else
    fail "reconstruir cambia lo que descarga un cliente"
fi

# a_stale_tree_is_wiped_and_not_merged
echo "de la vez anterior" > "$tmp/arbol/sobra.txt"
"$construye" "$serie" "$tmp/arbol" "$tmp/rfirma.asc" "$SIN_FIRMA" > /dev/null 2>&1
if [ -e "$tmp/arbol/sobra.txt" ]; then
    fail "el arbol anterior se mezcla con el nuevo en vez de rehacerse"
else
    ok "el arbol se rehace entero, no se mezcla con el anterior"
fi

echo
if [ "$fallos" -ne 0 ]; then
    echo "$fallos comprobacion(es) del arbol han fallado" >&2
    exit 1
fi
echo "OK  los repositorios se reconstruyen enteros y nadie redescarga"
