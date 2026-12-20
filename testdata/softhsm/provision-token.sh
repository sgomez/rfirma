#!/usr/bin/env bash
#
# Provisiona los tokens SoftHSM `rfirma-test` y `rfirma-test-ecc` que necesitan
# las pruebas de **grada B** (ADR-0014). Es idempotente: se puede ejecutar tantas
# veces como haga falta y solo escribe lo que falte, asi que `just check` lo llama
# siempre.
#
# El material sale de testdata/fnmt/, que es publico por diseno: lo publica la
# FNMT con la contrasena incluida. El certificado personal del titular no
# interviene aqui ni en ningun otro punto del proyecto.
#
# En `rfirma-test` se importan CINCO certificados y CINCO claves privadas, todos
# de clave RSA:
#
#   id 01  FNMT-ACTIVO-99999999R     clave + certificado  (camino feliz)
#   id 02  FNMT-CADUCADO-99999999R   clave + certificado  (caduco en 2020)
#   id 03  FNMT-REVOCADO-99999999R   clave + certificado  (revocado en 2024)
#   id 04  FNMT-GEMELO-99999999R     clave + certificado  (par de claves activo)
#   id 05  FNMT-GEMELO-99999999R     clave + certificado  (par de claves caducado)
#   id 06  FNMT-CA-EMISORA           solo certificado     (de CA, para ADR-0025)
#
# En `rfirma-test-ecc`, uno solo, de curva eliptica P-256:
#
#   id 01  FNMT-ACTIVO-ECC-99949991H clave + certificado  (camino feliz EC)
#
# En `rfirma-test-rsa-large`, dos claves RSA que la FNMT no emite de prueba y que
# cualquier CA con RSA emitira desde 2027, cada una con un certificado
# autofirmado que se genera aqui y no se versiona:
#
#   id 01  RSA-3072-PRUEBAS         clave + certificado
#   id 02  RSA-4096-PRUEBAS         clave + certificado
#
# En `rfirma-test-2027`, los casos del kit publicado el 17/12/2026 que las pruebas
# usan: un NIE de cada rama y un sello de entidad de curva eliptica:
#
#   id 01  FNMT-NIE-ECC-X0000000T    clave + certificado  (ciudadano con NIE, P-256)
#   id 02  FNMT-NIE-RSA-X0000000T    clave + certificado  (ciudadano con NIE, RSA 2048)
#   id 03  FNMT-SELLO-ECC-Q0000000J  clave + certificado  (sello de entidad, P-256)
#
# En `rfirma-test-representative`, los tres perfiles de representacion del
# kit, cada uno con su revocado:
#
#   id 01  FNMT-REPRESENTANTE-PJ             clave + certificado  (persona juridica)
#   id 02  FNMT-REPRESENTANTE-PJ-REVOCADO    clave + certificado
#   id 03  FNMT-REPRESENTANTE-ESPJ           clave + certificado  (entidad sin personalidad juridica)
#   id 04  FNMT-REPRESENTANTE-ESPJ-REVOCADO  clave + certificado
#   id 05  FNMT-REPRESENTANTE-RAUS           clave + certificado  (administrador unico)
#   id 06  FNMT-REPRESENTANTE-RAUS-REVOCADO  clave + certificado
#
# En `rfirma-test-representative-2`, solo el activo de persona
# juridica, con el mismo CKA_ID y la misma etiqueta que en el token anterior:
# el mismo certificado en dos almacenes distintos, para probar la agrupacion
# «una fila por certificado» contra datos reales.
#
#   id 01  FNMT-REPRESENTANTE-PJ             clave + certificado
#
# Van en tokens separados porque la clase de clave se elige por el certificado y
# no por la ranura: con los dos en el mismo token, cualquier prueba que busque
# «el certificado activo» encontraria dos y firmaria con el que no toca.
#
# El caducado y el revocado llevan su clave (#100) para que el filtro de
# certificados firmables (ID-07) no los haga desaparecer del listado: sin
# clave privada emparejada por CKA_ID no se ofrecen, y lo que estas dos
# pruebas de estado necesitan es que SIGAN saliendo, solo que clasificados
# como caducado y como revocado y no como en vigor.
#
# Los dos GEMELOS comparten CKA_LABEL y tienen CKA_ID y par de claves distintos:
# reproducen lo medido en un perfil de Firefox de verdad, donde dos claves
# privadas comparten etiqueta. Buscar la clave por etiqueta devolveria una de
# las dos arbitrariamente y se firmaria con la clave equivocada sin que nadie se
# entere; emparejar por CKA_ID es lo que lo impide (#98, ID-06).
#
# `softhsm2-util --import` no admite PKCS#12 (falla con «Could not read the
# PKCS#8 file»), asi que el .p12 se parte con OpenSSL y los objetos se escriben
# con pkcs11-tool. Los .p12 de la FNMT usan cifrado antiguo: OpenSSL 3 exige
# `-legacy`.

set -euo pipefail

pin="1234"
so_pin="3737"

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$here/platform.sh"
source "$here/token.sh"
kit="$here/../fnmt"

for tool in softhsm2-util pkcs11-tool openssl; do
    command -v "$tool" >/dev/null || {
        echo "falta: $tool" >&2
        echo "  $install_tools" >&2
        exit 1
    }
done

[ -f "$module" ] || {
    echo "falta el modulo PKCS#11: $module" >&2
    echo "  $install_softhsm" >&2
    exit 1
}

# SoftHSM busca su configuracion en $SOFTHSM2_CONF, luego en
# ~/.config/softhsm2/softhsm2.conf y solo despues en /etc. El paquete de Debian
# deja el almacen en /var/lib/softhsm/tokens, que no es escribible sin sudo, asi
# que se escribe una configuracion de usuario cuando no hay ninguna.
conf="${SOFTHSM2_CONF:-$HOME/.config/softhsm2/softhsm2.conf}"
if [ ! -f "$conf" ]; then
    tokendir="$HOME/.local/share/softhsm/tokens"
    mkdir -p "$(dirname "$conf")" "$tokendir"
    cat > "$conf" <<CONF
directories.tokendir = $tokendir
objectstore.backend = file
log.level = ERROR
CONF
    echo "escrita la configuracion de SoftHSM en $conf"
fi
export SOFTHSM2_CONF="$conf"

# Se listan por tipo para no tener que adivinar a que objeto pertenece cada
# linea «label:» de la salida de pkcs11-tool.
list_objects() {
    pkcs11-tool --module "$module" --slot "$slot" \
        --login --pin "$pin" --list-objects --type "$1"
}

# Deja inicializado el token indicado y apunta a el las importaciones que sigan.
use_token() {
    token_label="$1"
    local serials
    serials="$(softhsm_serials_of "$token_label")"
    if [ -z "$serials" ]; then
        softhsm2-util --init-token --free --label "$token_label" \
            --so-pin "$so_pin" --pin "$pin" >/dev/null
        echo "token $token_label inicializado"
    fi
    slot="$(softhsm_slot_of "$token_label")"
    certificates="$(list_objects cert)"
    private_keys="$(list_objects privkey)"
}

workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

# La idempotencia mira el CKA_ID y no la etiqueta: los dos gemelos comparten
# etiqueta, asi que buscarlos por ella daria por importado el segundo en cuanto
# estuviera el primero.
has_id() {
    grep -q "ID:[[:space:]]*$2[[:space:]]*$" <<<"$1"
}

# import_certificate <fichero .p12> <contrasena> <id> <etiqueta>
import_certificate() {
    local p12="$1" password="$2" id="$3" label="$4"
    has_id "$certificates" "$id" && return 0
    openssl pkcs12 -in "$p12" -passin "pass:$password" -clcerts -nokeys -legacy \
        | openssl x509 -outform DER -out "$workdir/cert.der"
    pkcs11-tool --module "$module" --slot "$slot" --login --pin "$pin" \
        --write-object "$workdir/cert.der" --type cert --id "$id" --label "$label" \
        >/dev/null
    echo "importado el certificado $label (id $id)"
}

# import_ca_certificate <fichero .p12> <contrasena> <id> <etiqueta>
#
# La CA emisora viaja dentro del .p12 (ADR-0025), sin fichero aparte.
import_ca_certificate() {
    local p12="$1" password="$2" id="$3" label="$4"
    has_id "$certificates" "$id" && return 0
    openssl pkcs12 -in "$p12" -passin "pass:$password" -cacerts -nokeys -legacy \
        | openssl x509 -outform DER -out "$workdir/cert.der"
    pkcs11-tool --module "$module" --slot "$slot" --login --pin "$pin" \
        --write-object "$workdir/cert.der" --type cert --id "$id" --label "$label" \
        >/dev/null
    echo "importado el certificado de CA $label (id $id)"
}

# import_private_key <fichero .p12> <contrasena> <id> <etiqueta>
import_private_key() {
    local p12="$1" password="$2" id="$3" label="$4"
    has_id "$private_keys" "$id" && return 0
    openssl pkcs12 -in "$p12" -passin "pass:$password" -nocerts -nodes -legacy \
        | openssl pkcs8 -topk8 -nocrypt -outform DER -out "$workdir/key.der"
    pkcs11-tool --module "$module" --slot "$slot" --login --pin "$pin" \
        --write-object "$workdir/key.der" --type privkey --id "$id" --label "$label" \
        >/dev/null
    echo "importada la clave privada $label (id $id)"
}

use_token "rfirma-test"

import_private_key "$kit/active-rsa.p12"  "1234"         "01" "FNMT-ACTIVO-99999999R"
import_certificate "$kit/active-rsa.p12"  "1234"         "01" "FNMT-ACTIVO-99999999R"
import_private_key "$kit/expired-rsa.p12" "G5cp,fYC9gje" "02" "FNMT-CADUCADO-99999999R"
import_certificate "$kit/expired-rsa.p12" "G5cp,fYC9gje" "02" "FNMT-CADUCADO-99999999R"
import_private_key "$kit/revoked-rsa.p12" "1234"         "03" "FNMT-REVOCADO-99999999R"
import_certificate "$kit/revoked-rsa.p12" "1234"         "03" "FNMT-REVOCADO-99999999R"

# Los gemelos: misma etiqueta, distinto CKA_ID, distinto par de claves.
import_private_key "$kit/active-rsa.p12"  "1234"         "04" "FNMT-GEMELO-99999999R"
import_certificate "$kit/active-rsa.p12"  "1234"         "04" "FNMT-GEMELO-99999999R"
import_private_key "$kit/expired-rsa.p12" "G5cp,fYC9gje" "05" "FNMT-GEMELO-99999999R"
import_certificate "$kit/expired-rsa.p12" "G5cp,fYC9gje" "05" "FNMT-GEMELO-99999999R"

import_ca_certificate "$kit/active-rsa.p12" "1234" "06" "FNMT-CA-EMISORA"

echo "token $token_label listo en $module"

use_token "rfirma-test-ecc"

import_private_key "$kit/active-ecc.p12"  "1234"         "01" "FNMT-ACTIVO-ECC-99949991H"
import_certificate "$kit/active-ecc.p12"  "1234"         "01" "FNMT-ACTIVO-ECC-99949991H"

echo "token $token_label listo en $module"

delete_object() {
    pkcs11-tool --module "$module" --slot "$slot" --login --pin "$pin" \
        --delete-object --type "$1" --id "$2" >/dev/null
}

# import_self_signed_rsa <bits> <id> <etiqueta>
import_self_signed_rsa() {
    local bits="$1" id="$2" label="$3"
    has_id "$certificates" "$id" && has_id "$private_keys" "$id" && return 0
    has_id "$certificates" "$id" && delete_object cert "$id"
    has_id "$private_keys" "$id" && delete_object privkey "$id"
    openssl req -x509 -newkey "rsa:$bits" -nodes -days 3650 -sha256 \
        -subj "/C=ES/CN=$label" -addext "basicConstraints=critical,CA:FALSE" -addext "keyUsage=critical,digitalSignature" \
        -keyout "$workdir/large-key.pem" -outform DER -out "$workdir/large-cert.der" 2>/dev/null
    openssl pkcs8 -topk8 -nocrypt -in "$workdir/large-key.pem" -outform DER -out "$workdir/large-key.der"
    pkcs11-tool --module "$module" --slot "$slot" --login --pin "$pin" \
        --write-object "$workdir/large-key.der" --type privkey --id "$id" --label "$label" >/dev/null
    pkcs11-tool --module "$module" --slot "$slot" --login --pin "$pin" \
        --write-object "$workdir/large-cert.der" --type cert --id "$id" --label "$label" >/dev/null
    echo "generado $label (id $id, RSA $bits)"
}

use_token "rfirma-test-rsa-large"

import_self_signed_rsa 3072 "01" "RSA-3072-PRUEBAS"
import_self_signed_rsa 4096 "02" "RSA-4096-PRUEBAS"

echo "token $token_label listo en $module"

use_token "rfirma-test-2027"

import_private_key "$kit/nie-ecc.p12"  "1234" "01" "FNMT-NIE-ECC-X0000000T"
import_certificate "$kit/nie-ecc.p12"  "1234" "01" "FNMT-NIE-ECC-X0000000T"
import_private_key "$kit/nie-rsa.p12"  "1234" "02" "FNMT-NIE-RSA-X0000000T"
import_certificate "$kit/nie-rsa.p12"  "1234" "02" "FNMT-NIE-RSA-X0000000T"
import_private_key "$kit/seal-ecc.p12" "1234" "03" "FNMT-SELLO-ECC-Q0000000J"
import_certificate "$kit/seal-ecc.p12" "1234" "03" "FNMT-SELLO-ECC-Q0000000J"

echo "token $token_label listo en $module"

use_token "rfirma-test-representative"

import_private_key "$kit/representative-legal-entity-rsa.p12"                 "1234" "01" "FNMT-REPRESENTANTE-PJ"
import_certificate "$kit/representative-legal-entity-rsa.p12"                 "1234" "01" "FNMT-REPRESENTANTE-PJ"
import_private_key "$kit/representative-legal-entity-revoked-rsa.p12"         "1234" "02" "FNMT-REPRESENTANTE-PJ-REVOCADO"
import_certificate "$kit/representative-legal-entity-revoked-rsa.p12"         "1234" "02" "FNMT-REPRESENTANTE-PJ-REVOCADO"
import_private_key "$kit/representative-unincorporated-entity-rsa.p12"        "1234" "03" "FNMT-REPRESENTANTE-ESPJ"
import_certificate "$kit/representative-unincorporated-entity-rsa.p12"        "1234" "03" "FNMT-REPRESENTANTE-ESPJ"
import_private_key "$kit/representative-unincorporated-entity-revoked-rsa.p12" "1234" "04" "FNMT-REPRESENTANTE-ESPJ-REVOCADO"
import_certificate "$kit/representative-unincorporated-entity-revoked-rsa.p12" "1234" "04" "FNMT-REPRESENTANTE-ESPJ-REVOCADO"
import_private_key "$kit/representative-sole-administrator-rsa.p12"           "1234" "05" "FNMT-REPRESENTANTE-RAUS"
import_certificate "$kit/representative-sole-administrator-rsa.p12"           "1234" "05" "FNMT-REPRESENTANTE-RAUS"
import_private_key "$kit/representative-sole-administrator-revoked-rsa.p12"   "1234" "06" "FNMT-REPRESENTANTE-RAUS-REVOCADO"
import_certificate "$kit/representative-sole-administrator-revoked-rsa.p12"   "1234" "06" "FNMT-REPRESENTANTE-RAUS-REVOCADO"

echo "token $token_label listo en $module"

use_token "rfirma-test-representative-2"

import_private_key "$kit/representative-legal-entity-rsa.p12" "1234" "01" "FNMT-REPRESENTANTE-PJ"
import_certificate "$kit/representative-legal-entity-rsa.p12" "1234" "01" "FNMT-REPRESENTANTE-PJ"

echo "token $token_label listo en $module"
