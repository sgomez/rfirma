#!/usr/bin/env bash
# Las pruebas de `verify-published.sh`, con `gh` y `podman` de mentira y sin red.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FALLO  $*: $(cat "$tmp/out")" >&2
    exit 1
}

mkdir "$tmp/bin" "$tmp/with-arch" "$tmp/without-arch"
touch "$tmp/with-arch/rfirma_1.2.3_amd64.deb" "$tmp/with-arch/rfirma-1.2.3-1-x86_64.pkg.tar.zst" \
    "$tmp/without-arch/rfirma_1.2.3_amd64.deb"
for release in with-arch without-arch; do
    "$root/scripts/packages-manifest.sh" write "$tmp/$release"
done

cat > "$tmp/bin/gh" <<'GH'
#!/usr/bin/env bash
[ "$1 $2" = "release download" ] && [ -n "${FAKE_RELEASE:-}" ] || exit 1
while [ "$#" -gt 0 ]; do
    if [ "$1" = --dir ]; then cp "$FAKE_RELEASE/paquetes.json" "$2/"; fi
    shift
done
GH
cat > "$tmp/bin/podman" <<'PODMAN'
#!/usr/bin/env bash
echo "$*" > "$FAKE_PODMAN_LOG"
exit "${FAKE_PODMAN_EXIT:-0}"
PODMAN
chmod +x "$tmp/bin/"*
export PATH="$tmp/bin:$PATH" FAKE_PODMAN_LOG="$tmp/podman.log"

verify() {
    rm -f "$FAKE_PODMAN_LOG"
    "$root/packaging/arch/verify-published.sh" HUELLA > "$tmp/out" 2>&1
}

FAKE_RELEASE="$tmp/without-arch" verify || fail "sin paquete de Arch en la última Release tenía que terminar sin fallo"
grep -q 'no trae paquete de Arch' "$tmp/out" || fail "sin paquete de Arch tenía que decirlo"
[ ! -e "$FAKE_PODMAN_LOG" ] || fail "sin paquete de Arch no hay nada que instalar"

FAKE_RELEASE="$tmp/with-arch" verify || fail "con el repositorio en servicio tenía que pasar"
grep -q 'https://rfirma.com HUELLA$' "$FAKE_PODMAN_LOG" || fail "tenía que usar el repositorio publicado y la huella"

if FAKE_RELEASE="$tmp/with-arch" FAKE_PODMAN_EXIT=1 verify; then fail "si /arch/ no responde tenía que fallar"; fi

if FAKE_RELEASE="" verify; then fail "si no se puede leer la Release tenía que fallar"; fi

echo "OK  verify-published"
