# Tokens de SoftHSM por su etiqueta exacta, porque `pkcs11-tool --token-label` casa por prefijo; se carga con `source`.

softhsm_tokens_labelled() {
    local slots
    slots="$(softhsm2-util --show-slots)"
    awk -v label="$1" '
        /^Slot [0-9]+$/ { slot = $2 }
        /^[[:space:]]+Serial number:/ { serial = $3 }
        /^[[:space:]]+Label:/ {
            sub(/^[[:space:]]+Label:[[:space:]]*/, "")
            sub(/[[:space:]]+$/, "")
            if ($0 == label) print slot, serial
        }' <<<"$slots"
}

softhsm_serials_of() {
    local tokens
    tokens="$(softhsm_tokens_labelled "$1")"
    awk '{ print $2 }' <<<"$tokens"
}

softhsm_slot_of() {
    local tokens count
    tokens="$(softhsm_tokens_labelled "$1")"
    count="$(grep -c . <<<"$tokens" || true)"
    if [ "$count" != 1 ]; then
        echo "hay $count tokens con la etiqueta $1 y hace falta uno (just certs reinstall rehace el kit)" >&2
        return 1
    fi
    printf '%s\n' "${tokens%% *}"
}
