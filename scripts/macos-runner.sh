#!/usr/bin/env bash
# Atiende los jobs de macOS del CI en este Mac, cada uno en una máquina virtual de Tart de un solo uso (ADR-0014).
set -euo pipefail

repo="sgomez/rfirma"
label="rfirma-macos"
image="ghcr.io/cirruslabs/macos-tahoe-base:latest"
base="rfirma-ci-base"
vm="rfirma-ci-job"
poll_seconds=30

fail() {
    echo "macos-runner: $*" >&2
    exit 1
}

vm_exists() { tart list --quiet --source local | grep -qxF "$1"; }

discard_vm() {
    vm_exists "$vm" || return 0
    tart stop "$vm" > /dev/null 2>&1 || true
    tart delete "$vm"
}

boot() {
    local _
    tart run --no-graphics "$1" &
    for _ in $(seq 60); do
        tart exec "$1" true > /dev/null 2>&1 && return 0
        sleep 2
    done
    echo "la máquina virtual no arranca" >&2
    return 1
}

setup() {
    vm_exists "$base" && tart delete "$base"
    tart clone "$image" "$base"
    tart set "$base" --cpu 8 --memory 16384 --disk-size 100
    trap 'tart stop "$base"' EXIT
    boot "$base"
    allow_finder_automation "$base"
}

# Maquetar el .dmg controla Finder, y en la máquina no hay nadie que acepte el diálogo de macOS.
allow_finder_automation() {
    # shellcheck disable=SC2016
    tart exec "$1" /bin/bash -c '
        set -euo pipefail
        agent="$(realpath /opt/homebrew/bin/tart-guest-agent)"
        for db in "/Library" "$HOME/Library"; do
            sudo sqlite3 "$db/Application Support/com.apple.TCC/TCC.db" "INSERT OR REPLACE INTO access
                (service, client_type, client, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier)
                VALUES (\"kTCCServiceAppleEvents\", 1, \"$agent\", 2, 0, 1, 0, \"com.apple.finder\")"
        done
        sudo killall tccd
        sleep 1
        perl -e "alarm 20; exec @ARGV" osascript -e "tell application \"Finder\" to get name of startup disk"
        sync
    '
}

queued_job() {
    local status run
    for status in queued in_progress; do
        for run in $(gh api "repos/$repo/actions/runs?status=$status&per_page=50" --jq '.workflow_runs[].id'); do
            gh api "repos/$repo/actions/runs/$run/jobs?per_page=100" \
                --jq ".jobs[] | select(.status == \"queued\" and (.labels | index(\"$label\"))) | .name"
        done
    done | sed -n 1p
}

# El token de GitHub se queda en el anfitrión: a la máquina solo entra la configuración de un runner de un uso.
run_one_job() {
    local jit
    discard_vm && tart clone "$base" "$vm" && boot "$vm" || return 1
    jit="$(gh api -X POST "repos/$repo/actions/runners/generate-jitconfig" \
        -f name="$label-$(date +%s)" -F runner_group_id=1 -f "labels[]=$label" --jq .encoded_jit_config)" || return 1
    # shellcheck disable=SC2016
    tart exec "$vm" /bin/zsh -lc 'cd ~/actions-runner && exec ./run.sh --jitconfig "$1"' runner "$jit"
}

serve() {
    local job
    vm_exists "$base" || fail "falta la imagen: ejecuta 'just macos-runner setup'"
    trap discard_vm EXIT
    trap 'exit 130' INT TERM
    echo "esperando jobs con la etiqueta $label en $repo"
    while true; do
        job="$(queued_job)" || job=""
        if [ -n "$job" ]; then
            echo "$(date '+%H:%M:%S') $job"
            run_one_job || echo "macos-runner: el intento ha fallado" >&2
            discard_vm
        fi
        sleep "$poll_seconds"
    done
}

command -v tart > /dev/null || fail "falta Tart: brew install openai/tools/tart"
case "${1:-}" in
    setup) setup ;;
    serve) serve ;;
    *) fail "uso: macos-runner.sh setup|serve" ;;
esac
