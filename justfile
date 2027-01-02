# Punto de entrada del proyecto: `just` es el unico orquestador (ADR-0013).
#
# Los requisitos los comprueba `just tools`; la puerta que manda es
# `just check`, que ejecuta el CI (ADR-0014).

# En Windows las recetas corren en Git Bash, no en cmd ni en PowerShell (ADR-0035).
set windows-shell := ["C:/Program Files/Git/bin/bash.exe", "-cu"]

windows := if os_family() == "windows" { "true" } else { "false" }
macos := if os() == "macos" { "true" } else { "false" }
rust_workspace := if windows == "true" { "--workspace --exclude fake-pkcs11" } else { "--workspace" }
prod_features := "--features custom-protocol,console"

# Las herramientas son las de mise.toml (ADR-0053): sus shims van delante también en una shell sin `mise activate`.
mise_shims := env("MISE_DATA_DIR", env("XDG_DATA_HOME", home_directory() / ".local/share") / "mise") / "shims"
export PATH := if windows == "true" { env("PATH", "") } else { mise_shims + ":" + home_directory() / ".cargo/bin" + ":" + home_directory() / ".local/bin" + ":" + env("PATH", "/usr/local/bin:/usr/bin:/bin") }
graalvm := `PATH="$HOME/.local/bin:$PATH" mise where java 2>/dev/null || true`
export JAVA_HOME := if graalvm == "" { env("JAVA_HOME", "") } else { graalvm }

# La raiz con barras normales: bash se come las barras invertidas de Windows.
root := replace(justfile_directory(), "\\", "/")

bridge := root / "rfirma-native-bridge"
app := root / "rfirma-app"
tauri := app / "src-tauri"
conformance_suite := root / "rfirma-conformance"

# `prefijo:extension` de la biblioteca dinamica en cada sistema, como DLL_PREFIX y DLL_SUFFIX en Rust.
dynamic_library := if os() == "windows" { ":.dll" } else if os() == "macos" { "lib:.dylib" } else { "lib:.so" }
dll_prefix := replace_regex(dynamic_library, ':.*$', '')
dll_suffix := replace_regex(dynamic_library, '^[^:]*:', '')

native_lib_name := dll_prefix + "rfirma_crypto" + dll_suffix

# native-image conserva el `lib` de -H:Name en todos los sistemas (ADR-0035).
native_image_output := "librfirma_crypto" + dll_suffix
native_image := if windows == "true" { "native-image.cmd" } else { "native-image" }
classpath_separator := if windows == "true" { ";" } else { ":" }

# Ruta canonica de la libreria nativa (ADR-0013).
native_lib := bridge / "target/lib/rfirma" / native_lib_name

# La AutoFirma de la que se compila es la del pom (ADR-0002).
autofirma_version := `sed -n 's:.*<autofirma.version>\(.*\)</autofirma.version>.*:\1:p' rfirma-native-bridge/pom.xml`
maven := "mvn -B"

# Suelo global de lineas cubiertas en Rust (ADR-0014): la medida real en el
# momento de introducir el suelo, redondeada hacia abajo. Sube a mano, en su
# propia PR, cuando la medida real lo supere en un punto entero.
coverage_floor := "78"

# target/ compartido entre worktrees de agentes; el checkout principal se
# queda fuera porque cargo toma un cerrojo sobre el arbol mientras compila
# (ADR-0014).
worktree_target := ```
    own=$(git rev-parse --git-dir 2>/dev/null || true)
    common=$(git rev-parse --git-common-dir 2>/dev/null || true)
    if [ -n "$own" ] && [ "$own" != "$common" ] && cd "$common/.." 2>/dev/null; then
        dir="$PWD"
        if command -v cygpath >/dev/null; then dir="$(cygpath -m "$dir")"; fi
        printf '%s' "$dir/.claude/worktrees/target"
    fi
```

cargo_target := if worktree_target == "" { tauri / "target" } else { worktree_target }

# La libreria nativa de las pruebas sueltas: la del arbol si la tiene; si no,
# en un worktree, la del checkout principal.
test_native_lib_dir := if path_exists(native_lib) == "true" { parent_directory(native_lib) } else if worktree_target == "" { parent_directory(native_lib) } else { parent_directory(parent_directory(parent_directory(worktree_target))) / "rfirma-native-bridge/target/lib/rfirma" }

# El arbol instrumentado de `cargo llvm-cov` va aparte del normal (ADR-0014).
export CARGO_TARGET_DIR := if env("CARGO_LLVM_COV", "") == "" { cargo_target } else { cargo_target / "llvm-cov-target" }

# Una pasada instrumentada a la vez sobre el arbol compartido (ADR-0014).
cov_lock := if worktree_target == "" { "" } else if os() == "linux" { 'flock "' + cargo_target / "llvm-cov-target" / ".lock" + '"' } else { "" }

coverage_out := cargo_target / "coverage" / file_name(root)

# El arbol instrumentado se compila sin DWARF: la cobertura sale del mapa de
# LLVM, y enlazar la depuracion era la mitad de su compilacion.
no_debuginfo := "CARGO_PROFILE_DEV_DEBUG=false"

# Modulo FFI oculto de la puerta CRAP del carril rapido (ADR-0014); el carril
# lento lo mide con `just test-native`.
ffi_allow := "src/signing/adapters/ffi.rs"

# Adaptador que solo compila Windows: el carril rapido de Linux lo oculta y el
# carril de Windows lo mide con `just test-windows` (ADR-0014, ADR-0035).
windows_allow := "src/identity/adapters/windows_store/cng.rs"

# Los adaptadores que solo compila macOS: el carril rapido de Linux los oculta y
# el carril de macOS los mide con `just test-macos` (ADR-0014, ADR-0040).
macos_store_allow := "src/identity/adapters/macos_store"
macos_trust_allow := "src/site/adapters/macos_trust.rs"

# El adaptador de rades, que el CI no compila en las pruebas: se mide a mano con su feature.
rades_allow := "src/signing/application/rades"
rades_tsa_allow := "src/signing/adapters/tsa.rs"

# Los modulos del binario unico que miden los carriles de Windows y macOS, en su propia
# pasada: el filtro de `cargo test` se aplicaria tambien a `--lib`.
local_channel_tests := "channel_client:: channel_diagnosis:: channel_operations:: service_acknowledgement::"

autoscript_sha256 := "567998128f1cd8017c304a8c187f6912a0c56b0feebb02fffa2aa33732e40439"
autoscript_url := "https://raw.githubusercontent.com/ctt-gob-es/clienteafirma/v" + autofirma_version + "/afirma-ui-miniapplet-deploy/src/main/webapp/js/autoscript.js"

# Librerias -dev del WebView que necesita Tauri; lista canonica que instala
# tambien .github/workflows/ci.yml.
system_libs := "webkit2gtk-4.1:libwebkit2gtk-4.1-dev javascriptcoregtk-4.1:libjavascriptcoregtk-4.1-dev libsoup-3.0:libsoup-3.0-dev"

# Lista las recetas.
default:
    @just --list

# La puerta del repositorio: un carril por cadena, en paralelo en el CI.
[group('checklist')]
check: tools check-repo check-java check-ts check-landing check-rust

# Lo que no pertenece a ninguna cadena: comprobaciones rapidas que ninguna compilacion ve.
[group('ci')]
[script('bash')]
check-repo: check-version fmt-check
    set -euo pipefail
    {{ root }}/packaging/flatpak/check-sources.sh
    appstreamcli validate --no-net {{ root }}/packaging/flatpak/me.sgomez.rfirma.metainfo.xml
    {{ root }}/.github/check-workflows.sh
    {{ root }}/scripts/check-versions.sh
    {{ root }}/packaging/repo/build-tree.test.sh
    {{ root }}/packaging/repo/publish-tree.test.sh
    {{ root }}/packaging/windows/sign-updater.test.sh
    {{ root }}/packaging/verify-packages.test.sh
    {{ root }}/packaging/arch/build-package.test.sh
    {{ root }}/packaging/arch/verify-published.test.sh
    {{ root }}/packaging/macos/verify-cask.test.sh
    {{ root }}/packaging/check_launchers.py
    python3 -m unittest discover -s {{ root }}/packaging -p 'test_check_launchers.py'
    python3 -m unittest discover -s {{ root }}/scripts/tests -p 'test_*.py'
    ruff check {{ root }}
    {{ root }}/scripts/tests/outline_test.sh
    {{ root }}/scripts/tests/ci_lanes_test.sh
    {{ root }}/scripts/tests/platform_files_test.sh
    {{ root }}/scripts/tests/main_moved_test.sh
    {{ root }}/scripts/tests/packages_manifest_test.sh
    {{ root }}/scripts/tests/preview_comment_test.sh
    {{ root }}/scripts/tests/check_versions_test.sh
    {{ root }}/scripts/tests/check_workflows_test.sh
    {{ root }}/scripts/tests/check_glibc_test.sh
    {{ root }}/scripts/tests/check_macos_floor_test.sh

# Una sola invocacion de Maven: compila con -Xlint:all, prueba y empaqueta.
[group('ci')]
check-java: test-java

[group('ci')]
check-ts: check-po lint-ts lint-i18n knip build-ts test-ts test-site-driver

# Sin `cargo build --release` ni `cargo test` sueltos; la instantanea del
# contrato la compara `tests/integration/contract_discovers_adapters.rs` dentro de la pasada instrumentada.
[linux]
[group('ci')]
check-rust: lint-rust machete crap test-softhsm-kit

# Sin SoftHSM no hay pasada instrumentada: el CRAP lo juzga el CI de Linux (#1526).
[windows]
[macos]
[group('ci')]
check-rust: lint-rust machete

# Comprueba las herramientas, y falla nombrando la que falte: las de mise.toml las instala `mise install`.
[group('dev')]
tools:
    PLATFORM="{{ os() }}" SYSTEM_LIBS="{{ system_libs }}" {{ root }}/scripts/tools.sh

# Instala las dependencias de AutoFirma en ~/.m2 si no estan (ADR-0002).
[private]
bootstrap:
    {{ root }}/scripts/bootstrap.sh

# Instala las dependencias de node de rfirma-app y de Biome.
[private]
deps:
    cd {{ root }} && pnpm install --frozen-lockfile --filter . --filter rfirma-app

# --all rellena tambien los idiomas incompletos, con castellano; nunca en el CI.
# Fusiona el .pot con los cinco .po y regenera los catalogos.
[group('dev')]
[script('bash')]
po *args: po-import
    set -euo pipefail
    cd "{{ app }}/po"
    for f in *.po; do
        msgmerge --quiet --update --backup=none --no-fuzzy-matching "$f" messages.pot
        msgattrib --no-obsolete --output-file="$f" "$f"
    done
    cd "{{ app }}"
    node tools/po-import.mjs {{ args }}
    pnpm exec i18next-cli types -q

# Genera src/i18n/locales/*.ts desde los .po. Node puro: sin gettext.
[private]
po-import: deps
    cd {{ app }} && node tools/po-import.mjs
    cd {{ app }} && pnpm exec i18next-cli types -q

# Comprueba los cinco .po contra la plantilla.
[private]
[script('bash')]
check-po:
    set -euo pipefail
    cd "{{ app }}/po"
    command -v msgfmt >/dev/null || { echo "falta gettext: ejecuta 'just tools'" >&2; exit 1; }
    for f in *.po; do
        echo -n "$f: "
        msgfmt --check-format --statistics --output-file=/dev/null "$f"
        msgcmp --use-untranslated --use-fuzzy "$f" messages.pot
    done
    echo "los .po cuadran con messages.pot"

# i18next-cli sobre el codigo: una clave sin catalogo o un catalogo sin uso.
[private]
lint-i18n: po-import
    cd {{ app }} && pnpm exec i18next-cli extract --ci
    cd {{ app }} && pnpm exec i18next-cli status --unused

# Dependencias y exports sin uso del frontend (knip.json).
[private]
knip: po-import
    cd {{ app }} && pnpm exec knip

# Instala, reinstala o quita los certificados de pruebas en SoftHSM: `just certs install|reinstall|uninstall`; `install` no escribe si el kit ya está completo.
[group('dev')]
certs action:
    ./testdata/softhsm/certs.sh {{ action }}

# El kit de SoftHSM en un almacén privado: cada token por su etiqueta exacta, sin escribir dos veces.
[private]
test-softhsm-kit:
    {{ root }}/scripts/tests/softhsm_kit_test.sh

# Instala o quita los certificados de pruebas en un llavero aparte de macOS, el que ve la app instalada: `just keychain-certs install|uninstall`.
[macos]
[group('dev')]
keychain-certs action:
    ./testdata/keychain/certs.sh {{ action }}

# Atiende los jobs de macOS del CI en máquinas virtuales de un solo uso: `just macos-runner setup|serve`.
[macos]
[group('dev')]
macos-runner action:
    caffeinate -i {{ root }}/scripts/macos-runner.sh {{ action }}

# Descarga (a etiqueta y sha fijados) el autoscript.js del banco de conformidad.
[group('ci')]
[script('bash')]
autoscript:
    set -euo pipefail
    destino="{{ root }}/testdata/conformance/autoscript-{{ autofirma_version }}.js"
    sha="{{ autoscript_sha256 }}"
    sha_of() { sha256sum "$1" | cut -d' ' -f1; }
    if [ -f "$destino" ] && [ "$(sha_of "$destino")" = "$sha" ]; then
        echo "autoscript.js v{{ autofirma_version }} ya esta en testdata/conformance/"
        exit 0
    fi
    mkdir -p "$(dirname "$destino")"
    curl -sSL --fail --max-time 120 -o "$destino.parcial" "{{ autoscript_url }}"
    obtenido="$(sha_of "$destino.parcial")"
    if [ "$obtenido" != "$sha" ]; then
        rm -f "$destino.parcial"
        echo "autoscript.js no cuadra con el sha fijado:" >&2
        echo "  esperado $sha" >&2
        echo "  obtenido $obtenido" >&2
        exit 1
    fi
    mv "$destino.parcial" "$destino"
    echo "autoscript.js v{{ autofirma_version }} descargado en testdata/conformance/"

# jscpd sobre los ficheros de tests en Rust y TS. Solo informa, no entra en el CI (ADR-0014).
[group('dev')]
[script('bash')]
duplication: deps
    set -euo pipefail
    cd {{ app }}
    echo "== Rust: tests/ y tests.rs =="
    pnpm exec jscpd --format rust --pattern '**/{tests/**/*.rs,tests.rs}' \
        "{{ tauri }}/src" "{{ tauri }}/tests" --reporters console
    echo
    echo "== TypeScript: *.test.ts(x) =="
    pnpm exec jscpd --pattern '**/*.{test.ts,test.tsx}' src --reporters console

# Esqueleto de ficheros .rs/.ts/.tsx (ruta) o tramos de cualquiera (ruta:A-B,C-D), en una llamada.
[group('checklist')]
outline +paths:
    @{{ root }}/scripts/outline.sh {{ paths }}

# La prueba de Rust que tocas, sobre el arbol de compilacion de las recetas: `just test-one-rust <filtro>`.
[group('checklist')]
test-one-rust *args: vcpkg-libs
    cd {{ tauri }} && RFIRMA_LIB_DIR="{{ test_native_lib_dir }}" cargo test {{ args }}

# El fichero de vitest que tocas, con el reportero callado: `just test-one-ts <fichero>`.
[group('checklist')]
test-one-ts *args:
    cd {{ app }} && pnpm exec vitest run {{ args }} --reporter=dot

# Lo que la ventana puede pedirle al backend, generado de las fuentes.
[group('dev')]
contract src=(tauri / "src"): vcpkg-libs
    cd {{ tauri }} && cargo run -q --example contract -- "{{ src }}"

# Biome sobre rfirma-app y la consola de la suite; la landing va en su carril.
[private]
lint-ts: po-import
    cd {{ root }} && pnpm exec biome ci rfirma-app rfirma-conformance/console

# Formatea las tres cadenas escribiendo.
[group('checklist')]
fmt: fmt-rust fmt-ts fmt-python

# rustfmt sobre rfirma-app/src-tauri y rfirma-conformance.
[private]
fmt-rust:
    cd {{ tauri }} && cargo fmt --all
    cd {{ conformance_suite }} && cargo fmt --all

# Formateador de biome y orden de imports sobre los tres proyectos de node; `biome format` no ordena imports.
[private]
fmt-ts:
    cd {{ root }} && pnpm exec biome check --write --linter-enabled=false .

# `ruff format` sobre todo el Python del repositorio.
[private]
fmt-python:
    ruff format {{ root }}

# La comprobacion de formato de las tres cadenas y el lint de biome, sin escribir: la llaman el pre-push y check-repo.
[group('ci')]
fmt-check: deps fmt-check-rust
    cd {{ conformance_suite }} && cargo fmt --all -- --check
    cd {{ root }} && pnpm exec biome check .
    ruff format --check {{ root }}

# Las guardas estructurales del backend (tamaño, mapas, citas de ADR, capas) sin compilar la crate: la llaman el commit y el pre-push.
[group('checklist')]
structural-guards:
    {{ root }}/scripts/structural-guards.sh

[private]
fmt-check-rust:
    cd {{ tauri }} && cargo fmt --all -- --check

# rustfmt y clippy sobre rfirma-app/src-tauri y el módulo PKCS#11 falso de sus pruebas, que en Windows no compila.
[private]
lint-rust: fmt-check-rust vcpkg-libs build-ts
    cd {{ tauri }} && cargo clippy {{ rust_workspace }} --all-targets --all-features -- -D warnings

# Dependencias de Cargo.toml que no usa nadie. No compila: analiza el fuente.
[private]
machete:
    cd {{ tauri }} && cargo machete

# Busca en RustSec vulnerabilidades de los dos Cargo.lock, tambien las que Dependabot no conoce.
[group('ci')]
[script('bash')]
audit-rust:
    status=0
    cargo audit --file "{{ tauri }}/Cargo.lock" || status=1
    cargo audit --file "{{ conformance_suite }}/Cargo.lock" || status=1
    exit "$status"

# Compila el puente Java.
[private]
build-java: bootstrap
    cd {{ bridge }} && {{ maven }} package -DskipTests

# tsc -b y vite build.
[group('ci')]
build-ts: po-import
    cd {{ app }} && pnpm exec tsc -b
    cd {{ app }} && pnpm exec vite build

# Compila el binario de la aplicacion.
[group('ci')]
build-rust: vcpkg-libs build-ts
    cd {{ tauri }} && cargo build --release --features custom-protocol

# Falla nombrando `just native` si la libreria nativa no esta; RFIRMA_SKIP_NATIVE=1 la salta (ADR-0013).
[private]
check-native:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "${RFIRMA_SKIP_NATIVE:-0}" = "1" ]; then
        echo "check-native: omitida (RFIRMA_SKIP_NATIVE=1)"
        exit 0
    fi
    if [ ! -f "{{ native_lib }}" ]; then
        echo "falta la libreria nativa: {{ native_lib }}" >&2
        echo "Ejecuta 'just native' (tarda unos tres minutos y necesita GraalVM CE 25)." >&2
        exit 1
    fi

# Pruebas del puente Java (`verify`: compila, prueba y empaqueta en una JVM).
[private]
test-java: bootstrap
    cd {{ bridge }} && {{ maven }} verify

# vitest, con cobertura: el suelo de coverage.thresholds en vite.config.ts (ADR-0014).
[private]
test-ts: po-import
    cd {{ app }} && pnpm exec vitest run --coverage --reporter=dot

# Las pruebas de los analizadores de firma de la sede, con el ejecutor de Node.
[private]
test-site-driver:
    cd {{ root }}/testdata/site-driver && node --test --test-force-exit --test-reporter=dot test/*.test.mjs

# Las de grada C en una sola pasada instrumentada, que mide ademas el adaptador FFI (ADR-0014).
[group('ci')]
test-native: (certs "install") check-native build-ts llvm-cov-tag
    mkdir -p "{{ coverage_out }}/crap-ffi"
    cd {{ tauri }} && RFIRMA_LIB_DIR="$(dirname "{{ native_lib }}")" {{ no_debuginfo }} {{ cov_lock }} cargo llvm-cov nextest {{ prod_features }} --run-ignored only --test-threads 8 \
        --lcov --output-path "{{ coverage_out }}/crap-ffi/lcov.info"
    cd {{ tauri }} && cargo crap --path '{{ ffi_allow }}' --lcov "{{ coverage_out }}/crap-ffi/lcov.info" --threshold 30 --fail-above
    cd {{ bridge }} && {{ maven }} test -DexcludedGroups= -Dgroups=gradaC

# Pruebas de --lib y del canal local con cobertura, y la puerta CRAP de `windows_allow` (ADR-0035).
[group('ci')]
test-windows: vcpkg-libs build-ts
    mkdir -p "{{ coverage_out }}/windows"
    cd {{ tauri }} && cargo llvm-cov clean --workspace
    cd {{ tauri }} && {{ no_debuginfo }} cargo llvm-cov --no-report {{ prod_features }} --lib
    cd {{ tauri }} && {{ no_debuginfo }} cargo llvm-cov --no-report {{ prod_features }} --test integration -- {{ local_channel_tests }}
    cd {{ tauri }} && {{ no_debuginfo }} cargo llvm-cov report --lcov --output-path "{{ coverage_out }}/windows/lcov.info"
    cd {{ tauri }} && cargo crap --path '{{ windows_allow }}' --lcov "{{ coverage_out }}/windows/lcov.info" --threshold 30 --fail-above

# La prueba de humo del binario de consola de Windows: `rfirma.com` desde cmd, PowerShell y Git Bash (ADR-0041).
[group('ci')]
smoke-console: vcpkg-libs build-ts
    cd {{ tauri }} && {{ no_debuginfo }} cargo build --features console --bin rfirma --bin rfirma-console
    {{ root }}/scripts/console-smoke.sh "$CARGO_TARGET_DIR/debug"

# Pruebas de --lib y del canal local en macOS, sin grada B ni C, y la puerta CRAP de sus adaptadores (ADR-0040).
[group('ci')]
test-macos: build-ts
    mkdir -p "{{ coverage_out }}/macos"
    cd {{ tauri }} && cargo llvm-cov clean --workspace
    cd {{ tauri }} && {{ no_debuginfo }} cargo llvm-cov --no-report {{ prod_features }} --lib
    cd {{ tauri }} && {{ no_debuginfo }} cargo llvm-cov --no-report {{ prod_features }} --test integration -- {{ local_channel_tests }}
    cd {{ tauri }} && {{ no_debuginfo }} cargo llvm-cov report --lcov --output-path "{{ coverage_out }}/macos/lcov.info"
    cd {{ tauri }} && cargo crap --path '{{ macos_store_allow }}' --lcov "{{ coverage_out }}/macos/lcov.info" --threshold 30 --fail-above
    cd {{ tauri }} && cargo crap --path '{{ macos_trust_allow }}' --lcov "{{ coverage_out }}/macos/lcov.info" --threshold 30 --fail-above

# ---------------------------------------------------------------------------
# CRAP: solo en Rust (ADR-0014)
# ---------------------------------------------------------------------------

# Sin la marca de caché, `cargo llvm-cov` no limpia su árbol y mezcla los volcados de otros worktrees (ADR-0014).
[private]
llvm-cov-tag:
    mkdir -p "{{ cargo_target }}/llvm-cov-target"
    test -f "{{ cargo_target }}/llvm-cov-target/CACHEDIR.TAG" || printf 'Signature: 8a477f597d28d172789f06886806bc55\n' > "{{ cargo_target }}/llvm-cov-target/CACHEDIR.TAG"

# Genera el lcov de toda la suite con cargo llvm-cov y no baja del suelo (ADR-0014), sobre una copia privada del almacén de SoftHSM.
[private]
coverage: (certs "install") build-ts llvm-cov-tag
    mkdir -p "{{ coverage_out }}/coverage"
    cd {{ tauri }} && {{ no_debuginfo }} {{ cov_lock }} {{ root }}/scripts/token-per-test.sh cargo llvm-cov --workspace {{ prod_features }} --lcov --output-path "{{ coverage_out }}/coverage/lcov.info" \
        --fail-under-lines {{ coverage_floor }}

# La puerta del carril rapido, con el modulo FFI oculto.
[private]
crap: coverage
    cd {{ tauri }} && cargo crap --lcov "{{ coverage_out }}/coverage/lcov.info" --threshold 30 --fail-above \
        --allow '{{ ffi_allow }}' --allow '{{ windows_allow }}' \
        --allow '{{ macos_store_allow }}/**' --allow '{{ macos_trust_allow }}' --allow '{{ rades_allow }}.rs' --allow '{{ rades_allow }}/**' --allow '{{ rades_tsa_allow }}'

# Cobertura del diff contra origin/main (ADR-0014): reutiliza el lcov.info que
# ya dejo `coverage` (dependencia de `check-rust`) en disco, sin volver a
# instrumentar la suite. Pide red (fetch de origin/main), asi que queda fuera
# de `check-rust` y la llama directamente ci.yml, despues de `just check-rust`.
[group('ci')]
diff-coverage:
    cd {{ tauri }} && diff-cover "{{ coverage_out }}/coverage/lcov.info" \
        --compare-branch=origin/main --diff-range-notation=.. --fail-under=80 \
        --exclude '**/adapters/tauri.rs' 'main.rs' '{{ ffi_allow }}'

# Borra el arbol instrumentado, los informes y los volcados; deja la compilacion normal.
[group('checklist')]
clean-coverage:
    rm -rf "{{ cargo_target }}/llvm-cov-target" "{{ coverage_out }}"
    rm -f "{{ cargo_target }}"/*.profraw "{{ tauri }}"/*.profraw

# Construye la libreria nativa compartida con GraalVM CE 25 (ADR-0013).
[group('ci')]
native: build-java
    #!/usr/bin/env bash
    set -euo pipefail
    graal="{{ graalvm }}"
    [ -n "$graal" ] || { echo "falta la GraalVM de mise.toml: ejecuta 'mise install'" >&2; exit 1; }
    if command -v cygpath >/dev/null; then graal="$(cygpath -u "$graal")"; fi
    build_dir="{{ bridge }}/target/native"
    dest="$(dirname "{{ native_lib }}")"
    mkdir -p "$build_dir" && cd "$build_dir"
    if [ "{{ macos }}" = true ]; then
        # Sin destino, el enlazador de native-image toma la versión del SDK del runner como mínimo.
        MACOSX_DEPLOYMENT_TARGET="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["bundle"]["macOS"]["minimumSystemVersion"])' "{{ root }}/packaging/macos/tauri.macos.json")"
        export MACOSX_DEPLOYMENT_TARGET
    fi
    # native-image limpia el entorno del enlazador; -E deja pasar el destino.
    "$graal/bin/{{ native_image }}" --shared ${MACOSX_DEPLOYMENT_TARGET:+-EMACOSX_DEPLOYMENT_TARGET} \
        -cp "{{ bridge }}/target/rfirma-native-bridge-0.1.0.jar{{ classpath_separator }}$(cat {{ bridge }}/target/cp.txt)"
    rm -rf "$dest"
    mkdir -p "$dest"
    install -m644 "$build_dir/{{ native_image_output }}" "$dest/{{ native_lib_name }}"
    if [ "{{ macos }}" = true ]; then
        install_name_tool -id "@rpath/{{ native_lib_name }}" "$dest/{{ native_lib_name }}"
        codesign --force --sign - "$dest/{{ native_lib_name }}"
        {{ root }}/scripts/check-macos-floor.sh "$dest/{{ native_lib_name }}" "$MACOSX_DEPLOYMENT_TARGET"
    fi
    sobran="$(ls -1 "$dest" | grep -vxF '{{ native_lib_name }}' || true)"
    if [ -n "$sobran" ]; then
        echo "sobra algo en $dest:" >&2
        echo "$sobran" >&2
        exit 1
    fi
    ls -la "$dest"

# Compila libxml2 y libxslt estáticas, sin iconv y con el CRT estático, desde src-tauri/vcpkg.json; las enlaza build.rs.
[windows]
[group('ci')]
vcpkg:
    #!/usr/bin/env bash
    set -euo pipefail
    vcpkg_root="${VCPKG_ROOT:-${VCPKG_INSTALLATION_ROOT:-}}"
    [ -n "$vcpkg_root" ] || { echo "no encuentro vcpkg: define VCPKG_ROOT" >&2; exit 1; }
    cd "{{ tauri }}"
    "$(cygpath -u "$vcpkg_root")/vcpkg" install --triplet x64-windows-static --no-print-usage

# `just vcpkg` si faltan las bibliotecas que enlaza build.rs; si están, no las toca, ni a las que restaura la caché del CI.
[windows]
[private]
[script('bash')]
vcpkg-libs:
    set -euo pipefail
    lib="{{ tauri }}/vcpkg_installed/x64-windows-static/lib"
    if [ ! -f "$lib/libxslt.lib" ] || [ ! -f "$lib/libxml2.lib" ]; then
        "{{ just_executable() }}" --justfile "{{ justfile() }}" vcpkg
    fi

[linux]
[macos]
[private]
vcpkg-libs:

# Escribe el paquetes.json de un directorio de paquetes (ADR-0015).
[group('ci')]
packages-manifest dir:
    {{ root }}/scripts/packages-manifest.sh write {{ dir }}

# Verifica un directorio de paquetes: el contenido; con --against, contra los resúmenes de la construcción; con --signed, la firma (ADR-0015).
[group('ci')]
verify-packages dir *options:
    {{ root }}/packaging/verify-packages.sh {{ dir }} {{ options }}

# Hace el paquete de Arch con el contenido de un .deb ya construido (ADR-0004).
[linux]
[group('ci')]
bundle-arch deb dir:
    {{ root }}/packaging/arch/build-package.sh {{ deb }} {{ dir }}

# Sirve un paquete de Arch desde un repositorio firmado con una clave desechable y lo prueba con un pacman de verdad.
[linux]
[group('ci')]
verify-arch package:
    {{ root }}/packaging/arch/verify-package.sh {{ package }}

# Comprueba el suelo de glibc de la libreria nativa (2.34) y, con exe, el del ejecutable de los paquetes nativos (2.39), solo en referencias obligatorias.
[group('ci')]
check-glibc lib=native_lib exe="":
    {{ root }}/scripts/check-glibc.sh {{ lib }} 2.34
    {{ if exe == "" { "true" } else { root / "scripts/check-glibc.sh " + exe + " 2.39 obligatorias" } }}

# Construye el flatpak, un canal junto al .deb, el .rpm y el paquete de Arch (ADR-0015); install="true" lo instala ademas en el usuario.
[group('ci')]
[script('bash')]
flatpak install="false": check-native build-ts
    set -euo pipefail
    cd "{{ root }}/packaging/flatpak"
    install_flag=""
    if [ "{{ install }}" = "true" ]; then install_flag="--install"; fi
    # El entorno no entra en la construcción de flatpak-builder: el cliente de Google va en un fichero.
    google_client="{{ tauri }}/google-client.env"
    trap 'rm -f "$google_client"' EXIT
    rm -f "$google_client"
    if [ -n "${RFIRMA_GOOGLE_CLIENT_ID:-}" ]; then
        (umask 077 && export -p | grep -E '^declare -x RFIRMA_GOOGLE_CLIENT_(ID|SECRET)=' \
            | sed 's/^declare -x /export /' > "$google_client")
    fi
    flatpak-builder --force-clean --user $install_flag --repo=repo \
        build-dir me.sgomez.rfirma.yml
    flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
        repo me.sgomez.rfirma.flatpak me.sgomez.rfirma stable
    echo
    echo "bundle: $PWD/me.sgomez.rfirma.flatpak ($(du -h me.sgomez.rfirma.flatpak | cut -f1))"
    echo "  flatpak install --user me.sgomez.rfirma.flatpak"

# Prueba de humo manual del flatpak: ventana, portal, almacenes NSS y ciclo trifasico contra la libreria del bundle.
[group('release')]
flatpak-smoke: check-native build-ts
    {{ root }}/packaging/flatpak/verifica.sh

# Construye el .deb y el .rpm con el bundler de Tauri (ADR-0004); quick="true" salta el candado de version.
[linux]
[group('ci')]
[script('bash')]
bundle quick="false": check-native build-ts
    set -euo pipefail
    cd "{{ root }}"
    if [ "{{ quick }}" != "true" ]; then
        version="$(scripts/app_version.py check)"
        if [[ "$version" == *-* ]]; then
            echo "bundle: una candidata no produce .deb ni .rpm: $version" >&2
            exit 1
        fi
    fi
    (cd "{{ app }}" && pnpm exec tauri build)
    salida="$CARGO_TARGET_DIR/release/bundle"
    for formato in deb rpm; do
        paquete="$(find "$salida/$formato" -maxdepth 1 -type f -name "*.$formato" | sort | tail -1)"
        if [ -z "$paquete" ]; then
            echo "el bundler no produjo ningun .$formato en $salida/$formato" >&2
            exit 1
        fi
        packaging/verifica-contenido.sh "$paquete"
        echo "$formato: $paquete ($(du -h "$paquete" | cut -f1))"
    done

# Construye el instalador NSIS con el bundler de Tauri, y el runtime de Visual C++ y rfirma.com al lado (ADR-0035, ADR-0041).
[windows]
[group('ci')]
bundle: vcpkg-libs check-native build-ts
    #!/usr/bin/env bash
    set -euo pipefail
    # La ruta que citan los recursos de tauri.windows.json, no el CARGO_TARGET_DIR.
    runtime="{{ tauri }}/target/windows-runtime"
    vswhere="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
    vs="$(cygpath -u "$("$vswhere" -latest -products '*' -property installationPath | tr -d '\r')")"
    crt="$(ls -d "$vs"/VC/Redist/MSVC/1*/x64/Microsoft.VC*.CRT 2>/dev/null | sort -V | tail -1)"
    if [ -z "$crt" ]; then
        echo "no encuentro el runtime de Visual C++ redistribuible en $vs/VC/Redist" >&2
        exit 1
    fi
    rm -rf "$runtime"
    mkdir -p "$runtime"
    cp "$crt/vcruntime140.dll" "$crt/vcruntime140_1.dll" "$runtime/"
    # rfirma.com, el binario de consola (ADR-0041): cargo no genera la extensión `.com` y
    # `tauri build` no lleva la bandera `console`, así que se compila aparte y se renombra aquí.
    (cd "{{ tauri }}" && cargo build --release --features custom-protocol,console --bin rfirma-console)
    cp "$CARGO_TARGET_DIR/release/rfirma-console.exe" "$runtime/rfirma.com"
    (cd "{{ app }}" && pnpm exec tauri build --bundles nsis --config "{{ root }}/packaging/windows/tauri.windows.json")
    dumpbin="$(ls "$vs"/VC/Tools/MSVC/*/bin/Hostx64/x64/dumpbin.exe | sort -V | tail -1)"
    if "$dumpbin" -nologo -dependents "$CARGO_TARGET_DIR/release/rfirma.exe" | grep -i -E 'libxml2|libxslt|iconv|vcruntime|msvcp'; then
        echo "rfirma.exe depende de una DLL que va estática: libxml2, libxslt y el CRT de Visual C++" >&2
        exit 1
    fi
    salida="$CARGO_TARGET_DIR/release/bundle/nsis"
    instalador="$(find "$salida" -maxdepth 1 -type f -name '*-setup.exe' | sort | tail -1)"
    if [ -z "$instalador" ]; then
        echo "el bundler no produjo ningun instalador en $salida" >&2
        exit 1
    fi
    echo "nsis: $instalador ($(du -h "$instalador" | cut -f1))"

# Construye la .app y el .dmg de Apple Silicon con la .dylib en Contents/Frameworks (ADR-0040).
[macos]
[group('ci')]
[script('bash')]
bundle: check-native build-ts
    set -euo pipefail
    target="aarch64-apple-darwin"
    lib="{{ bridge }}/target/lib/rfirma/{{ native_lib_name }}"
    if ! lipo -archs "$lib" | grep -qw arm64; then
        echo "$lib no es arm64 ($(lipo -archs "$lib")): compila 'just native' en un Mac con Apple Silicon" >&2
        exit 1
    fi
    (cd "{{ app }}" && pnpm exec tauri build --target "$target" --bundles app,dmg --config "{{ root }}/packaging/macos/tauri.macos.json")
    salida="$CARGO_TARGET_DIR/$target/release/bundle"
    if [ ! -f "$salida/macos/rfirma.app/Contents/Frameworks/{{ native_lib_name }}" ]; then
        echo "la .app no lleva {{ native_lib_name }} en Contents/Frameworks" >&2
        exit 1
    fi
    codesign --verify --deep --strict "$salida/macos/rfirma.app"
    dmg="$(find "$salida/dmg" -maxdepth 1 -type f -name '*.dmg' | sort | tail -1)"
    if [ -z "$dmg" ]; then
        echo "el bundler no produjo ningun .dmg en $salida/dmg" >&2
        exit 1
    fi
    echo "dmg: $dmg ($(du -h "$dmg" | cut -f1))"
    # La actualización que baja el updater: la .app sola, sin firmar aquí (ADR-0015).
    rm -f "$salida"/dmg/*.app.tar.gz
    archivo="$salida/dmg/$(basename "$dmg" .dmg).app.tar.gz"
    COPYFILE_DISABLE=1 tar -czf "$archivo" -C "$salida/macos" rfirma.app
    echo "actualizacion: $archivo ($(du -h "$archivo" | cut -f1))"

# Regenera cargo-sources.json y el sello de Cargo.lock.
[group('release')]
flatpak-sources:
    {{ root }}/scripts/flatpak-sources.sh

# Regenera la entrada de design-sync, su titleMap y su sello desde los titulos de las historias (ADR-0046).
[group('dev')]
design-sync-selection:
    {{ root }}/scripts/design_sync_selection.py

# Deja en rfirma-app/dist-design-system el sistema de diseño para fuera de la app: los .d.ts con las props reales, bundle.js y bundle.css, y react.js.
[group('dev')]
build-design-system: po-import
    cd {{ app }} && pnpm exec tsc -p tsconfig.design-system.json
    cd {{ app }} && node tools/build-design-system.mjs

# Mutation testing incremental, a mano antes de publicar una version: no bloquea (ADR-0014).
[group('release')]
[script('bash')]
mutants *args:
    set -euo pipefail
    cd {{ tauri }}
    tag="$(git describe --tags --abbrev=0 --match 'v*')"
    diff="$(mktemp)"
    trap 'rm -f "$diff"' EXIT
    git diff --relative "$tag" -- . > "$diff"
    {{ no_debuginfo }} cargo mutants --in-place --in-diff "$diff" \
        --exclude '**/adapters/tauri.rs' --exclude 'main.rs' --exclude '{{ ffi_allow }}' {{ args }}

# Lint, construccion y pruebas de la landing de rfirma.com; las pruebas leen la salida de dist/.
[group('ci')]
[script('bash')]
check-landing:
    set -euo pipefail
    cd {{ root }}
    pnpm install --frozen-lockfile --reporter=silent --filter . --filter rfirma-landing
    pnpm exec biome ci packaging/repo/site
    cd packaging/repo/site
    pnpm exec astro build
    pnpm exec vitest run --reporter=dot

# Comprueba que la version de la aplicacion y el nombre del producto cuadran en todos sus sitios.
[group('ci')]
check-version:
    {{ root }}/scripts/app_version.py check

# Arranca Storybook con las historias de la interfaz, en los cinco idiomas y los dos temas.
[group('dev')]
storybook: po-import
    cd {{ app }} && pnpm exec storybook dev --no-open -p 6006

# Construye Storybook estatico en rfirma-app/storybook-static; lo publica pages.yml.
[group('ci')]
build-storybook: po-import
    cd {{ app }} && pnpm exec storybook build --quiet

# Corre axe en navegador, con contraste, sobre todas las historias en claro y en oscuro; bajo demanda, no entra en el CI.
[group('dev')]
storybook-a11y: po-import
    cd {{ app }} && node tools/storybook-a11y.mjs

# Abre la ventana con recarga en caliente y la feature `rades`; los argumentos van a la aplicacion.
[group('dev')]
dev *args: vcpkg-libs check-native po-import
    cd {{ app }} && RFIRMA_LIB_DIR="$(dirname "{{ native_lib }}")" pnpm exec tauri dev --features rades -- -- {{ args }}

# Como `dev`, con la tarjeta falsa de las pruebas como unico almacen: `tries` intentos (0, bloqueada).
# Cada arranque la restaura; su registro, en <target>/fake-card/calls.log.
[group('dev')]
[linux]
dev-fake-card tries="3" *args: check-native po-import
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ tries }}" in [0-3]) ;; *) echo "tries va de 0 a 3: {{ tries }}" >&2; exit 1 ;; esac
    card="$CARGO_TARGET_DIR/fake-card"
    (cd "{{ tauri }}" && cargo build -q -p fake-pkcs11)
    mkdir -p "$card"
    cp "$CARGO_TARGET_DIR/debug/libfake_pkcs11.so" "$card/"
    rm -f "$card/calls.log" "$card/removed-from"
    echo "{{ tries }}" > "$card/tries-left"
    echo "tarjeta falsa: $card (PIN 12345678)"
    cd "{{ app }}"
    RFIRMA_LIB_DIR="$(dirname "{{ native_lib }}")" RFIRMA_PKCS11_MODULE="$card/libfake_pkcs11.so" exec pnpm exec tauri dev -- -- {{ args }}

# Registra (`on`) o quita (`off`) el manejador de desarrollo de afirma://.
[group('dev')]
dev-handler mode="on":
    RFIRMA_LIB_DIR="$(dirname "{{ native_lib }}")" {{ root }}/scripts/dev-handler.sh {{ mode }}

# Levanta en https://sede.localhost una sede de pega con el autoscript.js publicado, para mandar a
# firmar a mano al cliente que tenga registrado afirma://. Su certificado lo emite la CA local de rFirma.
[group('dev')]
sede port="8443": autoscript
    RFIRMA_AUTOSCRIPT="{{ root }}/testdata/conformance/autoscript-{{ autofirma_version }}.js" RFIRMA_SEDE_PORT={{ port }} node {{ root }}/testdata/sede/serve.mjs

# Levanta la consola web de la suite de conformidad de rfirma-conformance/, imprime su URL con el
# token y la abre en el navegador. Cliente, informe y comprobaciones se eligen en la pagina; cada
# informe vive en reports/conformance/<nombre>/, con sus transcripciones dentro.
[group('dev')]
conformance: autoscript conformance-console
    cd {{ conformance_suite }} && cargo run -q

# Compila el build local de rFirma que la suite ofrece como candidato, con custom-protocol y las
# features que se pidan (`just conformance-candidate rades`), y apunta junto a el su checkout.
[group('dev')]
conformance-candidate features="": vcpkg-libs build-ts
    cd {{ tauri }} && cargo build --release --bin rfirma --features "custom-protocol{{ if features == "" { "" } else { "," + features } }}"
    printf '%s\n' "{{ root }}" > "$CARGO_TARGET_DIR/release/rfirma.checkout"

# Compila la consola web de la suite en rfirma-conformance/console/dist, que el servidor lee al
# arrancar: regenera antes los tipos del contrato que ts-rs deriva de Rust.
[group('dev')]
conformance-console:
    cd {{ conformance_suite }} && cargo test -q export_bindings > /dev/null
    cd {{ root }} && pnpm install --frozen-lockfile --filter rfirma-conformance-console
    cd {{ conformance_suite }}/console && pnpm build

# Borra lo construido y los volcados de cobertura sueltos en el arbol de fuentes.
[group('dev')]
[script('bash')]
clean:
    set -eu
    cd "{{ bridge }}" && {{ maven }} clean
    if [ -z "{{ worktree_target }}" ]; then
        cd "{{ tauri }}" && cargo clean
    else
        rm -rf "{{ coverage_out }}"
        echo "worktree: el arbol compartido {{ cargo_target }} se queda"
    fi
    rm -f "{{ tauri }}"/*.profraw
    rm -rf "{{ app }}/dist" "{{ conformance_suite }}/console/dist"

# Sube <version> en Cargo.toml, Cargo.lock, el metainfo, el CHANGELOG y el sello de fuentes.
[group('release')]
[private]
bump-version version:
    {{ root }}/scripts/app_version.py bump {{ version }}

# Lo que exigen `release` y `release-retry`: main limpio e igual a origin, sin PR de versión y con su sección al día.
[private]
[script('bash')]
release-ready:
    set -euo pipefail
    cd "{{ root }}"
    fail() { echo "$1" >&2; exit 1; }
    [ "$(git branch --show-current)" = main ] || fail "Se publica desde main."
    [ -z "$(git status --porcelain)" ] || fail "El árbol tiene cambios sin comitear."
    git fetch --quiet origin main
    [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || fail "main no coincide con origin/main."
    open="$(gh pr list --state open --base main --head release/next-version --json url,isCrossRepository --jq '.[] | select(.isCrossRepository | not) | .url')"
    [ -z "$open" ] || fail "Hay una PR de versión abierta: $open"
    titles="$(mktemp)"
    trap 'rm -f "$titles"' EXIT
    gh pr list --state merged --base main --limit 1000 --json number,title > "$titles"
    scripts/app_version.py check --titles "$titles" >/dev/null

# Pone la etiqueta de la versión de main y la sube: con eso empieza la entrega (ADR-0015).
[group('release')]
[script('bash')]
release: release-ready
    set -euo pipefail
    cd "{{ root }}"
    fail() { echo "$1" >&2; exit 1; }
    version="$(scripts/app_version.py check)"
    tag="v$version"
    if git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null; then fail "La etiqueta $tag ya existe en local."; fi
    if git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null; then fail "La etiqueta $tag ya existe en origin."; fi
    scripts/app_version.py changelog
    echo
    git show --no-patch --format='%h %s' HEAD
    read -r -p "¿Crear $tag aquí y subirla a origin? [s/N] " answer
    [ "$answer" = s ] || [ "$answer" = S ] || fail "Sin etiquetar."
    git tag "$tag"
    git push origin "refs/tags/$tag" || { git tag -d "$tag"; fail "No se ha podido subir $tag."; }

# Mueve a main la etiqueta de una entrega fallida, solo si no llegó a crear su Release.
[group('release')]
[script('bash')]
release-retry: release-ready
    set -euo pipefail
    cd "{{ root }}"
    fail() { echo "$1" >&2; exit 1; }
    version="$(scripts/app_version.py check)"
    tag="v$version"
    before="$(git ls-remote --tags origin "refs/tags/$tag" | cut -f1)"
    [ -n "$before" ] || fail "La etiqueta $tag no existe en origin: usa just release."
    [ "$before" != "$(git rev-parse HEAD)" ] || fail "$tag ya está en main: relanza su ejecución de Release en GitHub."
    releases="$(gh api --paginate 'repos/{owner}/{repo}/releases' --jq '.[].tag_name')"
    if grep -qxF "$tag" <<<"$releases"; then fail "$tag ya tiene Release, aunque sea en borrador: publica una versión nueva."; fi
    echo "$tag pasa de ${before:0:8} a $(git rev-parse --short=8 HEAD)."
    read -r -p "¿Mover $tag en origin? [s/N] " answer
    [ "$answer" = s ] || [ "$answer" = S ] || fail "Sin mover."
    git tag -f "$tag"
    git push origin "+refs/tags/$tag"
