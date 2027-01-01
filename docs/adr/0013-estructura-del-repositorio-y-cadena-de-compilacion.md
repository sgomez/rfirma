# Estructura del repositorio y cadena de compilación

Este repositorio es **políglota en la raíz**: un módulo Maven que produce la librería
nativa, una aplicación Tauri, y un empaquetado flatpak. La decisión de fondo es que
**la raíz no pertenece a ninguna de las tres cadenas de herramientas**: coordina, y
cada pieza lleva la suya dentro. La única excepción es el workspace de pnpm, que junta
en la raíz lo que comparten los tres proyectos de JavaScript y nada más (su sección).

```
rfirma-native-bridge/   Maven -> GraalVM CE 25 -> librfirma_crypto.so (ADR-0004)
rfirma-app/             Tauri: src-tauri/ (Rust) + src/ (React)
rfirma-conformance/     la suite de conformidad: su crate y su consola web, fuera del CI
packaging/flatpak/      manifiesto, generadores de fuentes y verificación
packaging/repo/         la imagen nginx y la landing de rfirma.sgomez.me (ADR-0015)
packaging/verifica-contenido.sh   la invariante del ADR-0012 sobre cualquier artefacto
pnpm-workspace.yaml     el workspace de pnpm: su lockfile, su tsconfig.base.json y un package.json mínimo al lado
justfile                el único orquestador
```

`rfirma-app` no hereda el nombre de la promesa que arrastraba `AGENTS.md`: lo gana por
simetría con `rfirma-native-bridge`. Se descartó la disposición plana en la raíz
(`src/`, `src-tauri/`, `package.json` arriba, como
[tabularis](https://github.com/TabularisDB/tabularis)) porque allí JavaScript es la
única cadena de primer nivel y aquí no: con `package.json` y `pom.xml` de vecinos,
quien llega no puede saber qué manda.

## El frontend es React, no Svelte

`AGENTS.md`, `README.md` y `design-system.md` prometían **Svelte** desde el borrador
inicial. Se decide **React 19 + Vite + TypeScript**, con **pnpm** e **i18next**.

Para esta interfaz, escrita por una persona, Svelte sería la mejor elección. Sus dos
ventajas reales son concretas: el visor es interoperación **imperativa** sobre un
canvas de pdf.js, y el recuadro se arrastra a 60 fps. Pero las dos se pagan una vez y
caben en dos ficheros —cancelar la `RenderTask` en vuelo hay que escribirlo en
cualquier framework, porque lo exige el zoom, y el arrastre sale con una `ref` que
escribe `transform` y confirma el estado en `pointerup`—, mientras que el coste de
Svelte 5 con runas **se paga en cada sub-issue**: este código lo escriben agentes en
paralelo, con contexto limpio, y el modo de fallo característico es mezclar idioma de
Svelte 4 (`writable`, `$:`) dentro de un componente con runas, que a veces compila y
no reacciona. Equivocarse en React cuesta un repintado de más.

Los dos argumentos con los que suele decidirse esto **aquí no valen nada** y conviene
dejarlo escrito para que nadie los reabra: no hay tabla de datos, ni gráficas, ni
biblioteca de componentes, ni router —el ADR-0007 dejó un solo recorrido sin cambiar
de pantalla—, así que el ecosistema de React no cobra; y el tamaño del bundle, el
argumento de Svelte, no cuenta al lado de 36 MB de `.so`.

**Sin Tailwind**, que el `README.md` prometía: `design-system.md` ya es un sistema
completo en custom properties y clases `rf-*`, y añadir Tailwind sería tener dos
sistemas de color. El sistema de diseño es agnóstico de framework y **no se toca**.
De i18next se usa el mecanismo, no el olfateo: el idioma es una preferencia guardada
(ADR-0010), así que **no** entra `i18next-browser-languagedetector`.

## `just` orquesta; nadie llama a nadie por su cuenta

`build.rs` no invoca a Maven ni a `native-image` jamás; se queda en `tauri_build::build()`.
Un `cargo build` que dispare por sorpresa 1 m 22 s de `native-image` arruina el bucle de
realimentación que este repositorio decidió proteger en el
[issue #11](https://github.com/sgomez/rfirma/issues/11).

| receta | qué hace | carril |
| --- | --- | --- |
| `tools` | comprueba herramientas y nombra la que falte | rápido |
| `bootstrap` | `~/.m2` contra la etiqueta `v1.9.1` | rápido |
| `autoscript` | el accesorio del banco de conformidad, a etiqueta y `sha256` fijados | preparación |
| `check` | `tools check-repo check-java check-ts check-rust` | rápido |
| `native` | `librfirma_crypto.so` con GraalVM CE 25 | lento |
| `flatpak` | `flatpak-builder` sobre el manifiesto | lento |
| `bundle` | `.deb` y `.rpm` con el *bundler* de Tauri | lento |
| `check-glibc` | el suelo `GLIBC_2.34` sobre lo que se va a publicar | lento |
| `flatpak-sources` | regenera `cargo-sources.json` y el sello de `Cargo.lock` | a mano |
| `dev` | `RFIRMA_LIB_DIR` + `tauri dev` | ninguno |

`just --list` agrupa las recetas en `checklist` (la escalera), `ci`, `dev` y
`release`; la columna «carril» de arriba es previa a esa agrupación y no se
corresponde con ella receta a receta.

> La casilla de linting decía `eslint`, escrito sin razonarlo y sin decir nada del formateador.
> El [ADR-0014](0014-gradas-de-prueba-y-puerta-de-calidad.md) lo sustituye por **Biome**, y es
> también quien decide **qué** se ejecuta dentro de cada carril y en qué grada cae cada
> prueba.

> **Enmienda: `check` es un carril por cadena, no `tools lint build test`.** La forma
> original encadenaba las tres cadenas en una sola cola, y en el CI eso es una pared:
> el tiempo de pared era la suma. `check` pasa a ser `tools` más `check-repo`,
> `check-java`, `check-ts` y `check-rust`, y el workflow le da **un job a cada
> carril**, así que corren a la vez y la espera es la de la cadena más lenta. Lo que
> se comprueba no cambia salvo en dos puntos, ambos medidos y ambos deliberados:
> `cargo build --release` se muda al carril lento —nadie ejecutaba ese binario en el
> rápido y era un árbol de dependencias entero— y el `cargo test` suelto desaparece
> porque `cargo llvm-cov`, que la puerta CRAP ya arrastra, **ejecuta la suite él
> mismo**.
>
> `just check` bajó de ~45 s a ~31 s en el equipo de desarrollo, y el carril rápido
> del CI de 4 min 18 s a la duración de su cadena más lenta.

**`check` es un contrato**: `docs/agents/code-host.md` promete que el CI ejecuta
exactamente lo que `just check` ejecuta —hoy repartido en un job por carril— y que un
pase local significa lo mismo. Crece por dentro, y puede repartirse; su nombre y su
papel no cambian. `tsc -b` va **dentro** de `build-ts`, no en una receta aparte: un
`build-ts` que compila TypeScript sin comprobar tipos miente sobre lo que ha comprobado.

### Hay dos recetas de preparación, y ninguna corre dentro de `check`

`bootstrap` y `autoscript` no son un carril: son lo que hay que tener **antes**. Las dos bajan
algo ajeno —los módulos de `clienteafirma` a `~/.m2` la primera, el `autoscript.js` del tag
`v1.9.2` a `testdata/conformance/` la segunda—, las dos son idempotentes y las dos fijan qué
bajan: `bootstrap` por etiqueta y `-Dclienteafirma.version`, `autoscript` por etiqueta **y por
`sha256`**, con URL y huella escritas como variables del `justfile`.

Se diferencian en una sola cosa, y es deliberada: **`bootstrap` se encadena desde `check`**
—`check-java` lo arrastra por `test-java`, porque sin `~/.m2` no hay nada que compilar— y
**`autoscript` no**. Encadenarlo obligaría a tener red para un `just check` local, y con la
mitad de lo que baja no hay forma de distinguir «no hay red aquí» de «el accesorio falta». El
reparto que sí distingue es el otro: **el CI le da un paso propio y obligatorio**, y en local la
prueba se salta diciendo qué ejecutar. `check` sigue significando lo mismo en los dos sitios;
lo que cambia es si el banco de conformidad participa.

Que esto sea preparación y no red en el carril es lo que deja el **banco de conformidad** en la
grada B en vez de en el cron; el argumento entero está en el
[ADR-0014](0014-gradas-de-prueba-y-puerta-de-calidad.md). No choca con «el flatpak se construye
sin red» de más abajo: aquella regla es sobre la **construcción del paquete**, y sigue en pie.

`bootstrap.sh` **no crece**. Sigue resolviendo `~/.m2` y nada más. GraalVM y el resto de
herramientas las instala `mise install` (ADR-0053); `flatpak-builder` o el token de pruebas son
cosas con `sudo` o `flatpak remote-add` que un script no debe hacer a espaldas de nadie ni
dentro de un runner. Quien las comprueba es `just tools`, que ya falla nombrando lo que falta.

## La librería nativa en desarrollo

> Esta sección se escribió cuando la imagen eran **seis** ficheros. El
> [#36](https://github.com/sgomez/rfirma/issues/36) la dejó en **uno**,
> `librfirma_crypto.so`, al excluir `afirma-ui-utils` (ADR-0012), y el ADR-0004 quedó
> reescrito. Lo que sigue está corregido a esa cifra; el razonamiento no cambia.

Ruta canónica única: **`rfirma-native-bridge/target/lib/rfirma/`**. Hoy hay dos rivales
—`target/native`, que produce `just native`, y `target/ce25-noui`, al que apunta el
manifiesto flatpak—, o sea que **la receta no construye lo que se distribuye**. La receta
`native` pasa a producir la imagen buena, en la ruta canónica, y el manifiesto apunta ahí.

`dev`, `bundle` y `flatpak` **comprueban** que la librería está y, si falta, **fallan
nombrando `just native`**; no lo encadenan. La comprobación de arranque que exige el ADR-0004 nombra
**las dos** rutas que miró: la relativa al ejecutable y `RFIRMA_LIB_DIR`.

Y la ruta de distribución **no es** el directorio de construcción: `native-image` sigue
emitiendo ahí los cinco auxiliares de AWT, así que un `install *.so` reintroduciría
`libawt.so` — y con él, el aborto del proceso ante un JPEG con perfil ICC que midió el #36.

## El *bundler* de Tauri está encendido, y produce `deb` y `rpm`

`bundle.active: true`, `targets: ["deb", "rpm"]`. Estuvo apagado mientras el flatpak fue el
canal único, y el [ADR-0004](0004-libreria-nativa-distribuida-en-el-paquete.md) lo revisó:
el flatpak ya no es el único canal. **En el flatpak nada cambia** — ahí el binario lo sigue instalando el
manifiesto, y el bundler no interviene.

Lo que se configura, medido sobre los fuentes de `tauri-bundler` 2.9.4 en el
[#228](https://github.com/sgomez/rfirma/issues/228):

- **La librería nativa entra por `bundle.linux.<formato>.files`**, con la clave absoluta
  (`/usr/lib/rfirma/librfirma_crypto.so`) y el origen relativo a `src-tauri/`. **No** por
  `bundle.resources`, que llega al mismo sitio sólo por la casualidad de que `productName`
  sea `rfirma`: la ruta la decide el ADR-0004, no `resource_dir()`.
- **No se declara ninguna dependencia de tarjeta.** Hasta el
  [#256](https://github.com/sgomez/rfirma/issues/256) el trío `opensc-pkcs11`,
  `libpcsclite1` y `pcscd` (Debian y Ubuntu) o `opensc-libs`, `pcsc-lite-libs` y
  `pcsc-lite` (Fedora) viajaba como `recommends`. Se retiró junto con la fontanería de
  tarjeta del flatpak: la fontanería nunca se había publicado, tarjetas y DNIe no están
  soportados en la v0.4, y `CANDIDATE_MODULES` (`pkcs11/stores.rs`) ya no lleva las rutas
  de OpenSC del anfitrión, así que recomendar el paquete no serviría de nada. **rfirma
  firma sin OpenSC** —quien tenga el certificado en Firefox, en `~/.pki/nssdb` o en un
  `.p12` no necesita ni el módulo ni el demonio—.
  `libwebkit2gtk-4.1-0` y `libgtk-3-0` **no se declaran**: los inyecta el bundler solo.
- **`compression: zstd` nivel 19 en el `.rpm`.** El `.deb` es gzip-6 y no es configurable;
  con 27,7 MB de `.so` dentro no hay razón para dejar en su valor de fábrica el único ajuste
  que sí se puede tocar.
- **La identidad de escritorio diverge entre canales, y es impuesta.** El bundler nombra el
  lanzador `<productName>.desktop`, y `desktopTemplate` sustituye el contenido, no el nombre:
  el flatpak está obligado a `me.sgomez.rfirma.desktop` y los nativos a `rfirma.desktop`. Se
  usa **un `desktopTemplate` compartido por deb y rpm** con el mismo contenido que el del
  flatpak, para que sólo diverja el nombre del fichero. Instalar el nuestro por `files`
  dejaría **dos** entradas en el menú.
- **No se envía `metainfo` en los paquetes nativos**, hoy: el bundler no instala nada de
  AppStream, y el metainfo actual declara un `<launchable>` que en un `.deb` no existe. Un
  metainfo que apunta a un lanzador inexistente es peor que ninguno. Quien lo necesita es el
  repositorio del [ADR-0015](0015-canal-de-distribucion-propio.md), y es él quien lo recoge.

**La invariante del ADR-0012 sale del sandbox a un script propio.**
`packaging/verifica-contenido.sh <artefacto>` acepta un `.deb`, un `.rpm`, un paquete de Arch o el
`files/` de una construcción de flatpak, y afirma exactamente un `.so` bajo el directorio de la librería
y `libawt.so` en ninguna parte. La verificación de paquetes (`verify-packages`) lo llama sobre
cada artefacto **antes de subirlo**: es una puerta, no un informe. La prueba de humo del flatpak
(`verifica.sh`) ya no la repite; antes arrancaba el sandbox entero para comprobarla.

## Los metadatos de `native-image` se versionan

Van a `rfirma-native-bridge/src/main/resources/META-INF/native-image/`, donde
`native-image` los recoge del classpath sin bandera. Hoy viven solo en `target/`, así
que **desde un clon limpio la imagen que se distribuye no es reproducible**.

Regenerarlos con el agente de trazado es un acto **manual y explícito**, nunca parte de
la construcción: exigiría ejecutar el ciclo trifásico completo bajo la JVM dentro del
CI. Y el [#14](https://github.com/sgomez/rfirma/issues/14) midió que su contenido
depende de **qué formatos de imagen se declaren en construcción**, así que es contenido
revisable que tiene que verse en un diff.

## El flatpak se construye sin red

`cargo-sources.json` se genera con `flatpak-cargo-generator.py`, se **versiona** en
`packaging/flatpak/`, y `--share=network` desaparece del manifiesto. Se regenera a mano
con `just flatpak-sources` cuando cambia `Cargo.lock`, y `sources.lock` sella su `sha256`;
el CI **comprueba que está al día** en vez de regenerarlo, porque un fichero generado
dentro del CI es un fichero que nadie ha mirado.

**Npm no se vendoriza.** El flatpak compila con el `dist` que se construye en el anfitrión
(`just build-ts`), porque `org.gnome.Sdk` no trae `node` y Flathub, que lo exigiría, está
descartado. Se descartó `node-sources.json` (`flatpak-node-generator` sobre
`pnpm-lock.yaml`): nadie lo consumía, y cada PR que tocaba el lockfile de pnpm, como las
de Dependabot, ponía en rojo `check-repo` hasta que alguien lo regeneraba a mano.

Aquí se decía que quedaba **sin decidir** cómo entra la librería nativa en una
construcción apta para Flathub. Ya no aplica: el
[ADR-0015](0015-canal-de-distribucion-propio.md) deja la tienda fuera de v0.1, y con
canal propio el `type: dir` es válido. La regla de construir sin red **se mantiene**,
pero por la razón de la sección anterior y no por la de Flathub.

## La sonda se borra

`packaging/flatpak/probe/` ya contiene FFI con `libloading`, carga de la librería nativa,
ciclo trifásico y PKCS#11 con `cryptoki`. En cuanto exista el código real, eso son **dos
implementaciones de la misma frontera FFI**, y esa frontera es justo donde este proyecto
lleva tres hallazgos de fallo silencioso. Se borra en el mismo sub-issue que aporte el
FFI real, y el manifiesto pasa a empaquetar `rfirma-app`. `verifica.sh` sobrevive.

## La suite de conformidad es un proyecto aparte

La suite de conformidad vive en `rfirma-conformance/`, un crate propio junto a `rfirma-app` y
`rfirma-native-bridge`, y no dentro de la aplicación. Mide un binario instalado, AutoFirma o
rFirma, y no usa nada de `rfirma_lib`: dentro del crate de la app compilaba el árbol de Tauri sin
usarlo y le daba a uno de los dos clientes que mide un sitio que su diseño le niega. Es otro
bounded context, con su glosario propio (`CONTEXT-MAP.md`).

- **Su consola web es React con Vite**, con su propia cadena dentro del crate, en castellano y sin
  capa de i18n: es una herramienta interna de un solo idioma. El contrato entre el servidor y la
  página se genera desde Rust, para que no haya dos copias de él.
- **Su receta sigue en el `justfile` raíz**: `just conformance`. No tiene orquestador propio.
- **La suite queda fuera del CI** y de `check`: se ejecuta en local, cuando alguien lo decide (ADR-0014). **Su consola sí entra** en el lint de la cadena TypeScript, y un cambio en `rfirma-conformance/console/` lanza el carril `web`.
- **El conductor de Node es común**: `driver.mjs` y las respuestas congeladas que sirve viven en
  `testdata/site-driver/`, fuera de los dos crates, porque los usan la suite y el banco de
  conformidad de la app, que sí corre en el CI. No van a `testdata/conformance/`: ese directorio
  está ignorado, porque es la caché del `autoscript.js` descargado.
- **Sin workspace de Cargo**: los dos crates no comparten código, y un workspace ataría el
  `Cargo.lock` de una herramienta local al de la aplicación que se publica.

Se descartaron tres opciones. La primera, dejar la suite como *example* del crate de la app: así
empezó, y es la que arrastra Tauri, sus pruebas y sus dependencias de desarrollo. La segunda, una
página HTML servida tal cual sin paso de compilación: sin tipos ni pruebas, el contrato con el
servidor quedaba implícito en dos lenguajes. La tercera, dejar la consola entera fuera del CI: con un
solo Biome en la raíz, su configuración se rompería sin que ninguna PR lo viera.

## Un workspace de pnpm en la raíz

La aplicación, la consola de la suite y la landing de `packaging/repo/site` forman un
workspace de pnpm declarado en `pnpm-workspace.yaml`, en la raíz. Allí viven lo único que
comparten: **un lockfile**, el **catálogo**, `tsconfig.base.json` y un `package.json` mínimo.

- **El catálogo lleva solo las versiones que de verdad son iguales** en todos los proyectos que
  usan la dependencia. Una que difiere se queda fijada en el `package.json` de cada uno: meterla
  en el catálogo obligaría a subirlas juntas, que es justo lo que no son.
- **Cada proyecto conserva su `package.json`, su `vite.config` y un tsconfig mínimo** que
  extiende la base.
- **El `package.json` de la raíz lleva `private` y `@biomejs/biome`** como
  devDependency, sin scripts: es el único Biome del workspace y su configuración cubre la app, la
  consola y la landing. También existe porque Dependabot no lee un directorio npm sin
  `package.json`. La versión de pnpm no la fija ningún `package.json`, sino `mise.toml` (ADR-0053).
- **Se instala con filtro por proyecto más la raíz** (`pnpm install --filter <proyecto> --filter .`),
  desde las recetas del `justfile` y desde la imagen de la landing, que copia el workspace, el
  lockfile y el `package.json` de la raíz. El `--filter .` trae Biome.
- **Sin `nodeLinker: hoisted`**: Tauri busca su CLI en el `node_modules/.bin` de `rfirma-app`, y
  el enlazado aislado por defecto es el que lo deja ahí.
- **knip no comprueba las referencias al catálogo** (`catalogReferences`): corre dentro de
  `rfirma-app`, donde no ve el `pnpm-workspace.yaml`, y una referencia rota ya la rechaza
  `pnpm install`.
- **Dependabot vigila npm en un solo directorio**, la raíz, mensual y agrupado como las acciones.

Se descartaron cinco opciones. La primera, un lockfile por proyecto, que era lo que había: tres
instalaciones en el CI, tres cachés y tres directorios que vigilar, para versiones que en su
mayoría eran las mismas. La segunda, un catálogo con todas las dependencias, que ataría a la
misma versión proyectos que hoy no la comparten, como `vitest` en la landing. La tercera,
`nodeLinker: hoisted`, que rompe el arranque de Tauri. La cuarta, dejar la raíz sin `package.json`:
Dependabot la rechaza como directorio npm, y vigilar los tres proyectos por separado devolvía
tres entradas para un solo lockfile. La quinta, un `package.json` de la raíz vacío (solo `private`) con un Biome por proyecto: tres configuraciones que divergen, y el formato de la
landing y de la consola dejaba de tener dueño.

## Consequences

- El `README.md`, `AGENTS.md`, `design-system.md` y `docs/agents/prototyping.md` decían
  Svelte —y el `README.md`, además, Tailwind—. Eran promesas del borrador inicial, no
  decisiones; quedan corregidas con este ADR.
- `rfirma_development_spec.md` era borrador a auditar y **ya no existe**: lo borró el
  [#10](https://github.com/sgomez/rfirma/issues/10) al publicar el spec ejecutable
  [#46](https://github.com/sgomez/rfirma/issues/46), no este ADR.
- No hay workspace de Cargo en la raíz, ni siquiera con `rfirma-conformance` de segundo crate:
  la razón está en su sección.
