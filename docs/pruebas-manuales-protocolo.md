# Pruebas manuales del protocolo `afirma://`

La segunda puerta manual del [ADR-0014](adr/0014-gradas-de-prueba-y-puerta-de-calidad.md),
junto al validador oficial. Se ejecuta **una vez por etiqueta `v*`**, por una persona.

## Qué entra aquí, y qué no

> Entra en la lista **sólo** lo que necesita un navegador, una sede o un instalador de verdad, y por
> tanto no lo puede tener el CI. Si una comprobación cabe en la grada A, B o C, va ahí, **aunque
> sea incómoda**. Añadir una fila obliga a justificar **en la propia fila** por qué no cabe en
> ninguna de las tres.

Todo lo que sí corre solo está en las gradas: el códec y la conversación en `src/protocol/`, el
**cliente de canal** —el propio, en Rust— en `tests/integration/channel_client.rs` (puerto `:0`), el **banco
de conformidad** —el `autoscript.js` publicado del tag `v1.9.2`, bajo Node— en
`tests/integration/conformance_*.rs`, y el paseo completo en `tests/integration/native_cycle.rs` (grada C).

## La lista

### 1. La CA local, vista por los dos navegadores

Con la CA local recién instalada, abrir el servidor local en **Firefox** y en **Chrome**: la
página carga **sin aviso** en los dos.

*Por qué no cabe en una grada*: los bits de confianza del `nssdb` no bastan de oráculo. El
[#326](https://github.com/sgomez/rfirma/issues/326) midió que `vfychain` da el veredicto
**invertido** respecto a Firefox, así que sólo el navegador de verdad responde.

### 2. El permiso de red local

Conceder el permiso desde una sede y comprobar que el trámite sigue. Después **denegarlo**, y
comprobar qué enseña rfirma, al vencer los 30 segundos:

| Caso | Receta esperada |
|---|---|
| Chromium, aviso sin contestar | Permiso de Chromium, con «Permitir» primero |
| Chromium, permiso bloqueado o aviso cerrado | Permiso de Chromium, con el ajuste primero |
| Firefox, sin contestar o bloqueado | Permiso de Firefox |
| Navegador que no reconoce la CA local | CA local, con «Instalar» |

*Por qué no cabe en una grada*: el permiso lo concede una persona en una interfaz del navegador,
y rfirma solo deduce la causa de cómo el navegador deja la conexión.

### 3. El `afirma://` disparado desde una página, en los tres canales

Desde una página que lance `afirma://websocket?…`, comprobar que rfirma arranca y recibe la URL
entera en **flatpak**, en **`.deb`** y en **`.rpm`**. Incluye la convivencia con AutoFirma
instalada ([#325](https://github.com/sgomez/rfirma/issues/325)): qué aplicación gana.

Con **dos manejadores del esquema instalados** —rfirma y AutoFirma— se ensaya además la elección
explícita ([#358](https://github.com/sgomez/rfirma/issues/358)): con la entrada
`x-scheme-handler/afirma=rfirma.desktop;` escrita por rfirma en `[Default Applications]` del
`~/.config/mimeapps.list`, la invocación va **directa a rfirma y no sale el selector**, ni en esta
ni en las siguientes; **borrando esa entrada** del fichero, el selector vuelve a salir en cada
invocación. Si en `~/.config/` hay un `gnome-mimeapps.list` con una entrada para el esquema, manda
él y el ensayo mide otra cosa: hay que mirarlo antes.

*Por qué no cabe en una grada*: es el registro `x-scheme-handler` del escritorio sobre un paquete
instalado, no código. Que la entrada quede escrita donde el escritorio la lee sí lo miden las
gradas A y B (`src/desktop/choice.rs`); lo que ninguna puede medir es la conducta del escritorio
al leerla (TD-65).

### 4. Un trámite completo contra una sede real

`selectcert` y después `sign` contra una sede electrónica en producción, con la firma volviendo a
la sede y la sede dándola por buena.

*Por qué no cabe en una grada*: es la grada D llevada al extremo —un tercero que puede estar
caído— y además es el único sitio donde se comprueba que nuestra lectura de `autoscript.js` y la
sede coinciden de verdad.

### 5. La cancelación

Cancelar desde la ventana del trámite y comprobar que la sede recibe `err-11:=AF500001` y lo
trata como cancelación, no como error.

*Por qué no cabe en una grada, hoy*: el formato lo comprueban los fixtures de la grada A, y que
el cliente lo interprete como cancelación **sí** lo puede medir ya el banco de conformidad. Lo
que falta es el otro extremo: hasta que exista el trámite que se cancela desde la ventana
([#362](https://github.com/sgomez/rfirma/issues/362),
[#363](https://github.com/sgomez/rfirma/issues/363)) no hay nada que cancelar. **Es la próxima
fila que sale de esta lista**, y sale al banco, no a otra grada.

### 6. El trámite entero sobre el árbol de desarrollo

Con `just dev` en una terminal y `just dev-handler` en otra —que registra el binario de
`target/debug` como manejador del esquema en la sesión del usuario—, pulsar el enlace `afirma://`
de una sede y comprobar tres cosas seguidas:

1. lo que se abre es la **ventana de sede** y no la principal;
2. delante queda lo que la sede manda —el documento, si es firma o cofirma, y los certificados
   que ella acepta—, y al consentir se pide el PIN;
3. el trámite **termina**: la sede da la firma por buena, y cancelando en vez de firmar recibe
   `CANCEL`.

Al acabar, `just dev-handler off` le devuelve el esquema a quien lo tuviera.

*Por qué no cabe en una grada* (TD-79): las dos mitades son del escritorio y no del código. Qué
aplicación arranca al pulsar el enlace lo decide el registro `x-scheme-handler` —lo mismo que la
fila 3, y por eso ésta va debajo—, y **qué ventana se abre** sólo se ve con un gestor de ventanas
delante: que el arranque decida abrir la de sede lo miden las gradas A y B
(`src/app/startup.rs`), y que el trámite entero llegue del canal al cable, la grada A
(`src/app/errand.rs`, TD-72); lo que ninguna puede medir es que esas dos decisiones se vean sobre
una pantalla de verdad.

### 7. `rfirma` en una consola nueva de Windows

Con el instalador de la etiqueta, en una sesión de Windows:

1. **instalar** y abrir una consola **nueva** de cmd y otra de PowerShell: `rfirma listaliases`
   responde en las dos sin reiniciar la sesión, y `where.exe rfirma` nombra `rfirma.com` antes que
   `rfirma.exe`;
2. **actualizar** con el instalador siguiente (o el mismo, encima): la carpeta de rFirma sigue en el
   PATH del usuario **una sola vez** (`[Environment]::GetEnvironmentVariable('Path','User')`), y las
   demás entradas siguen como estaban, `%VARIABLES%` sin expandir incluidas;
3. **desinstalar**: la carpeta sale del PATH del usuario y nada más cambia en él.

*Por qué no cabe en una grada* (ADR-0041): es el gancho de NSIS sobre un instalador de verdad. Que
el PATH del usuario llegue a una consola nueva depende del aviso al Explorador, que hereda el
entorno a lo que se abre después, y distinguir actualizar de desinstalar depende de cómo el
actualizador de Tauri llama al desinstalador anterior; ninguna de las dos cosas existe fuera de una
sesión de escritorio con el instalador ejecutado. Que `rfirma.com` gane al `.exe` en cmd y en
PowerShell sí lo mide el CI de Windows (`just smoke-console`).

### 8. La factura en su marco aislado, en los tres webviews

En **Linux (WebKitGTK)**, **Windows (WebView2)** y **macOS (WKWebView)**, una sede manda a firmar
una FacturaE 3.2.1 o 3.2.2 de prueba, con datos inventados, y en la vista ampliada:

1. **la factura se ve** como en FACe —emisor, receptor, líneas y totales—, y no como XML;
2. **los códigos salen traducidos** (clase de impuesto, forma de pago, residencia), prueba de que
   corren los scripts de la hoja, y los datos del emisor y del receptor se despliegan;
3. desde la consola de las herramientas de desarrollo, **en el contexto del marco**,
   `window.__TAURI__` y `window.__TAURI_INTERNALS__` son `undefined`, `parent.document` lanza un
   error de seguridad y un `fetch("https://example.org")` lo bloquea la CSP;
4. el tabulador entra en el marco y sale de él, y con el foco fuera, Escape cierra el panel de
   firmas o la ventana como en cualquier otro documento.

*Por qué no cabe en una grada* (ADR-0051): lo que se mide es el aislamiento que da cada motor al
`iframe` con `sandbox="allow-scripts"` servido por un esquema propio, y la CSP que aplica a su
respuesta. jsdom no tiene motor de verdad, y el CI no levanta los tres webviews con una ventana de
sede delante. Que el marco lleve ese `sandbox` y ese `src` lo mide la grada A
(`SedeWindow.expanded.test.tsx`); que el esquema sirva el HTML con su CSP, también
(`invoice_scheme/tests.rs`).

## Condición de salida

Esta lista **no es permanente**. El día que exista un arnés de navegador sin cabeza capaz de
**conceder el permiso de red local** y de **sembrar el `nssdb`** de forma reproducible, las filas
1 y 2 bajan a una grada nueva. La 5 no espera a eso: baja al **banco de conformidad** en cuanto
haya un trámite que cancelar. Este fichero se queda entonces con las que necesitan una sede o un
instalador de verdad —la 3, la 4 y la 7—. Está escrito aquí y no en el ADR porque es estado de la
lista, y lo lee quien la ejecuta.
