#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
certs="$root/testdata/softhsm/certs.sh"
fnmt="$root/testdata/fnmt"
source "$root/testdata/softhsm/platform.sh"
source "$root/testdata/softhsm/token.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/tokens"
printf 'directories.tokendir = %s\nobjectstore.backend = file\nlog.level = ERROR\n' \
    "$work/tokens" >"$work/softhsm2.conf"
export SOFTHSM2_CONF="$work/softhsm2.conf"

export RFIRMA_TEST_CERTS="$work/kit"
representative="$RFIRMA_TEST_CERTS/Claves RSA/AC Representación/Certificados pruebas Representante/Nuevos perfiles No SMIME"
pseudonym="$RFIRMA_TEST_CERTS/Claves RSA/AC Sector Público/Empleado Público con Seudónimo/Antiguo perfil/Activo"
mkdir -p "$representative" "$pseudonym"
cp "$fnmt/representative-legal-entity-rsa.p12" "$representative/FNMT_PER_JUR_NOSMIME.p12"
cp "$fnmt/pseudonym-rsa.p12" "$pseudonym/SP_Empleado_público_Seudonimo.p12"

fail() {
    echo "FALLO ($1): $2" >&2
    exit 1
}

slots_of() {
    local listing
    listing="$(pkcs11-tool --module "$module" -L)"
    awk -v label="$1" '
        /^Slot [0-9]+ \(0x[0-9a-f]+\)/ { slot = $3; gsub(/[():]/, "", slot) }
        /^  token label/ { sub(/^  token label *: /, ""); if ($0 == label) print slot }' <<<"$listing"
}

slot_of() {
    local found
    found="$(slots_of "$1")"
    [ "$(grep -c . <<<"$found")" = 1 ] || fail "$2" "esperaba un token $1 y hay: ${found:-ninguno}"
    printf '%s\n' "$found"
}

ids_of() {
    local listing
    listing="$(pkcs11-tool --module "$module" --slot "$1" --login --pin 1234 --list-objects --type "$2" 2>/dev/null)"
    awk '$1 == "ID:" { print $2 }' <<<"$listing" | sort | paste -sd' '
}

expect_ids() {
    local scenario="$1" label="$2" type="$3" expected="$4" slot actual
    slot="$(slot_of "$label" "$scenario")"
    actual="$(ids_of "$slot" "$type")"
    [ "$actual" = "$expected" ] || fail "$scenario" "$label tiene $type [$actual] y esperaba [$expected]"
}

expect_kit() {
    local scenario="$1"
    expect_ids "$scenario" rfirma-test cert "01 02 03 04 05 06"
    expect_ids "$scenario" rfirma-test privkey "01 02 03 04 05"
    expect_ids "$scenario" rfirma-test-ecc cert "01"
    expect_ids "$scenario" rfirma-test-ecc privkey "01"
    expect_ids "$scenario" rfirma-test-rsa-large cert "01 02"
    expect_ids "$scenario" rfirma-test-rsa-large privkey "01 02"
    expect_ids "$scenario" rfirma-test-2027 cert "01 02 03"
    expect_ids "$scenario" rfirma-test-2027 privkey "01 02 03"
    expect_ids "$scenario" rfirma-test-representative cert "01 02 03 04 05 06"
    expect_ids "$scenario" rfirma-test-representative privkey "01 02 03 04 05 06"
    expect_ids "$scenario" rfirma-test-representative-2 cert "01"
    expect_ids "$scenario" rfirma-test-representative-2 privkey "01"
    expect_ids "$scenario" rfirma-kit cert "01 02"
    expect_ids "$scenario" rfirma-kit privkey "01 02"
}

store_snapshot() {
    find "$work/tokens" -name '*.object' ! -name token.object -printf '%P %s %T@\n' | sort
}

expect_no_writes() {
    local scenario="$1" before
    before="$(store_snapshot)"
    "$certs" install >/dev/null
    [ "$before" = "$(store_snapshot)" ] || fail "$scenario" "la pasada ha escrito en el almacén"
}

foreign_token_before() {
    local target label="$2" slot max_attempts=64 _
    target="$(slot_of "$1" "token ajeno")"
    for _ in $(seq "$max_attempts"); do
        softhsm2-util --init-token --free --label "$label" --so-pin 3737 --pin 1234 >/dev/null
        slot="$(slot_of "$label" "token ajeno")"
        [ "$((slot))" -lt "$((target))" ] && return 0
        softhsm2-util --delete-token --token "$label" >/dev/null
    done
    fail "token ajeno" "no consigo una ranura anterior a la de $1"
}

delete_object() {
    local slot pin=1234
    slot="$(slot_of "$1" "objeto borrado")"
    softhsm_delete_object "$2" "$3"
}

expect_pair_signs() {
    local slot
    slot="$(slot_of rfirma-test-rsa-large "$1")"
    printf 'documento\n' >"$work/data"
    pkcs11-tool --module "$module" --slot "$slot" --login --pin 1234 --sign --id "$2" \
        -m SHA256-RSA-PKCS -i "$work/data" -o "$work/signature" >/dev/null 2>&1
    pkcs11-tool --module "$module" --slot "$slot" --read-object --type cert --id "$2" \
        -o "$work/cert.der" >/dev/null 2>&1
    openssl x509 -inform DER -in "$work/cert.der" -pubkey -noout >"$work/pubkey.pem"
    openssl dgst -sha256 -verify "$work/pubkey.pem" -signature "$work/signature" "$work/data" >/dev/null ||
        fail "$1" "la clave $2 no firma lo que verifica su certificado"
}

slot_without_serial="$(
    softhsm2-util() {
        printf '%s\n' 'Slot 7' '        Serial number:    0123abcd' '        Label:            otro' \
            'Slot 9' '        Label:            rfirma-test'
    }
    softhsm_tokens_labelled rfirma-test
)"
[ "$slot_without_serial" = "9 " ] ||
    fail "ranura sin serie" "esperaba [9 ] y sale [$slot_without_serial]"

"$certs" install >/dev/null
expect_kit "instalación desde cero"
expect_no_writes "segunda pasada"
expect_kit "segunda pasada"

foreign_token_before rfirma-test rfirma-test-ajeno
foreign_token_before rfirma-test-representative rfirma-test-representative-ajeno
delete_object rfirma-test cert 03
"$certs" install >/dev/null
expect_kit "token ajeno antes en las ranuras"
expect_ids "token ajeno antes en las ranuras" rfirma-test-ajeno cert ""
expect_ids "token ajeno antes en las ranuras" rfirma-test-representative-ajeno cert ""
expect_no_writes "token ajeno antes en las ranuras"

delete_object rfirma-test-rsa-large cert 01
delete_object rfirma-test-rsa-large privkey 02
"$certs" install >/dev/null
expect_kit "par incompleto"
expect_pair_signs "par incompleto" 01
expect_pair_signs "par incompleto" 02

softhsm2-util --init-token --free --label rfirma-kit --so-pin 3737 --pin 1234 >/dev/null
if "$certs" install >"$work/out" 2>&1; then
    fail "kit repetido" "install no falla con dos tokens rfirma-kit"
fi
grep -q 'rfirma-kit.*just certs reinstall' "$work/out" || fail "kit repetido" "el error no apunta a just certs reinstall: $(cat "$work/out")"

softhsm2-util --init-token --free --label rfirma-test-ecc --so-pin 3737 --pin 1234 >/dev/null
if "$certs" install >"$work/out" 2>&1; then
    fail "token repetido" "install no falla con dos tokens rfirma-test-ecc"
fi
grep -q 'rfirma-test-ecc' "$work/out" || fail "token repetido" "el error no nombra el token: $(cat "$work/out")"
"$certs" reinstall >/dev/null
expect_kit "reinstalación"

"$certs" uninstall >/dev/null
remaining="$(pkcs11-tool --module "$module" -L | sed -n 's/^  token label *: //p' | sort | paste -sd' ')"
[ "$remaining" = "rfirma-test-ajeno rfirma-test-representative-ajeno" ] ||
    fail "desinstalación" "quedan los tokens [$remaining]"

echo "softhsm_kit_test: correcto"
