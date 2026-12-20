#!/usr/bin/env bash
#
# Instala (`install`), reinstala (`reinstall`) o quita (`uninstall`) todos los certificados de pruebas en
# SoftHSM: los tokens `rfirma-test`, `rfirma-test-ecc`, `rfirma-test-rsa-large`, `rfirma-test-2027`, `rfirma-test-representative`
# y `rfirma-test-representative-2` de las pruebas y, si el kit de la
# FNMT esta en el equipo, el token `rfirma-kit` con los dos casos que las
# pruebas no traen: un seudonimo y un CN largo de representante. El kit no
# esta en el repositorio; se busca en $RFIRMA_TEST_CERTS o en
# ~/.local/share/rfirma-test-certs (docs/research/token-pkcs11-pruebas.md).
#
# `install` es idempotente: si `rfirma-kit` ya tiene la clave y el certificado de
# cada entrada, no escribe nada y la ranura no cambia. `reinstall` borra todos los
# tokens y los vuelve a crear. Ambos toman el cerrojo `$SOFTHSM2_CONF.lock`, que espera
# `scripts/token-per-test.sh` antes de copiar el almacen.

set -euo pipefail

kit="${RFIRMA_TEST_CERTS:-$HOME/.local/share/rfirma-test-certs}"
token_label="rfirma-kit"
pin="1234"
so_pin="3737"
export SOFTHSM2_CONF="${SOFTHSM2_CONF:-$HOME/.config/softhsm2/softhsm2.conf}"

rsa="$kit/Claves RSA"

# etiqueta | contrasena | .p12
selection=(
    "KIT-REPRESENTANTE|1234|$rsa/AC Representación/Certificados pruebas Representante/Nuevos perfiles No SMIME/FNMT_PER_JUR_NOSMIME.p12"
    "KIT-SEUDONIMO|1234|$rsa/AC Sector Público/Empleado Público con Seudónimo/Antiguo perfil/Activo/SP_Empleado_público_Seudonimo.p12"
)

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$here/platform.sh"
source "$here/token.sh"

delete_token() {
    local serials serial
    serials="$(softhsm_serials_of "$1")"
    for serial in $serials; do
        softhsm2-util --delete-token --serial "$serial" >/dev/null
        echo "token $1 borrado"
    done
}

uninstall() {
    local label
    for label in "$token_label" rfirma-test rfirma-test-ecc rfirma-test-rsa-large \
        rfirma-test-2027 rfirma-test-representative rfirma-test-representative-2; do
        delete_token "$label"
    done
}

write_object() {
    pkcs11-tool --module "$module" --slot "$slot" --login --pin "$pin" \
        --write-object "$1" --type "$2" --id "$3" --label "$4" >/dev/null
}

lock_store() {
    command -v flock >/dev/null || return 0
    mkdir -p "$(dirname "$SOFTHSM2_CONF")"
    exec 9>"$SOFTHSM2_CONF.lock"
    flock 9
}

has_object() {
    local objects
    objects="$(pkcs11-tool --module "$module" --slot "$slot" --login --pin "$pin" \
        --list-objects --type "$1")"
    awk -v id="$2" -v label="$3" '
        /^[A-Za-z]/ { if (found_id && found_label) ok = 1; found_id = found_label = 0 }
        $1 == "label:" { sub(/^[[:space:]]*label:[[:space:]]*/, ""); found_label = ($0 == label) }
        $1 == "ID:" { found_id = ($2 == id) }
        END { if (found_id && found_label) ok = 1; exit !ok }' <<<"$objects"
}

kit_is_complete() {
    [ -n "$(softhsm_serials_of "$token_label")" ] || return 1
    slot="$(softhsm_slot_of "$token_label")"
    local entry label id index=0
    for entry in "${selection[@]}"; do
        IFS='|' read -r label _ _ <<<"$entry"
        index=$((index + 1))
        id="$(printf '%02x' "$index")"
        has_object privkey "$id" "$label" || return 1
        has_object cert "$id" "$label" || return 1
    done
}

install() {
    "$here/provision-token.sh"
    [ -d "$kit" ] || {
        echo "sin kit de la FNMT en $kit: no se instala $token_label"
        return 0
    }
    if kit_is_complete; then
        echo "token $token_label ya completo: nada que instalar"
        return 0
    fi
    delete_token "$token_label"
    softhsm2-util --init-token --free --label "$token_label" \
        --so-pin "$so_pin" --pin "$pin" >/dev/null
    slot="$(softhsm_slot_of "$token_label")"

    local workdir index=0 entry label password p12 id
    workdir="$(mktemp -d)"
    trap 'rm -rf "$workdir"' RETURN
    for entry in "${selection[@]}"; do
        IFS='|' read -r label password p12 <<<"$entry"
        index=$((index + 1))
        id="$(printf '%02x' "$index")"
        openssl pkcs12 -in "$p12" -passin "pass:$password" -nocerts -nodes -legacy \
            | openssl pkcs8 -topk8 -nocrypt -outform DER -out "$workdir/key.der"
        openssl pkcs12 -in "$p12" -passin "pass:$password" -clcerts -nokeys -legacy \
            | openssl x509 -outform DER -out "$workdir/cert.der"
        write_object "$workdir/key.der" privkey "$id" "$label"
        write_object "$workdir/cert.der" cert "$id" "$label"
        echo "importado $label (id $id)"
    done
    echo "token $token_label listo, PIN $pin"
}

case "${1:-}" in
    install)
        lock_store
        install
        ;;
    reinstall)
        lock_store
        uninstall
        install
        ;;
    uninstall)
        lock_store
        uninstall
        ;;
    *)
        echo "uso: $0 install|reinstall|uninstall" >&2
        exit 2
        ;;
esac
