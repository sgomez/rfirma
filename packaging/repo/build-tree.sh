#!/usr/bin/env bash
# EL ARBOL SERVIDO ES DERIVADO (ID-172, ADR-0015): la fuente de verdad son las
# Releases, y esto reconstruye desde cero —en un directorio nuevo, cada vez— lo
# que `publish-tree.sh` sube al anfitrion. No se muta nada de lo que ya hay
# servido: si algo sale mal, se tira el directorio y se vuelve a empezar.
#
# POR QUE SE RECONSTRUYE ENTERO en vez de anadir la version nueva a lo que ya
# hay: esto corre pocas veces al ano y nadie va a recordar como estaba el
# volumen. Una publicacion no idempotente convierte cualquier fallo en
# arqueologia sobre un servidor.
#
# RECONSTRUIR NO OBLIGA A NADIE A REDESCARGAR (ID-173), y es lo unico que hace
# que lo anterior sea aceptable: importar el mismo bundle en un repositorio
# ostree vacio da el MISMO commit, con el mismo ContentChecksum, asi que un
# cliente ya instalado no ve nada nuevo. Tres cabos, y los tres estan atados
# mas abajo con su comentario:
#
#   1. hay que `ostree init` DELANTE, porque `build-import-bundle` no crea el
#      repositorio;
#   2. hay que importar TODOS los bundles de la serie, en orden de version: la
#      historia se trunca a lo que se importe;
#   3. hay que RE-FIRMAR SIEMPRE, porque la firma es metadato desacoplado que
#      no viaja dentro del bundle —y firmar no altera el checksum del commit,
#      que es lo que permite hacerlo en cada reconstruccion—.
#
# NADA DE LO QUE SE ESCRIBE AQUI PUEDE DEPENDER DEL MOMENTO en lo que el
# cliente descarga: los paquetes, los commits de ostree y los ficheros de alta
# son identicos en cada reconstruccion. Los indices firmados (`InRelease`,
# `repomd.xml`, `rfirma.db`, el `summary` de ostree) llevan fecha y firma, asi que esos
# cambian byte a byte y no pueden no hacerlo; lo que `build-tree.test.sh`
# comprueba es lo primero, que es lo que decide si alguien redescarga.
#
# LA FORMA DEL ARBOL la fija el ADR-0015 y estas rutas viajan dentro del
# `.flatpakref` y de las ordenes de alta ya publicadas (las de la landing, en
# `index.html`):
#
#   /rfirma.asc         la clave publica (el `Signed-By` de apt y el `gpgkey`
#                       de dnf)
#   /rfirma.flatpakref  la instalacion de un clic, ya no anunciada (ID-511)
#   /rfirma.flatpakrepo el alta del remoto de rFirma (ID-507)
#   /flatpak/           el repositorio ostree
#   /apt/               con dists/stable/main/binary-amd64/
#   /rpm/               con repodata/
#   /arch/              los paquetes de las versiones que lo traen, sus `.sig` y `rfirma.db`
#   /windows/           el `-setup.exe` y el `.sig` de cada version, y `latest.json`
#   /macos/             el `.dmg`, el `.app.tar.gz` y el `.sig` de cada version que los trae, y
#                       `latest.json`
#
# APT CON SUITE `stable` Y NO REPOSITORIO PLANO (ID-175): el plano es mas
# barato y NO admite `Suites:`/`Components:` en un `.sources` deb822, que es el
# formato obligado para que la clave vaya en `Signed-By` sin `apt-key`
# (retirado). DNF CON URL LITERAL, sin `$basearch` ni `$releasever`: meterlas
# seria prometer arquitecturas que no se construyen.
#
# LOS `.rpm` LLEGAN AQUI YA FIRMADOS y esto lo COMPRUEBA antes de indexarlos.
# Firmar un `.rpm` lo modifica, asi que la firma va en `release.yml` —antes del
# `SHA256SUMS` y antes de la atestacion— y no aqui: si se firmara aqui, el
# `.rpm` del repositorio dnf y el de la Release dejarian de ser los mismos
# bytes y se rompe la invariante del ID-144. Aqui solo se rechaza el que venga
# sin firma, que es la unica forma de que `gpgcheck=1` no falle en la maquina
# de quien instala.
#
# Uso: build-tree.sh <serie> <arbol> <clave.asc> <huella>
#   <serie>      directorio con un subdirectorio por Release de la serie
#                vigente, tal como lo deja `download-series.sh`
#   <arbol>      directorio de salida; SE BORRA Y SE REHACE
#   <clave.asc>  la clave publica de firma de rFirma, en armadura ASCII
#   <huella>     la huella de la clave con la que se firman los indices.
#                La clave privada tiene que estar ya en el llavero (en el CI la
#                importa `.github/actions/import-signing-key`); aqui NO se crea
#                ninguna clave, nunca.
#
# Variables: GPG_PASSPHRASE_FILE, el fichero con la contrasena de la subclave
# (el que produce esa misma accion). Sin el, gpg pide la contrasena por
# terminal y en un runner eso es colgarse.
set -euo pipefail

# La unica salida para probar el arbol sin una clave privada delante. Se llama
# asi de feo A PROPOSITO y `.github/check-workflows.sh` prohibe que esta cadena
# aparezca en un workflow: sin ese candado, esto seria la manera de publicar un
# repositorio sin firmar y que nadie se enterase hasta que un cliente rechaza
# el indice.
SIN_FIRMA="SIN-FIRMA-SOLO-PRUEBAS"

if [ "$#" -ne 4 ]; then
    echo "uso: build-tree.sh <serie> <arbol> <clave.asc> <huella>" >&2
    exit 2
fi

serie="${1%/}"
arbol="${2%/}"
clave="$3"
huella="$4"

[ -d "$serie" ] || { echo "la serie '$serie' no existe" >&2; exit 1; }
[ -f "$clave" ] || { echo "la clave '$clave' no existe" >&2; exit 1; }

exe_de_la_version() {
    local dir="$1" exes sigs
    if [ ! -f "$dir/paquetes.json" ]; then
        echo "a la version $(basename "$dir") le falta el paquetes.json: sin el no se sabe cual es su instalador de Windows" >&2
        return 1
    fi
    mapfile -t exes < <("$manifiesto" files "$dir" nsis)
    mapfile -t sigs < <("$manifiesto" files "$dir" minisign | grep -v '\.app\.tar\.gz\.sig$' || true)
    if [ "${#exes[@]}" -ne 1 ] || [ "${#sigs[@]}" -ne 1 ] || [ "${sigs[0]}" != "${exes[0]}.sig" ]; then
        echo "a la version $(basename "$dir") le falta el .exe de Windows o su .sig" >&2
        return 1
    fi
    if [ ! -f "$dir/${exes[0]}" ] || [ ! -f "$dir/${sigs[0]}" ]; then
        echo "el manifiesto de $(basename "$dir") nombra ${exes[0]} y ${sigs[0]} y no estan en la Release" >&2
        return 1
    fi
    echo "${exes[0]}"
}

# La actualizacion de macOS no la traen las versiones de antes de macOS: sin ella, nada.
app_de_la_version() {
    local dir="$1" apps sigs
    mapfile -t apps < <("$manifiesto" files "$dir" updater)
    if [ "${#apps[@]}" -eq 0 ]; then
        return 0
    fi
    mapfile -t sigs < <("$manifiesto" files "$dir" minisign | grep '\.app\.tar\.gz\.sig$' || true)
    if [ "${#apps[@]}" -ne 1 ] || [ "${#sigs[@]}" -ne 1 ] || [ "${sigs[0]}" != "${apps[0]}.sig" ]; then
        echo "a la version $(basename "$dir") le falta la actualizacion de macOS o su .sig" >&2
        return 1
    fi
    if [ ! -f "$dir/${apps[0]}" ] || [ ! -f "$dir/${sigs[0]}" ]; then
        echo "el manifiesto de $(basename "$dir") nombra ${apps[0]} y ${sigs[0]} y no estan en la Release" >&2
        return 1
    fi
    echo "${apps[0]}"
}

# Las versiones de la serie, en orden de version y no de listado: el orden en
# que se importan los bundles es la historia del repositorio ostree, asi que
# tiene que ser el mismo en cada reconstruccion.
mapfile -t versiones < <(find "$serie" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort -V)

if [ "${#versiones[@]}" -eq 0 ]; then
    echo "la serie '$serie' no tiene ninguna version" >&2
    exit 1
fi

manifiesto="$(dirname "${BASH_SOURCE[0]}")/../../scripts/packages-manifest.sh"

# Los ficheros de un formato que el manifiesto nombra para una version.
paquetes_del_formato() {
    "$manifiesto" files "$1" "$2"
}

comprueba_los_paquetes_de_la_version() {
    local dir="$1" version formato nombre fichero
    version="$(basename "$dir")"
    if [ ! -f "$dir/paquetes.json" ]; then
        echo "a la version $version le falta el paquetes.json: sin el no se sabe cuales son sus paquetes" >&2
        return 1
    fi
    # Las versiones anteriores al canal de Arch no traen su paquete.
    for formato in flatpak deb rpm arch; do
        if [ "$formato" != arch ] && [ -z "$(paquetes_del_formato "$dir" "$formato")" ]; then
            echo "el manifiesto de la version $version no nombra ningun paquete $formato" >&2
            return 1
        fi
        while IFS= read -r nombre; do
            if [ ! -f "$dir/$nombre" ]; then
                echo "el manifiesto de $version nombra $nombre y no esta en la Release" >&2
                return 1
            fi
        done < <(paquetes_del_formato "$dir" "$formato")
    done
    for fichero in "$dir"/*.flatpak "$dir"/*.deb "$dir"/*.rpm "$dir"/*.pkg.tar.zst; do
        [ -e "$fichero" ] || continue
        nombre="$(basename "$fichero")"
        if ! "$manifiesto" files "$dir" | grep -qxF -- "$nombre"; then
            echo "la Release de $version trae $nombre y el manifiesto no lo nombra" >&2
            return 1
        fi
    done
}

for version in "${versiones[@]}"; do
    comprueba_los_paquetes_de_la_version "$serie/$version" || exit 1
done

# TODO PAQUETE SE TOMA POR NOMBRE DEL MANIFIESTO y nunca por glob:
# la descarga verifica lo que lista `SHA256SUMS`, pero no rechaza un asset de
# mas en la Release, y un glob serviria un fichero subido a mano.
exe_de=()
for version in "${versiones[@]}"; do
    exe_de+=("$(exe_de_la_version "$serie/$version")") || exit 1
done
app_de=()
for version in "${versiones[@]}"; do
    app_de+=("$(app_de_la_version "$serie/$version")") || exit 1
done

# Las herramientas, TODAS de golpe y por su nombre de paquete: que la
# publicacion se caiga a la mitad porque falta `createrepo_c` deja el arbol a
# medio construir y a quien lo mire buscando en el registro cual de los
# repositorios se quedo sin escribir.
faltan=()
for par in \
    ostree:ostree flatpak:flatpak \
    dpkg-scanpackages:dpkg-dev apt-ftparchive:apt-utils \
    createrepo_c:createrepo-c rpm:rpm gpg:gnupg gzip:gzip jq:jq \
    repo-add:pacman-package-manager bsdtar:libarchive-tools
do
    if ! command -v "${par%%:*}" > /dev/null 2>&1; then
        faltan+=("${par%%:*} (${par##*:})")
    fi
done
if [ "${#faltan[@]}" -ne 0 ]; then
    echo "faltan herramientas para construir el arbol: ${faltan[*]}" >&2
    echo "    sudo apt-get install -y ostree flatpak dpkg-dev apt-utils createrepo-c rpm gnupg jq pacman-package-manager makepkg libarchive-tools" >&2
    exit 1
fi

# ---------------------------------------------------------------- la firma --
# Cada indice se firma a su manera (ADR-0015): en apt se firma SOLO el
# indice (`InRelease`), en dnf el `repomd.xml` (`repo_gpgcheck=1`), en Arch
# cada paquete y el indice, y en ostree los commits y el `summary`. La clave es una sola.
if [ "$huella" = "$SIN_FIRMA" ]; then
    echo "  AVISO: arbol SIN FIRMAR ($SIN_FIRMA)."
    echo "         Vale para las pruebas y no vale para publicar: apt y dnf"
    echo "         rechazan un indice sin firma en cuanto alguien lo anade."
    firmar=0
else
    firmar=1
    gpg_args=(--batch --yes --local-user "$huella")
    if [ -n "${GPG_PASSPHRASE_FILE:-}" ]; then
        gpg_args+=(--pinentry-mode loopback --passphrase-file "$GPG_PASSPHRASE_FILE")
    fi
fi

# Firma separada y en armadura: es lo que consumen `Release.gpg` de apt y
# `repomd.xml.asc` de dnf.
firma_separada() {
    [ "$firmar" -eq 1 ] || return 0
    rm -f "$2"
    gpg "${gpg_args[@]}" --armor --detach-sign --output "$2" "$1"
}

# Pacman no admite la firma en armadura.
firma_separada_binaria() {
    [ "$firmar" -eq 1 ] || return 0
    gpg "${gpg_args[@]}" --no-armor --detach-sign --output "$1.sig" "$1"
}

# Firma en claro: `InRelease` es el `Release` con la firma dentro, y es el que
# apt prefiere —`Release` + `Release.gpg` se sirven ademas para los clientes
# viejos, que cuestan dos lineas—.
firma_en_claro() {
    [ "$firmar" -eq 1 ] || return 0
    rm -f "$2"
    gpg "${gpg_args[@]}" --clearsign --output "$2" "$1"
}

# EL AGENTE, CEBADO A MANO, y no es un apano: `flatpak build-sign` firma por
# gpgme y gpgme no sabe de `--passphrase-file`, asi que sin contrasena en la
# cache del agente se queda esperando un pinentry que en un runner no hay
# nadie para contestar. Una firma cualquiera hecha antes con `loopback` deja la
# contrasena en esa cache, y las dos ordenes de flatpak van detras.
ceba_el_agente() {
    [ "$firmar" -eq 1 ] || return 0
    [ -n "${GPG_PASSPHRASE_FILE:-}" ] || return 0
    printf 'ceba el agente' | gpg "${gpg_args[@]}" --detach-sign --output /dev/null
}

rm -rf "$arbol"
mkdir -p "$arbol/flatpak" "$arbol/apt" "$arbol/rpm" "$arbol/arch" "$arbol/windows" "$arbol/macos"

# La clave publica no la genera nada: es la misma que firma las Releases, y
# aqui se copia tal cual para que apt y dnf la encuentren en la ruta que dicen
# las ordenes de alta publicadas.
cp "$clave" "$arbol/rfirma.asc"

# ------------------------------------------------------------- 1. el ostree --
# `ostree init` DELANTE (cabo 1 del ID-173): `flatpak build-import-bundle` no
# crea el repositorio y falla si no existe. `--mode=archive` porque esto lo
# sirve un servidor web con ficheros sueltos, no un cliente local.
echo "  ostree: inicializando el repositorio"
ostree init --mode=archive --repo="$arbol/flatpak"

# TODOS los bundles y EN ORDEN DE VERSION (cabo 2 del ID-173): la historia del
# repositorio es exactamente lo que se importe aqui, asi que saltarse una
# version es borrarla del canal. `--no-update-summary` porque el summary se
# escribe UNA vez al final, ya con todo dentro y firmado.
for version in "${versiones[@]}"; do
    while IFS= read -r nombre; do
        bundle="$serie/$version/$nombre"
        echo "  ostree: importando $version ($(basename "$bundle"))"
        flatpak build-import-bundle --no-update-summary "$arbol/flatpak" "$bundle"
    done < <(paquetes_del_formato "$serie/$version" flatpak)
done

# RE-FIRMAR SIEMPRE (cabo 3 del ID-173). La firma no viaja dentro del bundle:
# es metadato desacoplado del commit, asi que un repositorio recien reimportado
# tiene los commits buenos y ninguna firma. Firmar no altera el checksum del
# commit —esa es toda la razon de que reconstruir no obligue a redescargar—,
# de modo que aqui no hay nada que decidir: se firma en cada reconstruccion.
ceba_el_agente
if [ "$firmar" -eq 1 ]; then
    echo "  ostree: firmando los commits y el summary"
    flatpak build-sign --gpg-sign="$huella" "$arbol/flatpak"
    flatpak build-update-repo --gpg-sign="$huella" "$arbol/flatpak"
else
    flatpak build-update-repo "$arbol/flatpak"
fi

# EL `.flatpakref` es la instalacion de un clic de la landing, y lleva la clave
# DENTRO —en binario y en base64, que es como lo quiere flatpak—: quien lo abre
# no tiene que anadir ninguna clave a mano. `RuntimeRepo` es lo que hace que
# flatpak sepa de donde sacar el runtime de GNOME, que no viaja en el bundle.
clave_binaria="$(gpg --dearmor < "$clave" | base64 -w0)"
if [ -z "$clave_binaria" ]; then
    echo "la clave '$clave' no esta en armadura ASCII: sin ella el" >&2
    echo ".flatpakref no lleva clave y la instalacion de un clic no verifica" >&2
    echo "nada. Se exporta con: gpg --armor --export <huella>" >&2
    exit 1
fi
{
    echo "[Flatpak Ref]"
    echo "Title=rFirma"
    echo "Name=me.sgomez.rfirma"
    echo "Branch=stable"
    echo "Url=https://rfirma.com/flatpak/"
    echo "IsRuntime=false"
    echo "RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo"
    echo "GPGKey=$clave_binaria"
} > "$arbol/rfirma.flatpakref"

# EL `.flatpakrepo` es la via de instalacion que anuncia la landing (ID-507): un
# remoto dado de alta asi es un remoto normal, que GNOME Software incluye en la
# busqueda. El formato no tiene `RuntimeRepo`; por eso las ordenes publicadas dan
# de alta Flathub antes.
{
    echo "[Flatpak Repo]"
    echo "Title=rFirma"
    echo "Url=https://rfirma.com/flatpak/"
    echo "Homepage=https://rfirma.com"
    echo "Comment=Firma electrónica con certificado, sin Java"
    echo "Description=Repositorio de rFirma, la aplicación nativa para firmar documentos con tu certificado electrónico"
    echo "Icon=https://rfirma.com/apple-touch-icon.png"
    echo "GPGKey=$clave_binaria"
} > "$arbol/rfirma.flatpakrepo"

# ---------------------------------------------------------------- 2. el apt --
# `pool/` con TODAS las versiones de la serie y un solo `dists/stable`: un
# repositorio por distribucion no tiene sentido aqui porque el `.deb` vale
# igual en Debian y en Ubuntu (dependencias debiles, ADR-0013).
echo "  apt: montando pool y dists/stable"
mkdir -p "$arbol/apt/pool/main/r/rfirma" "$arbol/apt/dists/stable/main/binary-amd64"
for version in "${versiones[@]}"; do
    while IFS= read -r nombre; do
        cp "$serie/$version/$nombre" "$arbol/apt/pool/main/r/rfirma/"
    done < <(paquetes_del_formato "$serie/$version" deb)
done

release_tmp="$(mktemp)"
trap 'rm -f "$release_tmp"' EXIT
(
    cd "$arbol/apt"
    # `--multiversion` para que las versiones viejas de la serie sigan en el
    # indice: un cliente que fija una version tiene que poder instalarla.
    # `dpkg-scanpackages` ordena su salida, asi que el `Packages` es el mismo
    # en cada reconstruccion.
    dpkg-scanpackages --multiversion pool/main > dists/stable/main/binary-amd64/Packages 2> /dev/null
    gzip -9 -n -c dists/stable/main/binary-amd64/Packages \
        > dists/stable/main/binary-amd64/Packages.gz

    # `Suites: stable` en el `.sources` de la landing solo funciona si aqui hay
    # un `dists/stable` de verdad: es toda la razon de no montar un repositorio
    # plano.
    #
    # La salida va a un fichero de fuera y se mueve despues: `apt-ftparchive
    # release` recorre el directorio que se le da, asi que escribir el `Release`
    # dentro de el mientras lo recorre lo haria aparecer en su propia lista de
    # resumenes.
    apt-ftparchive \
        -o APT::FTPArchive::Release::Origin=rFirma \
        -o APT::FTPArchive::Release::Label=rFirma \
        -o APT::FTPArchive::Release::Suite=stable \
        -o APT::FTPArchive::Release::Codename=stable \
        -o APT::FTPArchive::Release::Architectures=amd64 \
        -o APT::FTPArchive::Release::Components=main \
        -o APT::FTPArchive::Release::Description="rFirma para Debian, Ubuntu y derivadas" \
        release dists/stable > "$release_tmp"
    mv "$release_tmp" dists/stable/Release
    chmod 644 dists/stable/Release
)

firma_en_claro "$arbol/apt/dists/stable/Release" "$arbol/apt/dists/stable/InRelease"
firma_separada "$arbol/apt/dists/stable/Release" "$arbol/apt/dists/stable/Release.gpg"

# El `.sources` servido es EL MISMO que enseña la landing, y se sirve para que
# el alta sea una descarga en vez de un copiar y pegar. `Signed-By` con una
# ruta de fichero es lo que sustituye a `apt-key`, retirado.
cat > "$arbol/apt/rfirma.sources" <<'EOF'
Types: deb
URIs: https://rfirma.com/apt/
Suites: stable
Components: main
Signed-By: /usr/share/keyrings/rfirma.asc
EOF

# ---------------------------------------------------------------- 3. el dnf --
for version in "${versiones[@]}"; do
    while IFS= read -r nombre; do
        paquete="$serie/$version/$nombre"
        # `RSAHEADER`, `DSAHEADER`, `SIGGPG` y `SIGPGP` son las cabeceras donde
        # reside la firma segun el algoritmo y la version de RPM (claves RSA
        # modernas van en `RSAHEADER`). Sin ninguna de ellas, el paquete NO esta
        # firmado y `gpgcheck=1` lo rechazaria en la maquina de quien instala.
        # Se mira aqui —y no solo en `release.yml`— porque este es el ultimo
        # sitio donde el fichero se toca antes de servirse. En el modo sin
        # firma no se mira: ahi no hay ninguna clave delante y el arbol entero
        # es inservible para publicar, que es justo lo que dice su nombre.
        if [ "$firmar" -eq 1 ]; then
            sig="$(rpm -qp --nosignature --qf '%|RSAHEADER?{%{RSAHEADER:pgpsig}}|%|DSAHEADER?{%{DSAHEADER:pgpsig}}|%|SIGGPG?{%{SIGGPG:pgpsig}}|%|SIGPGP?{%{SIGPGP:pgpsig}}|' "$paquete" 2> /dev/null || true)"
            if [ -z "$sig" ]; then
                echo "el paquete $(basename "$paquete") no lleva firma dentro" >&2
                echo "se firma en release.yml, ANTES del SHA256SUMS y de la" >&2
                echo "atestacion: firmarlo despues cambia sus bytes (ID-144)." >&2
                exit 1
            fi
        fi
        cp "$paquete" "$arbol/rpm/"
    done < <(paquetes_del_formato "$serie/$version" rpm)
done

echo "  dnf: generando repodata"
# `--no-database` porque los sqlite del indice solo los usa yum viejo y son la
# mitad del peso; dnf lee el XML.
# gzip explicito: createrepo_c 1.x pasa a zstd por omision y cambiaria el formato publicado.
createrepo_c --quiet --no-database --general-compress-type=gz "$arbol/rpm"
firma_separada "$arbol/rpm/repodata/repomd.xml" "$arbol/rpm/repodata/repomd.xml.asc"

# El `.repo` servido, igual que el `.sources` de apt y con la MISMA URL literal
# que la landing. Los dos interruptores a 1 y no uno: `repo_gpgcheck` verifica
# el `repomd.xml.asc` de arriba y `gpgcheck` la firma de dentro de cada `.rpm`.
cat > "$arbol/rpm/rfirma.repo" <<'EOF'
[rfirma]
name=rfirma
baseurl=https://rfirma.com/rpm/
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=https://rfirma.com/rfirma.asc
EOF

# --------------------------------------------------------------- 4. el arch --
paquetes_de_arch=()
for version in "${versiones[@]}"; do
    while IFS= read -r nombre; do
        cp "$serie/$version/$nombre" "$arbol/arch/"
        firma_separada_binaria "$arbol/arch/$nombre"
        paquetes_de_arch+=("$nombre")
    done < <(paquetes_del_formato "$serie/$version" arch)
done

if [ "${#paquetes_de_arch[@]}" -eq 0 ]; then
    echo "  arch: ninguna version trae paquete de Arch, no hay indice"
else
    echo "  arch: generando el indice"
    # El indice de pacman guarda una sola version por paquete: la ultima que se anade.
    (cd "$arbol/arch" && repo-add --quiet rfirma.db.tar.gz "${paquetes_de_arch[@]}")
    for indice in db files; do
        # `repo-add` deja `rfirma.db` como enlace; se sirve el fichero.
        mv -f "$arbol/arch/rfirma.$indice.tar.gz" "$arbol/arch/rfirma.$indice"
        firma_separada_binaria "$arbol/arch/rfirma.$indice"
    done
fi

# --------------------------------------------------------------- 5. windows --
# `latest.json` es el endpoint estable del updater y anuncia solo la version
# mas alta; una candidata (`-rc.N`) no se sirve ni se anuncia nunca.
echo "  windows: colocando los instaladores y latest.json"
ultima=""
for i in "${!versiones[@]}"; do
    [[ "${versiones[$i]}" == *-* ]] && continue
    cp "$serie/${versiones[$i]}/${exe_de[$i]}" "$serie/${versiones[$i]}/${exe_de[$i]}.sig" "$arbol/windows/"
    ultima="$i"
done
if [ -z "$ultima" ]; then
    echo "la serie no tiene ninguna version que no sea candidata: no hay instalador de Windows que anunciar" >&2
    exit 1
fi
exe_ultimo="${exe_de[$ultima]}"
jq -n \
    --arg version "${versiones[$ultima]#v}" \
    --arg fecha "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --arg url "https://rfirma.com/windows/$(jq -rn --arg f "$exe_ultimo" '$f | @uri')" \
    --rawfile firma "$arbol/windows/$exe_ultimo.sig" \
    '{version: $version, notes: "", pub_date: $fecha,
      platforms: {"windows-x86_64": {signature: ($firma | rtrimstr("\n")), url: $url}}}' \
    > "$arbol/windows/latest.json"

# ----------------------------------------------------------------- 6. macos --
# Como `windows/`, con las versiones estables que traen la actualizacion de macOS y su `.dmg`.
echo "  macos: colocando las actualizaciones y latest.json"
ultima_app=""
for i in "${!versiones[@]}"; do
    [[ "${versiones[$i]}" == *-* ]] && continue
    [ -n "${app_de[$i]}" ] || continue
    cp "$serie/${versiones[$i]}/${app_de[$i]}" "$serie/${versiones[$i]}/${app_de[$i]}.sig" "$arbol/macos/"
    while IFS= read -r nombre; do
        cp "$serie/${versiones[$i]}/$nombre" "$arbol/macos/"
    done < <(paquetes_del_formato "$serie/${versiones[$i]}" dmg)
    ultima_app="$i"
done
if [ -z "$ultima_app" ]; then
    echo "  macos: ninguna version estable trae la actualizacion de macOS, no hay latest.json"
else
    app_ultima="${app_de[$ultima_app]}"
    jq -n \
        --arg version "${versiones[$ultima_app]#v}" \
        --arg fecha "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
        --arg url "https://rfirma.com/macos/$(jq -rn --arg f "$app_ultima" '$f | @uri')" \
        --rawfile firma "$arbol/macos/$app_ultima.sig" \
        '{version: $version, notes: "", pub_date: $fecha,
          platforms: {"darwin-aarch64": {signature: ($firma | rtrimstr("\n")), url: $url}}}' \
        > "$arbol/macos/latest.json"
fi

echo "OK  arbol construido en $arbol con ${#versiones[@]} version(es): ${versiones[*]}"
