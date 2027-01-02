# Code host CI: GitHub

Annex to [`code-host.md`](./code-host.md). **Open it only when you are about
to wait for, read or classify a change's CI** — publishing a change, checking
it out, reviewing the diff and merging need nothing from here.

Three operations read the same `CI` workflow, for different readers.

- **Wait for the checks and gate the merge** (before merging; the
  orchestrator runs the bundled `checks-gate.sh` instead, which does this,
  the mergeable probe and the classification below in one call):

  ```bash
  gh pr checks <PR> --watch --fail-fast   # exits non-zero if any check fails
  ```

  A non-zero exit is **not** a merge conflict: it is a red build, and the
  answer is another fix cycle, never a merge-fix job.

- **Read the checks already recorded for the head sha** (the reviewer, before
  deciding whether to run the suite locally):

  ```bash
  gh pr checks <PR> --json name,state,link --jq \
    '[.[] | select(.state != "SUCCESS" and .state != "SKIPPED")]'
  ```

  Empty output with at least one check present = green. Any entry is a
  failing or still-running check; its `link` is the job URL to quote.

- **Classify a red — did the failing job actually execute?** (any reader,
  before spending a fix cycle on it): take `<run-id>` from the failing
  check's `link` (`…/actions/runs/<run-id>/job/<job-id>`), then

  ```bash
  gh run view <run-id> --json conclusion,jobs --jq '{run: .conclusion,
    failed: [.jobs[] | select(.conclusion != "success" and .conclusion != "skipped")
    | {name, steps: (.steps | length)}]}'
  ```

  A failed job with `steps > 0` ran against the change: **code-red** — a
  fix cycle, and the failing job's URL is what a fixer needs (the raw log
  stays out of the orchestrator's context). Every failed job at `steps: 0`,
  a run conclusion of `startup_failure`, or a job no runner ever picked up:
  **infra-red** — the job never started (runner offline, Actions minutes
  exhausted) and the red says nothing about the code.

### What green actually means

**Narrow.** The fast lane runs `just check` across all three toolchains —
split into one job per chain (`Cadena Java`, `Cadena TypeScript`, `Cadena
Rust`) plus `Landing`, which together are exactly `just check` minus `just tools`. It
verifies:

- the Java bridge **compiles** under GraalVM CE 25 with `-Xlint:all`;
- AutoFirma's dependencies **resolve and build** on a clean runner
  (`bootstrap.sh` against the immutable upstream tag `v1.9.1`);
- **Biome** passes on the app, the conformance console and the landing (`biome ci` from the root), and `tsc -b` typechecks
  before `vite build`;
- **clippy with `-D warnings`** and `cargo fmt --check` pass on
  `rfirma-app/src-tauri/`, over `--all-targets --all-features`. It does **not**
  verify that `cargo build --release` links: that moved to the slow lane, next
  to the packaging that consumes it;
- the **tier A** tests run: `vitest` on the frontend, `cargo test` on Rust —
  which today is the FNMT kit guard (fingerprints of the three `.p12`, and
  `active-rsa.p12` still being in date) — and `mvn test` on the Java bridge:
  the CAdES signed attributes of the presign parsed as ASN.1 DER, the session
  stamp of [ADR-0016](../adr/0016-sello-de-sesion-una-sola-invariante.md), and
  the bridge's own contract (the three `autofirma_*` entry points,
  `afirma-ui-utils` absent from the classpath, the versioned `native-image`
  metadata);
- the **tier C** tests still **compile** — `cargo test --no-run` on Rust, and
  `mvn test` compiles the `@Tag("gradaC")` classes it does not run — so a test
  that stops building against the FFI cannot be skipped in silence;
- the **CRAP gate**: `cargo crap --threshold 30 --fail-above`, at a version
  pinned in the `justfile`, with `--allow` over the FFI module path;
- on the slow lane only: that `native-image --shared` still **produces the
  shared library** (cached by hash of the Java bridge), that the tier C tests
  **pass** (`--run-ignored only` under `cargo llvm-cov nextest` in `test-native`,
  `-DexcludedGroups= -Dgroups=gradaC` on Maven), and that the FFI CRAP measurement taken
  from that same instrumented run **passes** (`cargo crap --path`, also in `test-native`).

The fast lane does **not** verify that a signature is valid or that a PDF
opens; **the slow lane does**: `just test-native` signs a PDF end to end
through the Java bridge and `pdfsig` validates it, which is the automatic
oracle [ADR-0014](../adr/0014-gradas-de-prueba-y-puerta-de-calidad.md)
decided. That Java-side run does not touch PKCS#11: phase 2 is the JCE with the
FNMT test key, so what it proves is the **contract** — a PKCS#1 over the DER
bytes of the presign — not the card path.

The same lane also runs **the real card path**:
`rfirma-app/src-tauri/tests/integration/native_cycle*.rs` drives the
whole triphase cycle with phase 2 on the **SoftHSM token**, over the four
visible-signature cases (no text and no rubric, text only, rubric only, both)
plus a cosignature, with `pdfsig` on every PDF it produces. The rubric is
checked by **rasterising** the page with `pdftoppm` and counting dark pixels
inside the box — `pdftotext` cannot see an image and gives a false negative
(TD-03). The three session-seal invariants of
[ADR-0016](../adr/0016-sello-de-sesion-una-sola-invariante.md) — signing
instant, time zone, effective `extraParams` — are covered as **expected
failures**: each alters exactly that field of the real seal and asserts the
postsign aborts, because the bug it guards against is a postsign that completes
without error and leaves a `Digest Mismatch` PDF nobody can explain.

Nothing anywhere verifies that a certificate **chains**: without the FNMT CA in
the store `pdfsig` will always report the signature as not verified against a
trust root, so the tests deliberately assert cryptographic validity and nothing
more.

### The manual gate, and how to reach it

The official validator (VALIDe) stays a **manual release gate** — network, web,
no stable API (TD-04) — run by a person once per `v*` tag. A green check does
**not** demonstrate what the milestone's done-criterion promises.

The PDF that goes to it is `manual-gate.pdf`: the maximal case, a box with
**both** text and rubric, produced by
`full_cycle::a_signature_with_text_and_rubric_is_the_pdf_of_the_manual_gate`.
It lands in the test's `CARGO_TARGET_TMPDIR`
(`rfirma-app/src-tauri/target/llvm-cov-target/tmp/manual-gate.pdf` today, because the run is instrumented), the test prints its
absolute path, and the slow lane uploads it as the workflow artifact
**`pdf-puerta-manual`**. So closing the gate is: take that artifact from any
`Imagen nativa` run — every PR and every push to `main` whose files affect it has one — and upload it
to VALIDe. If the maximal case validates, the other three are subsets of it.

**The fast lane does not build the native library, deliberately.** It no longer
needs `RFIRMA_SKIP_NATIVE=1` for that — `check-rust` does not go through
`check-native`, so there is no guard to skip. The guard itself still stands
where
[ADR-0013](../adr/0013-estructura-del-repositorio-y-cadena-de-compilacion.md)
put it: locally `just dev`, `just bundle` and `just flatpak` **fail naming
`just native`** rather than chaining a three-minute `native-image` run onto
every compile, and `RFIRMA_SKIP_NATIVE=1` is how you say you know what you are
doing. Do not copy
that variable into a local shell profile.

### Two lanes, split by speed

This is first of all an **agent's** feedback loop, so what runs every time has
to be fast.

| Lane | Job | When |
| --- | --- | --- |
| scope | `Alcance` | every run except the version PR, which runs no lane; every job below in `ci.yml` waits for it |
| fast | `Cadena Java`, `Cadena TypeScript`, `Cadena Rust` (parallel) | a PR or a push to `main` only if its files affect the chain; weekly cron and manual dispatch always |
| native | `Imagen nativa` (parallel) | a PR or a push to `main` only if its files affect it; tags `v*`, weekly cron and manual dispatch always |
| platforms | `Plataformas / Windows`, `Plataformas / macOS` (`platforms.yml`) | a PR only if its files concern the platform or it carries `ci-windows`, `ci-macos` or `ci-full`; never a push; weekly cron and manual dispatch always |
| nightly | `Nocturna` (`nightly.yml`) | Windows and macOS on `main` once a day if `main` moved since the last one; a red opens or comments one `needs-triage` issue |
| warm | `Calienta la cache de la entrega` (`warm-release-cache.yml`) | Linux daily if `main` moved; Windows on the weekly cron; both on manual dispatch; never a PR |
| cron | `Caducidad del kit FNMT` (`fnmt-kit-expiry.yml`) | weekly cron and manual dispatch only |
| cron | `CVE del flatpak` (`flatpak-cves.yml`) | weekly cron and manual dispatch only; red when the NVD has a CVE for the OpenSC or pcsc-lite version pinned in the manifest (Grype, ignores in `packaging/flatpak/grype.yaml`) |
| cron | `Vulnerabilidades de Cargo` (`cargo-audit.yml`) | daily cron, manual dispatch and a PR that touches a `Cargo.lock`, where it only warns; red when RustSec has a vulnerability for a crate in either `Cargo.lock`; Dependabot only knows the ones GitHub has reviewed |

**Carriles por ficheros.** En un PR, `Alcance` pasa la lista de ficheros a
`scripts/ci-lanes.sh`, y en un push a `main` la de lo cambiado desde el
último push en verde. Un
carril de Linux se salta —queda `skipped`, que el run cuenta como verde— solo
si todos los ficheros están en su lista de ajenos. Ante la duda corre: el
`justfile`, `.github/`, una ruta nueva o un fallo de la API los encienden
todos. Las guardas de `rfirma-app/src-tauri/tests` leen `rfirma-app/src`,
`testdata/` y el `justfile`, así que un PR solo de interfaz sigue pagando
`Cadena Rust`. La de citas de ADR también lee `docs/adr`, pero ese directorio
no enciende el carril: la guarda corre en local, en el commit y en el push. Windows y macOS van al revés: corren solo si algún
fichero les concierne —los `.rs` con un `cfg` que nombra esa plataforma y los
módulos que ese `cfg` declara, que `scripts/platform-files.sh` calcula en cada
ejecución, más `Cargo.toml`, `build.rs`, su `packaging/`, `mise.toml` y su lockfile,
`platforms.yml` y `setup-runner`—, y en un push nunca:
los cubre la nocturna (ADR-0014). Las etiquetas `ci-full`, `ci-windows` y
`ci-macos` fuerzan sus carriles en el siguiente push; el resumen de `Alcance`
dice qué corre, qué se omitió y por qué. **Un rojo de Windows o macOS en
`main` llega por la nocturna**, como una issue `needs-triage` con título «La
nocturna de Windows y macOS sale en rojo».
La etiqueta `preview` es de otro workflow, `Preview`: construye los paquetes del head
de la PR y los sube como artefactos `rfirma-preview-<plataforma>`; no toca los carriles.
Solo se dispara al poner la etiqueta: un push no reconstruye, y para rehacer un preview se quita la etiqueta y se vuelve a poner.

The fast lane costs **~2 min warm**, and that number is the **Rust** job: the
other two finish inside it and are free in wall-clock terms. Java and
TypeScript do not wait for Rust and Rust does not wait for them, so what a
second PR on the same branch costs is the slowest single chain, not the sum.

Almost all of the Rust job is compiling the Tauri dependency tree, and each
distinct flag set gets its own metadata hash and reuses nothing from the
others. So the count of those trees *is* the cost, and the fast lane is down to
**two** — `cargo clippy --all-targets --all-features` and the `cargo llvm-cov`
instrumented build. It used to be four: `cargo build --release` moved to a
parallel job in the slow lane (nothing in the fast lane ran that binary), and the bare `cargo test`
went away because `cargo llvm-cov` **runs the suite itself** and propagates its
exit code, so keeping both meant running every test twice in two trees.

**If it creeps back up, the thing to cut is a compile, not the caching** — and
do not reach for the coverage build, which is now the only thing running the
Rust tests at all. What the caching buys (`~/.m2`, the pnpm store,
`Swatinem/rust-cache`, prebuilt binaries instead of `cargo install`) is the
gap between a cold run and that warm number.

**Only `main` writes Rust caches** (`save-if`, only inside `setup-runner`, which
`check-workflows.sh` guards): a PR restores `main`'s and saves none, and `Limpieza de caches` deletes what a
closed PR left, and the `Caches de Rust superadas` run (`stale-rust-caches.yml`) — after the CI of every push to `main` that changes `Cargo.lock` or `mise.lock`, and once a day after the nightly, which is what saves the Windows and macOS caches — deletes every Rust cache of `main` but the newest of its profile, so the 10 GB quota does not evict `main`'s Windows cache.

The `native` lane runs `just test-native` (tier C and the FFI CRAP gate in one instrumented pass)
on **every PR and every push to `main` its files can affect**. The native library `librfirma_crypto.so` is
cached by hash of the Java bridge and `bootstrap.sh`, so PRs that do not touch Java
restore it in seconds and run tier C tests without rebuilding the GraalVM image.
This ensures regressions in tier C tests or FFI compatibility are caught at PR time
instead of escaping to `main`. Rebuilding `native-image` only happens when the Java
bridge actually changes.

The release caches are warmed by `Calienta la cache de la entrega`: Linux daily
when `main` moved, Windows on the weekly cron, both on manual dispatch. No PR
starts it, and the `release` label no longer triggers anything.

**A job's conclusion does not distinguish "passed" from "skipped every step".**
Read the steps, not the conclusion, whenever a green job is the evidence for
something having run:

```bash
gh api "repos/{owner}/{repo}/actions/runs/<run-id>/jobs" \
  --jq '.jobs[] | {name, conclusion, steps: (.steps | length)}'
```

This is the same `steps > 0` test that tells a code-red from an infra-red
above, applied to a *green* job.

The weekly cron runs every lane, Windows and macOS included, so their caches on `main` outlive a week without merges. It also keeps the `~/.m2` cache from expiring
(GitHub evicts after 7 days unused, and refilling it means compiling all of
AutoFirma), it is the safety net for the warm lane, and it is the **watchman
for the FNMT test kit** — 90 days before `testdata/fnmt/active-rsa.p12`
expires on **2028-10-30** it opens an issue. That warning lives in the cron and
not in the fast lane on purpose: warning there would break every open PR at
once, on an arbitrary day in 2028, with auto-merge on. The *hard* half of the
guard is in the fast lane, in `rfirma-app/src-tauri/tests/integration/fnmt_kit.rs`, and it
only fires once the certificate has actually expired.

### Running the same thing locally

**Reviewers: you are almost certainly not the audience for this section.** If
CI is green for the change's head sha, the suite has answered and re-running
it locally adds no verdict — that is the `review-pr` rule, and this section
does not override it. What follows is for setting a machine up, and for the
builder's one pre-commit run.

One entry point, `just`, at 1.27 or newer — the justfile uses `[group]` and
`[private]`, which Ubuntu's apt package predates; install it from
<https://github.com/casey/just#installation> instead:

```bash
apt-get install -y maven libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
                   libayatana-appindicator3-dev libsoup-3.0-dev libxdo-dev
cargo binstall cargo-llvm-cov cargo-crap
just autoscript   # el accesorio del banco de conformidad; ver abajo
just fmt
```

**There is no local stand-in for `just check`.** CI splits the three chains
across three runners that start at once, so it pays only the slowest one,
while a laptop would pay all three added up to anticipate a red build the CI
already gives for free. Locally the only steps are formatting (`just fmt`), the specific test being
worked on, the lefthook pre-commit hook (the structural guards, plus the TypeScript static checks when the commit touches the interface) and the pre-push hook: formatting and the structural guards
always, plus the TypeScript static checks or `just check-rust` (clippy and CRAP)
when the push touches that chain (ADR-0014); the full `just check` is what CI runs, and the ladder of what to run when
lives in `AGENTS.md`.

`just tools` names whatever is still missing, and `just --list` shows the rest.
The fast lane's three jobs are `just check-java`, `just check-repo check-ts`
and `just check-rust` — together exactly what `just check` runs, minus the
`tools` probe that each runner's setup actions already guarantee.

**One preparation step sits outside `just check`**: `just autoscript`, which
downloads the conformance bench's fixture (`autoscript.js` at tag `v1.9.2`,
pinned by `sha256`) into `testdata/conformance/`. CI runs it as its own,
mandatory step in both lanes; locally it is optional, and without it
`tests/integration/conformance_*.rs` **skips** — which is the one way a local pass and a
CI pass differ. Run it once and they mean the same thing again. In CI the bench
never skips: the test checks the `CI` variable and fails instead (ADR-0014).

`just check` **no longer needs the native library at all**: `check-rust`
does not go through `check-native`, so `RFIRMA_SKIP_NATIVE` is not needed to
run it and CI no longer sets it. The variable still exists for `just dev`,
`just bundle` and `just flatpak`, which do check for the library (ADR-0013).

It also no longer **deletes** it. `lint-java` used to run `mvn -B clean
compile`, and that `clean` took `rfirma-native-bridge/target/` with it —
including `target/lib/rfirma/librfirma_crypto.so`, where `just native` installs
it — so `just check` followed by `just test-native` failed pointing at a file
that existed when the recipe started. The `clean` is gone (`-Xlint:all` is not
`-Werror`, so nothing was gating on the full recompile), and `check-java` runs
a single `mvn -B verify`. Any order works now.

If the PR does not touch Java, you can still skip the three-minute rebuild
entirely: point `RFIRMA_LIB_DIR` at an already-built `librfirma_crypto.so` (or
copy it into the worktree's `target/lib/rfirma`) and the tier C tests run
against that.

