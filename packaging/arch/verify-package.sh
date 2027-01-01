#!/usr/bin/env bash
# Sirve un paquete desde un repositorio firmado con una clave de usar y tirar y lo prueba con un pacman de verdad, también alterado.
#
# Uso: packaging/arch/verify-package.sh <paquete.pkg.tar.zst>
set -euo pipefail

package="${1:?uso: packaging/arch/verify-package.sh <paquete.pkg.tar.zst>}"
[ -f "$package" ] || { echo "no existe $package" >&2; exit 2; }
name="${package##*/}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

lab="$(mktemp -d)"
export GNUPGHOME="$lab/gnupg"
trap 'gpgconf --kill gpg-agent > /dev/null 2>&1 || true; rm -rf "$lab"' EXIT
mkdir -m 700 "$GNUPGHOME"

# Como la de rFirma: una maestra que solo certifica y una subclave que firma.
throwaway=(gpg --quiet --batch --pinentry-mode loopback --passphrase "")
"${throwaway[@]}" --quick-generate-key "rfirma prueba <prueba@example.invalid>" rsa3072 cert never
fingerprint="$(gpg --with-colons --list-keys | awk -F: '$1 == "fpr" { print $10; exit }')"
"${throwaway[@]}" --quick-add-key "$fingerprint" rsa3072 sign never

site="$lab/site"
mkdir -p "$site/arch" "$lab/rejected"
gpg --armor --export "$fingerprint" > "$site/rfirma.asc"
cp "$package" "$site/arch/"
"$here/../repo/build-arch-repo.sh" "$site/arch" "$fingerprint" "$name"

for tree in altered-package unsigned-index altered-index; do
    cp -r "$site" "$lab/rejected/$tree"
done
printf 'alterado' | dd of="$lab/rejected/altered-package/arch/$name" bs=1 conv=notrunc status=none \
    seek="$(($(stat -c %s "$package") / 2))"
rm "$lab/rejected/unsigned-index/arch/rfirma.db.sig"
# El mismo índice con otra compresión: solo la firma lo delata.
gzip -dc "$site/arch/rfirma.db" | gzip -1 > "$lab/rejected/altered-index/arch/rfirma.db"

"$here/verify-install.sh" "$site" "$fingerprint" "$lab/rejected"
