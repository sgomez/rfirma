# Mapa de la interfaz (React 19 + TypeScript)

Este índice **sustituye a explorar el árbol**. Cada módulo dice qué es en su
primera línea `//!`, y `just outline rfirma-app/src/<carpeta>/` las junta en un
índice: localiza el módulo por su línea y abre **solo** ese fichero.

`src-tauri/tests/modules_open_with_a_header.rs` exige que todo `.ts`/`.tsx`
versionado bajo `src/` que no sea un `*.test.*` abra con esa línea, sin
partirla: **una frase, qué es y, si ayuda, qué no es**, de 300 caracteres como
mucho y sin citas a la spec ni a issues. **Un módulo nuevo trae su cabecera en
la misma PR que lo crea**, o el PR sale en rojo.

`src-tauri/tests/comments_cite_nothing_that_rots.rs` rechaza en un comentario
los `ID-NN`, `#NNN`, los números de línea y las rutas entre comillas invertidas
que no acaban en un fichero versionado (`locales/index.ts`, `locales/es.ts` y
`i18n/resources.d.ts`, generados, están exentos). Quien toca un fichero recorta
sus comentarios a las formas que admite la regla 6 de `CLAUDE.md`.

## Presupuesto de lectura

- **Para saber qué puede pedirle la ventana al backend, `just contract`. No abras
  `src-tauri/src/<contexto>/adapters/`.** Imprime las órdenes y los tipos que cruzan, con
  los nombres de campo que ve TypeScript (`holderName`, no `holder_name`). Se
  genera de las fuentes en cada ejecución, así que no puede quedarse obsoleto.
- **Para situarte, `just outline <ruta>`; nunca `cat` de un módulo de más de 300
  líneas.** Desde el esqueleto, `just outline a.tsx:A-B,C-D b.ts:E-F` con **todos** los tramos en
  una sola llamada — un turno por tramo sale más caro que haber leído el módulo
  entero.
- **El typecheck es `tsc -b` (o `just check-ts`), nunca `tsc --noEmit`.** El
  `tsconfig.json` de la raíz de `rfirma-app/` es `{"files": [], "references":
  [...]}`: `pnpm exec tsc --noEmit` sale en verde **sin mirar un solo fichero**.
  `vitest` tampoco compila los `*.test.ts`, así que un campo nuevo en un tipo
  compartido que solo usan las pruebas pasa los dos y cae en el CI.
- Los tests viven en `*.test.ts(x)` **al lado** del módulo. No los abras salvo
  que vayas a tocarlos; `grep -n "it(\|describe(" <fichero>.test.tsx` dice qué
  cubren en una línea por caso.
- **`i18n/locales/` NO ESTÁ EN EL REPOSITORIO.** Los catálogos los genera
  `tools/po-import.mjs` desde `rfirma-app/po/` en cada `just build-ts`. La
  fuente de verdad de una cadena es `po/messages.pot` y los cinco `po/*.po`;
  para una clave concreta, `grep -n '<clave>' po/es.po`. **Una cadena nueva se
  escribe en el `.pot`, se corre `just po`, y entonces se compila.** Editar un
  `.ts` de `locales/` no sirve de nada: se sobrescribe.

## Dónde vive qué

`just outline rfirma-app/src/<carpeta>/` da el índice de una carpeta, y
`just outline rfirma-app/src/` el de la interfaz entera. Las carpetas:

| Carpeta | Qué es |
|---|---|
| raíz: `main.tsx`, `tauri*.ts` | El cableado de la ventana principal y los adaptadores de Tauri, en el fichero del dominio de su puerto (`tauriPreferences.ts`: ajustes, idioma y tema; `tauriSigning.ts`: también el destino y la apertura del firmado; `tauriDesktop.ts`: destinos externos, versión y versión nueva); `tauri.ts` es su punto de import (ver «La regla del puerto»). |
| raíz: `App.*` | El árbol de la ventana principal, `App.tsx`, y sus ganchos y piezas, uno por fichero `App.<pieza>`. |
| `shell/` | La ventana y su cabecera (ADR-0007). |
| `documents/` | Los documentos abiertos y los recientes. |
| `signing/` | La firma, en el lado de la interfaz. |
| `journey/` | El recorrido de la firma en la ventana principal, plano y hermano de `placement/`: el orden de firma, la geometría de la página, la firma visible, las firmas previas, el destino, los avisos previos al PIN, el acuse y el fallo. Solo la raíz lo importa. |
| `placement/` | El vocabulario de la colocación de la firma visible: el recuadro en espacio de usuario, el conjunto de páginas, sus modos y el conjunto tecleado, y el estado de la colocación que comparten las dos ventanas, con su vista, el bloque «Colocación». No sabe de píxeles ni de gestos, ni importa nada del visor: la posición estándar del recuadro se la pasa cada ventana. |
| `rounds/` | La firma conjunta, en el lado de la interfaz: iniciarla, compartir el enlace y abrir el recibido. En pantalla no se dice «ronda». Ficha: `docs/design/firma-conjunta.md`. |
| `viewer/` | El visor de PDF: los píxeles y los gestos sobre el recuadro. |
| `status/` | El estado de la instalación. |
| `preferences/` | Los ajustes. |
| `i18n/` | Catálogo propio, cinco idiomas, generado desde `po/` (ADR-0009 enmendado). Los bloques de comentario que explican el mecanismo están indexados en `i18n/AGENTS.md`. `i18n/locales/*.ts` son generados y no versionados: no se leen ni se editan. |
| `errors/` | Los fallos que ve el usuario. |
| `design-system/` | Los iconos, el bundle CSS y los primitivos del sistema de diseño, con el desplegable `Select` entre ellos. |
| `desktop/` | El escritorio de la persona, en el lado de la interfaz. |
| `sede/` | La ventana que abre una sede por `afirma://`: una ventana con una secuencia de momentos, no una pantalla por momento. Ficha: `docs/design/ventana-de-sede.md`, que numera los momentos (1, 1c, 2, 2b, 3, 4, 5) como las cabeceras de sus componentes. |
| `updates/` | La versión nueva: la franja que la anuncia y su instalación. |
| `about/` | El diálogo Acerca de. |
| `setup/` | El asistente del primer arranque (`docs/design/primer-arranque.md`). Usa los casos de uso del panel de estado, no tiene los suyos propios. |
| `testing/`, `test-setup.ts` | Andamiaje de las pruebas. La `testing/` de la raíz guarda solo dobles transversales; el de cada zona vive en su propia `<zona>/testing/`, con `fixtures.ts` (datos) y `harness.tsx` (arneses de montaje). `testing_stays_out_of_production` impide que producción importe de ahí. No son la aplicación. |

Dos módulos se leen antes que sus hermanos, porque cablean una ventana entera:
**`main.tsx`** (la principal, `index.html`), por donde se empieza siempre, y
`sede/main.tsx` (la de sede, `sede.html`), que monta la suya sin el árbol de
`App`.

## La dirección de los imports

`src-tauri/tests/window_directions.rs` (de `just structural-guards`) vigila tres
reglas:

- **Nada fuera de la raíz importa de los `App.*`.** Lo que una zona necesita de
  la ventana principal vive en la zona y la raíz es la que lo importa. Quedan
  exentos el andamiaje de pruebas (`testing/`)
  y los `*.test.*`: el juego de dobles de la ventana principal importa el tipo de
  sus puertos.
- **`placement/` no importa de otra zona**, salvo `design-system/` e `i18n/`.
  Lo que necesita de fuera se lo pasa cada ventana.
- **Nada fuera de la raíz importa de `journey/`.** La ventana principal es la
  única que lo cablea. Quedan exentos el andamiaje de pruebas y los `*.test.*`,
  igual que en la primera regla.

## El circuito de cadenas (ADR-0009 enmendado)

```
po/messages.pot ──msgmerge──▶ po/{es,ca,eu,gl,en}.po ──po-import──▶ src/i18n/locales/*.ts
   versionado                       versionados                  generados, NO versionados
```

Cuatro comprobaciones, cada una en su sitio y sin solaparse:

| Qué falla | Quién lo caza |
|---|---|
| Las claves no cuadran entre idiomas | `tsc` sobre el `.ts` generado (`Catalog = typeof es`) |
| Un idioma a medias, o con `#, fuzzy` | `just check-po` (`msgfmt --statistics`, `msgcmp`) |
| Una `t()` sin entrada en el catálogo | `just lint-i18n` (`i18next-cli extract --ci`) |
| Una clave del catálogo que no usa nadie | `just lint-i18n` (`i18next-cli status --unused`) |

Las dos últimas miran el código en busca de `t("…")` literales, y de ahí salen
sus tres puntos ciegos. **Una clave ensamblada con plantilla** (`t(\`a.b.${x}\`)`)
no la ve ninguna: las dos pasan en verde aunque la clave resultante no exista en
el catálogo, y el hueco solo aparece en pantalla — escribe siempre la clave
entera. **El extractor lee también los comentarios**, así que un `t()` de
ejemplo dentro de un bloque `/** */` cuenta como clave usada: puede poner
`extract --ci` en rojo o falsear el recuento de claves sin uso. Y **no lee los
tests** (`i18next.config.ts` ignora `*.test.{ts,tsx}`): una clave que solo cita
un test cuenta como sin usar, y `status --unused` se pone en rojo aunque el test
la traduzca.

**Al ampliar el catálogo, la primera pasada de `just po` se espera en rojo.** El
orden es: escribir la cadena en el `.pot` → `just po` (`msgmerge` deja las
entradas nuevas vacías y `po-import.mjs` aborta con «po/es.po no está completo, y
es el original») → traducir las entradas nuevas en los `.po` → `just po` otra
vez. Esa primera pasada roja **no es una regresión**: es la receta diciendo qué
falta por traducir.

**El idioma que no está al 100 % no genera `.ts`**, así que no puede llegar al
desplegable: no es una comprobación, es que no existe. `just po --all` genera
también los incompletos, rellenando con castellano, para quien traduce; nunca
en el CI.

## La regla del puerto

La ventana no habla con Tauri: habla con puertos declarados en su propio
módulo, y `main.tsx` elige la implementación (ADR-0017). Si vas a añadir
capacidad nueva, el orden es: el puerto en su módulo de dominio → `tauri.ts` →
`main.tsx`. Las fichas de pantalla viven en `docs/design/` (ver
`docs/AGENTS.md`).

## Historias (ADR-0045)

Las historias viven junto a su componente, como `*.stories.tsx`, y es lo único
de Storybook que entra en `src/`. Sus marcos van a `.storybook/decorators/` y
sus datos y espías a la `testing/` de su zona, bajo `src/`, donde también los usa
un test. `just storybook`
las abre en local; `src/stories.test.tsx` las pinta todas en jsdom con axe, sin
contraste, y una historia nueva queda cubierta sin escribir un test.
`just storybook-a11y` corre axe en navegador con contraste, en claro y en oscuro,
bajo demanda y fuera del CI. Una historia no importa `vitest`: los dobles que
comparte con los tests usan los espías de `storybook/test`, y lo que sí es del
runner (`vi`, `act`) vive aparte, como `testing/elapse.ts`.

## Trampas al probar

Cada una costó un ciclo de arreglo entero, y ninguna se ve leyendo el código:

- **`jsdom` no trae `ResizeObserver` ni `scrollIntoView`.** Un módulo que los
  use necesita guardia (`typeof ResizeObserver === "undefined"`) o revienta
  cualquier prueba que monte el componente.
- **React 19 registra `wheel`, `touchstart` y `touchmove` como oyentes
  pasivos**, así que `preventDefault()` dentro de la prop `onWheel` **no hace
  nada** — y `fireEvent.wheel` pasa igual, con lo que la prueba tampoco lo
  denuncia. Engancha el evento nativo a mano con `{ passive: false }`, y en la
  prueba despacha un evento nativo `cancelable` y comprueba `defaultPrevented`.
- **Con `vi.useFakeTimers()`, `userEvent.click(...)` se cuelga** hasta agotar el
  `testTimeout`, aunque se le pasen `advanceTimers` y `delay: null`. En una
  prueba con relojes falsos, `fireEvent.click(...)`. Ejemplo real:
  `sede/SedeWindow.test.tsx`, momento 1.
