# Custodio en el canal propio: qué hay y qué caminos caben

Investigación para el issue [#2261](https://github.com/sgomez/rfirma/issues/2261), hijo del mapa
[#2258](https://github.com/sgomez/rfirma/issues/2258). Describe el estado y enumera los caminos;
**no elige ninguno**.

Leído el 2026-11-23: rFirma en `main` (`edf810d6`) con la Release `v0.17.0`; Custodio en la
etiqueta [`v0.9.0`](https://github.com/sgomez/custodio/tree/v0.9.0) y, para `docs/milestones.md`,
en su `main` (`905584b`). Todo es lectura de código y de la API de GitHub: no se construyó, firmó
ni publicó nada. Lo marcado como **sin comprobar** no se ejecutó.

## Veredicto

- **Custodio no tiene ninguna Release en GitHub**, tampoco de `v0.9.0`: solo la etiqueta. Sus
  paquetes existen únicamente en el `target/packages` de quien corre `just package`, sin firma
  de ninguna clase. Antes de decidir cómo entran en `rfirma.com` hay que decidir de dónde salen.
- La reconstrucción de rFirma está atada a **un repositorio, un nombre de paquete y una serie**:
  ningún guion admite hoy un segundo origen.
- El `.deb` no necesita firma propia; el **`.rpm` sí**, dentro del fichero y antes de calcular
  su resumen. Quién tiene la clave en ese momento separa los caminos.
- Las distribuciones no coinciden por abajo: el canal de rFirma llega a sistemas donde Custodio
  no se instala. Un índice compartido los enseña a todos.

## 1. Qué produce Custodio y con qué firma

| Hecho | Fuente |
|---|---|
| Tres paquetes `x86_64` de una sola lista de ficheros: `.deb`, `.rpm` y `.pkg.tar.zst` de Arch | [`packaging/nfpm.yaml`](https://github.com/sgomez/custodio/blob/v0.9.0/packaging/nfpm.yaml), receta `package` del [`justfile`](https://github.com/sgomez/custodio/blob/v0.9.0/justfile) |
| Nombres en `v0.9.0`: `custodio_0.9.0-1_amd64.deb`, `custodio-0.9.0-1.x86_64.rpm`, `custodio-0.9.0-1-x86_64.pkg.tar.zst` | `target/packages` de una construcción local |
| El paquete se llama `custodio` en los tres formatos | `name:` de `nfpm.yaml` |
| Sin firma: `nfpm.yaml` no tiene bloque `signature` en ningún formato y ningún workflow importa una clave | `nfpm.yaml`, [`.github/workflows/`](https://github.com/sgomez/custodio/tree/v0.9.0/.github/workflows) |
| Ningún workflow reacciona a una etiqueta, crea una Release ni sube los paquetes como artefacto; todos piden solo `contents: read` | los cinco workflows; `upload-artifact` solo aparece en los de mutantes |
| `just release` abre la PR del hito, la fusiona y empuja una etiqueta anotada **sin firmar**; no llama a `gh release` | [`harness/release.sh`](https://github.com/sgomez/custodio/blob/v0.9.0/harness/release.sh) |
| `gh release view v0.9.0 --repo sgomez/custodio` responde `release not found`; la API devuelve cero Releases y la etiqueta sí está en el remoto | `gh api repos/sgomez/custodio/releases`, `git ls-remote --tags` |
| No hay flatpak de Custodio: el manifiesto de `packaging/flatpak/` es una aplicación de prueba del arnés | [`com.rfirma.CustodioTest.json`](https://github.com/sgomez/custodio/blob/v0.9.0/packaging/flatpak/com.rfirma.CustodioTest.json) |
| La publicación «junto al canal de rFirma en `rfirma.com`» figura como paso pendiente de una persona; la instalación documentada es desde fichero descargado | [`docs/milestones.md`](https://github.com/sgomez/custodio/blob/main/docs/milestones.md) (M2 y M6), [`docs/install.md`](https://github.com/sgomez/custodio/blob/v0.9.0/docs/install.md) |

Lo que sí hace el CI de Custodio con los paquetes: los construye en el job `package` y pasa las
puertas de contenido, paridad entre formatos, techo de glibc y linters (`lintian`, `rpmlint`,
`namcap`); los instala en contenedores de cada distribución (`e2e.yml`) y en una VM en la PR de
release (`e2e-vm.yml`). Después se descartan.

## 2. Cómo se construyen hoy los repositorios apt y dnf

La tubería son tres guiones encadenados por
[`publish.yml`](../../.github/workflows/publish.yml), descritos en
[`packaging/repo/README.md`](../../packaging/repo/README.md) y decididos en el
[ADR-0015](../adr/0015-canal-de-distribucion-propio.md).

**Disparo.** `release: published` de rFirma que no sea prerelease, o `workflow_dispatch` con la
etiqueta como entrada. El job corre en el entorno `release`, que solo admite referencias `v*`
de rFirma: una ejecución manual tiene que lanzarse con `--ref` sobre una etiqueta.

**Descarga** ([`download-series.sh`](../../packaging/repo/download-series.sh)). Lista las
Releases **del repositorio en curso** (`gh release list` sin `--repo`), se queda con las de la
misma serie `vMAYOR.MENOR.` que la etiqueta y las baja enteras. Cada versión pasa por
`verify-packages.sh --signed`: firma de `SHA256SUMS.asc` con la clave del llavero,
`sha256sum --check --strict`, y que no haya en la Release ningún fichero fuera del
`SHA256SUMS`.

**Construcción** ([`build-tree.sh`](../../packaging/repo/build-tree.sh)). Borra el directorio
de salida y lo rehace. Los paquetes se toman por nombre de `paquetes.json`, el manifiesto que
[`scripts/packages-manifest.sh`](../../scripts/packages-manifest.sh) escribe en la Release;
nunca por glob. Una versión sin `paquetes.json`, o sin `.flatpak`, `.deb`, `.rpm` y `-setup.exe`
con su `.sig`, aborta la reconstrucción.

| | apt | dnf |
|---|---|---|
| Ruta | `/apt/` | `/rpm/` |
| Disposición | `pool/main/r/rfirma/*.deb` y `dists/stable/main/binary-amd64/` | plano: `*.rpm` y `repodata/` |
| Suite / componente / arquitectura | `stable` / `main` / `amd64`; `Origin` y `Label` `rFirma` | una sola URL literal, sin `$basearch` ni `$releasever` |
| Índice | `dpkg-scanpackages --multiversion pool/main` y `apt-ftparchive release` | `createrepo_c --no-database` |
| Qué se firma | solo el índice: `InRelease` y `Release.gpg` | `repomd.xml.asc` **y** cada `.rpm` por dentro |
| Dónde se firma | en `build-tree.sh`, al reconstruir | el índice, al reconstruir; el `.rpm`, en `release.yml` con `rpmsign --addsign`, antes del `SHA256SUMS` y de la atestación |
| Alta que se sirve | `apt/rfirma.sources`: `Suites: stable`, `Components: main`, `Signed-By` | `rpm/rfirma.repo`: `gpgcheck=1`, `repo_gpgcheck=1`, `gpgkey=https://rfirma.com/rfirma.asc` |

**Clave.** Una sola GPG «rFirma signing» firma `SHA256SUMS.asc`, ostree, apt y dnf. Al CI baja
solo la subclave de firma, como secretos `GPG_SIGNING_SUBKEY` y `GPG_SIGNING_PASSPHRASE` del
entorno `release`; la huella esperada es la variable `GPG_FINGERPRINT`. La pública se exporta en
cada publicación y se sirve en `/rfirma.asc`.

**Un solo repositorio por formato, no uno por distribución** (ADR-0015): el mismo `.deb` vale
en Debian y en Ubuntu porque sus dependencias son débiles.

**Subida** ([`publish-tree.sh`](../../packaging/repo/publish-tree.sh)). `rsync` del árbol a
`arboles/<etiqueta>`, intercambio atómico del enlace `actual` y poda que deja el vigente y el
anterior. El directorio lleva el nombre de la etiqueta de rFirma: republicar la misma etiqueta
sobrescribe ese árbol y deja de haber «anterior» distinto al que volver.

**Rutas servidas.** El [`Caddyfile`](../../packaging/repo/Caddyfile) enumera una a una las rutas
que salen del árbol; una ruta nueva es una línea nueva en tres sitios de ese fichero.

### Lo que hoy impide un segundo origen

- `download-series.sh` no tiene parámetro de repositorio, y su serie es la de rFirma: las
  versiones de Custodio (`0.9.x`) no guardan relación con ella.
- `build-tree.sh` exige de cada versión los formatos de rFirma y copia todo `.deb` a
  `pool/main/r/rfirma/`.
- `packages-manifest.sh write` falla con una extensión que no conoce: `.pkg.tar.zst` no tiene
  fila.
- `verify-packages.sh` sin opciones exige `librfirma_crypto.so` en cada paquete
  ([`verifica-contenido.sh`](../../packaging/verifica-contenido.sh)): los de Custodio no pasan
  esa puerta. El modo `--signed` no la aplica.
- `build-tree.sh` rechaza un `.rpm` sin firma dentro.
- Publicar una Release en Custodio no dispara nada en rFirma.

## 3. Distribuciones: dónde no coinciden

| | rFirma (`.deb` / `.rpm`) | Custodio |
|---|---|---|
| Criterio | suelo de glibc `2.34`, que comprueba [`scripts/check-glibc.sh`](../../scripts/check-glibc.sh); sin lista cerrada de distribuciones | lista cerrada y probada: Debian 13, Ubuntu 26.04, Fedora 44, RHEL/Alma 10, Arch |
| Suelo equivalente | Ubuntu 22.04, Debian 12, RHEL 9 ([`glibc-libreria-nativa.md`](glibc-libreria-nativa.md)) | systemd ≥ 257, polkit ≥ 124 y un bus con `ProcessFD`; techo de glibc `2.39` |
| Dependencias | débiles: `libpcsclite`, `libxslt` y recomendaciones ([`tauri.conf.json`](../../rfirma-app/src-tauri/tauri.conf.json)) | fuertes y con nombre de versión: `Pre-Depends: systemd (>= 257)`, `polkitd (>= 124)`, las `libtss2-*t64`, `tpm-udev` |
| Arquitectura | `amd64` en Linux | `amd64` |
| Arch | no se publica | `.pkg.tar.zst` |
| Flatpak | sí | no |

Fuentes de la columna de Custodio:
[`docs/install.md`](https://github.com/sgomez/custodio/blob/v0.9.0/docs/install.md),
[`docs/milestones.md`](https://github.com/sgomez/custodio/blob/main/docs/milestones.md) (M2 y
M5), [`packaging/glibc-ceiling.txt`](https://github.com/sgomez/custodio/blob/v0.9.0/packaging/glibc-ceiling.txt)
y `nfpm.yaml`.

Donde rFirma llega y Custodio no, según la documentación de Custodio: **Ubuntu 24.04**
(systemd 255, retirada en M5), **Ubuntu 22.04, Debian 12, RHEL 9 y openSUSE Leap** (bus sin
`ProcessFD`), y Ubuntu 25.10 y Fedora 43 o anterior (sin mantenimiento de su distribución).

Consecuencias para un índice compartido:

- En esos sistemas `custodio` aparecería en `apt search` y en `dnf search` y **no se
  instalaría**: el gestor rechaza la dependencia de systemd antes de desempaquetar. Es el
  comportamiento que `docs/install.md` describe para el fichero suelto; con repositorio, **sin
  comprobar**.
- El rechazo por `ProcessFD` es otra capa: lo hace el guion de preinstalación comprobando el bus,
  no una dependencia. En Arch la primera instalación solo avisa, y quien se niega a firmar es el
  servicio.
- `amd64` coincide, así que `binary-amd64` y la URL literal de dnf valen sin cambios.
- La suite única `stable` no distingue distribuciones: separar por distribución sería un
  repositorio o un componente nuevo, y el ADR-0015 descarta hoy «uno por distribución».
- Si rFirma declarase algún día `custodio` como dependencia dura, dejaría de instalarse en los
  sistemas de arriba. Una recomendación no satisfacible apt la omite (**sin comprobar** en dnf).

## 4. Caminos para que la reconstrucción incluya paquetes de otro repositorio

Los cuatro presuponen lo que falta en cualquier caso: que los paquetes de Custodio salgan de un
workflow y no de un equipo, y que `build-tree.sh` sepa colocar un segundo paquete (su `pool/`
en apt, el mismo `rpm/` plano en dnf) y decidir qué versiones de Custodio retiene.

### A. Custodio publica Releases firmadas y rFirma las baja

Custodio gana un workflow de release que firma el `.rpm`, calcula `SHA256SUMS`, lo firma y
adjunta un manifiesto; `download-series.sh` baja además la serie de Custodio y la verifica con
`--signed`.

- **Custodio:** workflow de release sobre etiqueta, entorno con secretos, manifiesto con el
  mismo esquema o uno propio, y una clave. Con **la subclave de rFirma**, el secreto vive en dos
  repositorios y una filtración en cualquiera obliga a revocarla. Con **clave propia**, hay dos
  raíces de confianza: `gpgkey` de dnf acepta varias URL y `rfirma.asc` puede llevar dos claves,
  pero el ADR-0015 argumenta expresamente contra dos GPG para «esto lo hizo rfirma».
- **rFirma:** repositorio y serie como parámetros de `download-series.sh`, la segunda clave en
  el llavero del job si la hay, y un disparo. Para que una Release de Custodio republique sin
  esperar a una de rFirma hace falta un token de Custodio con permiso para lanzar workflows en
  rFirma —el inverso de `HOMEBREW_TAP_TOKEN`— y lanzarlo **sobre una etiqueta `v*` de rFirma**,
  por la regla del entorno.
- **Conserva** la invariante de que el `.rpm` del repositorio y el de la Release son los mismos
  bytes.

### B. Custodio publica Releases sin clave y rFirma firma al reconstruir

Custodio adjunta los paquetes con `SHA256SUMS` y una atestación de procedencia (sin secretos);
`publish.yml` verifica la atestación y firma el `.rpm` de Custodio con la clave de rFirma antes
de indexarlo.

- **Custodio:** workflow de release con `attestations: write` e `id-token: write`; ninguna
  clave.
- **rFirma:** verificación por atestación en vez de por `SHA256SUMS.asc`, `rpmsign` dentro de
  `publish.yml`, y el mismo problema de disparo que en A.
- **Rompe** para Custodio la invariante de los mismos bytes: el `.rpm` servido difiere del de su
  Release, y quien lo baje suelto de GitHub no lo puede verificar con `rpm --checksig`.
  `build-tree.sh` documenta por qué rFirma no firma ahí sus propios `.rpm`.
- La clave de rFirma queda en un solo repositorio.

### C. Los paquetes de Custodio viajan como assets de la Release de rFirma

`release.yml` de rFirma baja los paquetes de una versión fijada de Custodio y los mete en su
`SHA256SUMS`, su firma y su `paquetes.json`.

- **Custodio:** que los paquetes de una etiqueta se puedan obtener de forma reproducible (una
  Release sin firma o un artefacto de workflow) y verificable.
- **rFirma:** un fichero con la versión fijada de Custodio, eximir a esos paquetes de la puerta
  de contenido, y una fila de manifiesto que los distinga de los propios. `publish.yml` apenas
  cambia: no hay segundo origen ni segundo disparo, y el `.rpm` se firma donde ya se firma.
- **Acopla las versiones:** un arreglo de Custodio no llega al canal hasta la siguiente Release
  de rFirma, y la retención de Custodio pasa a ser la serie menor de rFirma, que hasta hoy ha
  tenido una versión por serie (`gh release list`).
- La Release de rFirma pasa a contener un producto con otra licencia de versión y otro ritmo.

### D. Custodio construye y sube su propio árbol

Un workflow de Custodio monta sus repositorios y los sube por `rsync` a un prefijo suyo.

- **Custodio:** clave GPG, clave SSH de despliegue y toda la tubería de `packaging/repo/`
  duplicada.
- **rFirma:** rutas nuevas en el `Caddyfile` y un segundo directorio servido fuera de `actual`,
  o dos publicadores escribiendo bajo el mismo `rrsync /srv/rfirma-repo`.
- **Contradice** el modelo del ADR-0015: el árbol deja de reconstruirse entero desde una fuente
  y el intercambio atómico de `actual` ya no cubre todo lo servido. Quien instala tiene que dar
  de alta un segundo repositorio.

### Lo que decide entre ellos

1. **Quién firma el `.rpm`**, que es quién tiene la clave: A la reparte o la duplica, B la deja
   en rFirma a costa de los bytes, C no cambia nada.
2. **Qué dispara la republicación** cuando solo cambia Custodio: A y B necesitan un token entre
   repositorios; C no republica hasta la siguiente Release de rFirma.
3. **Mismo componente o uno nuevo en apt.** En `main`, quien ya tiene `rfirma.sources` ve
   `custodio` sin tocar nada. Un componente aparte obliga a cambiar el `.sources` publicado y
   ya instalado.
4. **Retención de Custodio** dentro del árbol: hoy solo existe la regla «serie menor vigente de
   rFirma».

## 5. El paquete de Arch

rFirma no publica nada para Arch: el árbol no tiene repositorio de pacman y el ADR-0015 solo
menciona AUR de pasada, al descartar un *nightly*. El `.pkg.tar.zst` de Custodio sale de `nfpm`
ya construido, no de un `PKGBUILD`, y trae un *hook* de alpm propio para el chequeo del bus.

| Camino | Qué exige |
|---|---|
| **Asset de Release, instalado con `pacman -U`** | Nada en `rfirma.com`. Verificable con `SHA256SUMS.asc`. Sin actualizaciones automáticas. Es lo que documenta hoy `docs/install.md` |
| **Repositorio de pacman en `/arch/`** | `repo-add` en el runner (**sin comprobar** que Ubuntu lo empaquete), una firma separada `.sig` por paquete y otra de la base de datos, ruta nueva en el `Caddyfile`, fila nueva en el manifiesto, y que la persona importe y firme localmente la clave con `pacman-key` antes de añadir el repositorio a `pacman.conf` |
| **AUR, un paquete `-bin`** | Un `PKGBUILD` que apunte al asset de la Release con su resumen, cuenta de AUR y un empuje por versión, que es un gesto humano o un secreto más. No toca `rfirma.com` |

Los dos últimos dependen de que el asset exista en una Release, es decir, de lo mismo que la
sección 4.

## Sin comprobar

- El comportamiento real de apt y dnf ante `custodio` en un índice compartido sobre una
  distribución que no cumple el suelo.
- Las versiones de systemd y del bus de las distribuciones que no cubre Custodio: se citan de su
  documentación, no se midieron aquí.
- Que `gpgkey` con dos claves y `repo_gpgcheck=1` se comporten como dice la documentación de dnf.
- Las herramientas de pacman disponibles en el runner de GitHub.
