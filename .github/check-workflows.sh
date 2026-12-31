#!/usr/bin/env bash
# Las invariantes de los workflows y de sus acciones que ninguna ejecucion detecta (ADR-0015).
#
# Uso: .github/check-workflows.sh
set -euo pipefail

raiz="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$raiz"

sin_comentarios() {
    grep -vE ':[0-9]+:[[:space:]]*#'
}

# ------------------------------------------------- acciones fijadas por SHA --
fallos=0

while IFS= read -r linea; do
    fichero="${linea%%:*}"
    resto="${linea#*:}"
    numero="${resto%%:*}"
    texto="${resto#*:}"

    case "$texto" in
        *uses:*./*) continue ;;
    esac

    if [[ "$texto" =~ uses:[[:space:]]*\"?[A-Za-z0-9._-]+/[A-Za-z0-9._/-]+@[0-9a-f]{40}\"?[[:space:]]*\#[[:space:]]*[^[:space:]]+ ]]; then
        continue
    fi

    echo "$fichero:$numero: accion sin fijar por SHA (ADR-0015)" >&2
    echo "    ${texto# }" >&2
    fallos=$((fallos + 1))
done < <(grep -rn '^[[:space:]]*-\?[[:space:]]*uses:' .github/workflows .github/actions || true)

if [ "$fallos" -ne 0 ]; then
    echo >&2
    echo "$fallos accion(es) sin fijar. Cada una se escribe asi:" >&2
    echo "    uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0" >&2
    echo "El SHA se saca con: gh api repos/<owner>/<repo>/commits/<etiqueta> --jq .sha" >&2
    exit 1
fi

echo "OK  todas las acciones de .github/workflows y .github/actions estan fijadas por SHA"

# ----------------------------------------------------- acciones locales --
# Una accion local borrada solo falla al ejecutarse, y la de release.yml solo con una etiqueta.
huerfanas="$(grep -rnE '^[^#]*uses:[[:space:]]*\./\.github/actions/' .github/workflows .github/actions \
    | while IFS= read -r linea; do
        accion="$(grep -oE '\./\.github/actions/[A-Za-z0-9._-]+' <<<"$linea")"
        [ -f "${accion#./}/action.yml" ] || printf '%s\n' "$linea"
    done || true)"
if [ -n "$huerfanas" ]; then
    printf '%s\n' "$huerfanas" >&2
    echo >&2
    echo "estos usos apuntan a una accion local que no existe en .github/actions." >&2
    exit 1
fi
echo "OK  cada accion local que se usa existe"

# Solo setup-runner instala just, y un job con secretos no la usa (ADR-0015).
just_sin_instalar="$(awk '
    function cierra() {
        if (llamadas != "" && !prepara) printf "%s", llamadas
        llamadas = ""; prepara = 0
    }
    FNR == 1 { cierra() }
    /^[^[:space:]#]/ { cierra() }
    /^  [A-Za-z0-9_-]+:[[:space:]]*$/ { cierra() }
    /^[[:space:]]*#/ { next }
    /uses:[[:space:]]*\.\/\.github\/(actions\/setup-runner|workflows\/)/ { prepara = 1 }
    /(^|[[:space:]|;&(])just[[:space:]]/ { llamadas = llamadas FILENAME ":" FNR ": " $0 "\n" }
    END { cierra() }
' .github/workflows/*.yml)"
if [ -n "$just_sin_instalar" ]; then
    printf '%s\n' "$just_sin_instalar" >&2
    echo >&2
    echo "estos jobs llaman a just sin preparar el runner con setup-runner." >&2
    echo "Un job con secretos llama al script directamente (ADR-0015)." >&2
    exit 1
fi
echo "OK  cada job que llama a just prepara el runner"

# ------------------------------------------------ construccion sin secretos --
# Las acciones locales que alcanza un fichero, directa o indirectamente.
acciones_locales() {
    local pendientes=("$1") vistas=() fichero accion
    while [ "${#pendientes[@]}" -gt 0 ]; do
        fichero="${pendientes[0]}"
        pendientes=("${pendientes[@]:1}")
        while IFS= read -r accion; do
            accion="$accion/action.yml"
            [ -f "$accion" ] || continue
            case " ${vistas[*]} " in
                *" $accion "*) continue ;;
            esac
            vistas+=("$accion")
            pendientes+=("$accion")
        done < <(grep -vE '^[[:space:]]*#' "$fichero" \
            | grep -oE 'uses:[[:space:]]*\./\.github/actions/[A-Za-z0-9._-]+' \
            | sed -E 's|uses:[[:space:]]*\./||' || true)
    done
    [ "${#vistas[@]}" -eq 0 ] || printf '%s\n' "${vistas[@]}"
}

BUILD=.github/workflows/build.yml
if [ -f "$BUILD" ]; then
    mapfile -t sin_secretos < <(printf '%s\n' "$BUILD"; acciones_locales "$BUILD")
    menciones="$(grep -nHE 'secrets[.[]|^[[:space:]]*secrets:' "${sin_secretos[@]}" \
        | sin_comentarios || true)"
    if [ -n "$menciones" ]; then
        printf '%s\n' "$menciones" >&2
        echo >&2
        echo "$BUILD y las acciones que usa no pueden mencionar ningun secreto (ADR-0015)." >&2
        echo "Para un token de la propia ejecucion, usa \${{ github.token }}." >&2
        exit 1
    fi
    echo "OK  ni $BUILD ni sus acciones mencionan un secreto"
fi

secretos_a_llamados="$(awk '
    function cierra() {
        if (llama) printf "%s", secretos
        llama = 0; secretos = ""
    }
    FNR == 1 { cierra() }
    /^[^[:space:]#]/ { cierra() }
    /^  [A-Za-z0-9_-]+:[[:space:]]*$/ { cierra() }
    /^[[:space:]]*#/ { next }
    /uses:[[:space:]]*\.\/\.github\/(actions\/setup-runner|workflows\/build\.yml)([[:space:]]|$)/ { llama = 1 }
    /secrets[.[]|^[[:space:]]*secrets:/ { secretos = secretos FILENAME ":" FNR ": " $0 "\n" }
    END { cierra() }
' .github/workflows/*.yml)"
if [ -n "$secretos_a_llamados" ]; then
    printf '%s\n' "$secretos_a_llamados" >&2
    echo >&2
    echo "quien llama a setup-runner o a $BUILD no les pasa ningun secreto (ADR-0015)." >&2
    exit 1
fi
echo "OK  ningun llamador de setup-runner ni de $BUILD les pasa un secreto"

# ------------------------------------------------- tuberia de entrega --
herencias="$(grep -rn 'secrets:[[:space:]]*inherit' .github/workflows | sin_comentarios || true)"
if [ -n "$herencias" ]; then
    printf '%s\n' "$herencias" >&2
    echo >&2
    echo "ningun workflow hereda secretos en bloque (ADR-0015)." >&2
    echo "Heredarlos sobre build.yml le entrega el entorno de release entero." >&2
    echo "Pasa uno a uno los que el workflow llamado declare." >&2
    exit 1
fi
echo "OK  ningun workflow escribe 'secrets: inherit'"

sin_firmar="$(grep -rn 'SIN-FIRMA-SOLO-PRUEBAS' .github/workflows | sin_comentarios || true)"
if [ -n "$sin_firmar" ]; then
    printf '%s\n' "$sin_firmar" >&2
    echo >&2
    echo "ningun workflow puede construir el arbol sin firmar (ADR-0015)." >&2
    echo "Ese modo es de packaging/repo/build-tree.test.sh y de nadie mas." >&2
    exit 1
fi
echo "OK  ningun workflow construye el arbol sin firmar"

RELEASE=.github/workflows/release.yml
PREVIEW=.github/workflows/preview.yml
if [ -f "$RELEASE" ]; then
    if ! grep -q '^    environment: release$' "$RELEASE"; then
        echo "$RELEASE tiene que firmar dentro de 'environment: release' (ADR-0015)" >&2
        exit 1
    fi
    if ! grep -vE '^[[:space:]]*#' "$RELEASE" | grep -q -- '--draft'; then
        echo "$RELEASE tiene que crear la Release en borrador (ADR-0015)." >&2
        echo "Publicarla es el gesto humano; una etiqueta no publica nada." >&2
        exit 1
    fi
    echo "OK  $RELEASE firma en el entorno de release y deja el borrador"
fi

minisign_fuera="$(grep -rn 'TAURI_SIGNING_PRIVATE_KEY' .github/workflows .github/actions \
    | grep -v "^$RELEASE:" | sin_comentarios || true)"
if [ -n "$minisign_fuera" ]; then
    printf '%s\n' "$minisign_fuera" >&2
    echo >&2
    echo "la clave minisign de las actualizaciones solo aparece en $RELEASE (ADR-0015)." >&2
    exit 1
fi
echo "OK  la clave minisign de las actualizaciones solo aparece en $RELEASE"

VERSION_PR=.github/workflows/version-pr.yml
app_fuera="$(grep -rn 'VERSION_PR_APP_PRIVATE_KEY' .github/workflows .github/actions \
    | grep -v "^$VERSION_PR:" | sin_comentarios || true)"
if [ -n "$app_fuera" ]; then
    printf '%s\n' "$app_fuera" >&2
    echo >&2
    echo "la clave de la App de la PR de version solo aparece en $VERSION_PR (ADR-0015)." >&2
    exit 1
fi
if ! grep -q '^    environment: version-pr$' "$VERSION_PR"; then
    echo "$VERSION_PR tiene que correr dentro de 'environment: version-pr', que solo admite main (ADR-0015)." >&2
    exit 1
fi
echo "OK  la clave de la App solo aparece en $VERSION_PR, dentro de su entorno"

for linea in "$RELEASE|      google-client-id: \${{ vars.RFIRMA_GOOGLE_CLIENT_ID }}" \
    "$RELEASE|      google-client-secret: \${{ vars.RFIRMA_GOOGLE_CLIENT_SECRET }}" \
    "$PREVIEW|      google-client-id: \${{ vars.RFIRMA_GOOGLE_CLIENT_ID }}" \
    "$PREVIEW|      google-client-secret: \${{ vars.RFIRMA_GOOGLE_CLIENT_SECRET }}" \
    "$BUILD|  RFIRMA_GOOGLE_CLIENT_ID: \${{ inputs.google-client-id }}" \
    "$BUILD|  RFIRMA_GOOGLE_CLIENT_SECRET: \${{ inputs.google-client-secret }}"; do
    if ! grep -qxF -- "${linea#*|}" "${linea%%|*}"; then
        echo "${linea%%|*} no pasa el cliente de Google a los paquetes (ADR-0056): falta '${linea#*|}'" >&2
        exit 1
    fi
done
google_fuera="$(grep -rn 'vars\.RFIRMA_GOOGLE_CLIENT' .github/workflows .github/actions \
    | grep -v -e "^$RELEASE:" -e "^$PREVIEW:" | sin_comentarios || true)"
if [ -n "$google_fuera" ]; then
    printf '%s\n' "$google_fuera" >&2
    echo "el cliente de Google solo lo pasan $RELEASE y $PREVIEW (ADR-0056)." >&2
    exit 1
fi
echo "OK  el cliente de Google llega a los paquetes, y solo desde $RELEASE y $PREVIEW"

PUBLISH=.github/workflows/publish.yml
if [ -f "$PUBLISH" ]; then
    if ! grep -nH 'types: \[published\]' "$PUBLISH" | sin_comentarios | grep -q .; then
        echo "$PUBLISH cuelga de 'release: types: [published]', no de la etiqueta (ADR-0015)" >&2
        exit 1
    fi
    sin_guarda="$(awk '
        /^jobs:/ { en_jobs = 1; next }
        en_jobs && /^[^ #]/ { en_jobs = 0 }
        en_jobs && /^  [A-Za-z0-9_-]+:[[:space:]]*$/ {
            if (job != "" && !guardado) print job
            job = $1; sub(/:$/, "", job); guardado = 0; next
        }
        en_jobs && /^    if:.*!github\.event\.release\.prerelease/ { guardado = 1 }
        END { if (job != "" && !guardado) print job }
    ' "$PUBLISH")"
    if [ -n "$sin_guarda" ]; then
        echo "$PUBLISH tiene que descartar las prereleases en el if: de cada job (ADR-0015)." >&2
        echo "Jobs sin esa condicion: $(printf %s "$sin_guarda" | tr "\n" " ")" >&2
        echo "Una etiqueta -rc.N ensaya la tuberia y no llega a ningun repositorio." >&2
        exit 1
    fi
    echo "OK  $PUBLISH solo reacciona a una Release publicada que no es candidata"

    descarga="$(grep -n 'packaging/repo/download-series.sh' "$PUBLISH" | head -1 | cut -d: -f1 || true)"
    arbol="$(grep -n 'packaging/repo/build-tree.sh' "$PUBLISH" | head -1 | cut -d: -f1 || true)"
    if [ -z "$descarga" ] || [ -z "$arbol" ] || [ "$descarga" -ge "$arbol" ]; then
        echo "$PUBLISH tiene que bajar la serie con packaging/repo/download-series.sh antes de construir el arbol (ADR-0015)." >&2
        exit 1
    fi
    echo "OK  $PUBLISH construye el arbol con la serie ya verificada"
fi

# Firmar un .rpm lo modifica: firmar, resumir, atestar y adjuntar, en ese orden (ADR-0015).
if [ -f "$RELEASE" ]; then
    linea_de() { grep -n "$1" "$RELEASE" | grep -vE ':[0-9]+:[[:space:]]*#' | head -1 | cut -d: -f1; }
    firma_rpm="$(linea_de 'rpmsign --addsign')"
    resumenes="$(linea_de 'sha256sum -- \*')"
    atestacion="$(linea_de 'attest-build-provenance')"
    adjuntar="$(linea_de 'gh release create')"

    for paso in firma_rpm resumenes atestacion adjuntar; do
        if [ -z "${!paso}" ]; then
            echo "$RELEASE ya no tiene el paso '$paso' de la cadena de firma (ADR-0015)" >&2
            exit 1
        fi
    done
    if [ "$firma_rpm" -ge "$resumenes" ] || [ "$resumenes" -ge "$atestacion" ] \
        || [ "$atestacion" -ge "$adjuntar" ]; then
        echo "$RELEASE tiene los pasos en otro orden (ADR-0015)." >&2
        echo "Firmar un .rpm lo MODIFICA, asi que el orden es obligatorio:" >&2
        echo "  firmar cada .rpm -> SHA256SUMS -> atestar -> adjuntar" >&2
        echo "  y aqui estan en las lineas $firma_rpm, $resumenes, $atestacion, $adjuntar" >&2
        exit 1
    fi
    echo "OK  $RELEASE firma cada .rpm antes de resumir, atestar y adjuntar"
fi

docker="$(grep -rniE 'docker|ghcr\.io|container-registry' .github/workflows | sin_comentarios || true)"
if [ -n "$docker" ]; then
    printf '%s\n' "$docker" >&2
    echo >&2
    echo "ningun workflow toca Docker ni un registro de imagenes (ADR-0015)." >&2
    echo "Los tres repositorios llegan al anfitrion por rsync, fuera de la imagen." >&2
    exit 1
fi
echo "OK  ningun workflow toca Docker ni un registro de imagenes"

# ------------------------------------------------ preparacion del runner --
SETUP_RUNNER=./.github/actions/setup-runner
sin_save_cache="$(awk -v accion="$SETUP_RUNNER" '
    function cierra() {
        if (abierto && !declarado) print origen
        abierto = 0
    }
    FNR == 1 { cierra() }
    index($0, "uses: " accion) && $0 ~ /^[[:space:]]*-?[[:space:]]*uses:/ {
        cierra()
        abierto = 1; declarado = 0; origen = FILENAME ":" FNR
        match($0, /^[[:space:]]*-?[[:space:]]*/); sangria = RLENGTH
        next
    }
    abierto {
        match($0, /^[[:space:]]*/)
        if ($0 !~ /^[[:space:]]*$/ && RLENGTH < sangria) cierra()
        else if ($0 ~ /^[[:space:]]*save-cache:[[:space:]]*[^[:space:]]/) declarado = 1
    }
    END { cierra() }
' .github/workflows/*.yml)"
if [ -n "$sin_save_cache" ]; then
    printf '%s\n' "$sin_save_cache" >&2
    echo >&2
    echo "cada uso de $SETUP_RUNNER declara 'save-cache'." >&2
    exit 1
fi
invocables="$(grep -lE '^  workflow_call:' .github/workflows/*.yml || true)"
por_ref="$(echo "$invocables" | xargs -r grep -nHE '^[[:space:]]*save-cache:.*github\.(ref|ref_name|head_ref|base_ref)' \
    | sin_comentarios || true)"
if [ -n "$por_ref" ]; then
    printf '%s\n' "$por_ref" >&2
    echo >&2
    echo "'save-cache' no se deriva de la ref: bajo workflow_call es la del llamador." >&2
    exit 1
fi
echo "OK  cada uso de $SETUP_RUNNER declara 'save-cache' y ninguno lo deriva de la ref"

# ------------------------------------------------------ espera de Dependabot --
if ! awk '
    /^  - package-ecosystem:/ { dentro = ($0 ~ /github-actions/) }
    dentro && /^    cooldown:/ { ok = 1 }
    END { exit ok ? 0 : 1 }
' .github/dependabot.yml; then
    echo ".github/dependabot.yml tiene que declarar 'cooldown' para github-actions (ADR-0015)." >&2
    echo "Sin la espera, Dependabot propone una version el mismo dia que se publica." >&2
    exit 1
fi
echo "OK  dependabot.yml espera antes de proponer una accion nueva"

# ------------------------------------------------------------------ Preview --
if [ -f "$PREVIEW" ]; then
    secretos="$(grep -nHE 'secrets[.[]|^[[:space:]]*secrets:' "$PREVIEW" \
        | sin_comentarios || true)"
    if [ -n "$secretos" ]; then
        printf '%s\n' "$secretos" >&2
        echo "$PREVIEW ejecuta codigo de la PR y no menciona ningun secreto (ADR-0015)." >&2
        exit 1
    fi
    echo "OK  $PREVIEW no menciona ningun secreto"
fi

# ------------------------------------------------ permisos del codigo de un PR --
escriben_issues="$(grep -lE '^  pull_request:' .github/workflows/*.yml \
    | xargs -r grep -nHE 'issues:[[:space:]]*write|write-all' | sin_comentarios || true)"
if [ -n "$escriben_issues" ]; then
    printf '%s\n' "$escriben_issues" >&2
    echo >&2
    echo "un workflow que ejecuta codigo de un PR no puede escribir issues (ADR-0014)." >&2
    echo "El aviso de un rojo va en un workflow de cron, como nightly.yml." >&2
    exit 1
fi
echo "OK  ningun workflow de pull_request escribe issues"

# ------------------------------------------------------- texto de una PR --
con_secretos_de_main="$(grep -rnE '^[[:space:]]*pull_request_target:' .github/workflows || true)"
if [ -n "$con_secretos_de_main" ]; then
    printf '%s\n' "$con_secretos_de_main" >&2
    echo "ningun workflow usa pull_request_target (ADR-0015)." >&2
    exit 1
fi
texto_interpolado="$(grep -rnE 'github\.event\.pull_request\.(title|body)' .github/workflows .github/actions \
    | sin_comentarios \
    | grep -vE ':[0-9]+:[[:space:]]+[A-Z_]+: \$\{\{ github\.event\.pull_request\.(title|body) \}\}$' || true)"
if [ -n "$texto_interpolado" ]; then
    printf '%s\n' "$texto_interpolado" >&2
    echo "el titulo y el cuerpo de una PR llegan por variable de entorno, nunca interpolados (ADR-0015)." >&2
    exit 1
fi
echo "OK  ningun workflow usa pull_request_target ni interpola el texto de una PR"

# ----------------------------------------------------------- Preview Comment --
COMMENT=.github/workflows/preview-comment.yml
if [ ! -f "$COMMENT" ]; then
    echo "falta $COMMENT (ADR-0015)." >&2
    exit 1
fi
codigo_de_la_ejecucion="$(awk '
    /uses:[[:space:]]*actions\/checkout@/ { dentro = 1; next }
    dentro && /^      - / { dentro = 0 }
    dentro && /^[[:space:]]*(ref|repository):/ && $0 !~ /^[[:space:]]*ref:[[:space:]]*\$\{\{[[:space:]]*github\.event\.repository\.default_branch[[:space:]]*\}\}[[:space:]]*$/ { print FNR ": " $0 }
' "$COMMENT")"
if [ -n "$codigo_de_la_ejecucion" ]; then
    printf '%s\n' "$codigo_de_la_ejecucion" >&2
    echo "$COMMENT solo hace checkout de la rama por defecto, nunca del código de la ejecución (ADR-0015)." >&2
    exit 1
fi
echo "OK  $COMMENT solo hace checkout de la rama por defecto"

# ------------------------------------------------------------- herramientas --
SETUP_ACTION=.github/actions/setup-runner/action.yml
instaladores="$(grep -rnE 'uses:[[:space:]]*(graalvm/setup-graalvm|actions/setup-(node|java|python)|pnpm/(action-)?setup|dtolnay/rust-toolchain|actions-rust-lang/setup-rust-toolchain|cargo-bins/cargo-binstall|taiki-e/install-action|extractions/setup-just)@' \
    .github/workflows .github/actions | sin_comentarios || true)"
fuera="$(grep -rn 'jdx/mise-action@' .github/workflows .github/actions | grep -v "^$SETUP_ACTION:" | sin_comentarios || true)"
if [ -n "$instaladores$fuera" ]; then
    printf '%s\n' "$instaladores" "$fuera" | sed '/^$/d' >&2
    echo "las herramientas las instala mise, y solo desde $SETUP_ACTION (ADR-0053)." >&2
    exit 1
fi
echo "OK  herramientas: una sola instalacion, la de mise en $SETUP_ACTION"

# ------------------------------------------------------------ cache de Rust --
caches_sueltas="$(grep -rn 'Swatinem/rust-cache@' .github/workflows .github/actions \
    | grep -v "^$SETUP_ACTION:" | sin_comentarios || true)"
if [ -n "$caches_sueltas" ]; then
    printf '%s\n' "$caches_sueltas" >&2
    echo "la cache de Rust solo la abre $SETUP_ACTION, que es donde 'save-cache' decide si se escribe (ADR-0015)." >&2
    exit 1
fi
echo "OK  la cache de Rust solo se abre desde $SETUP_ACTION"
