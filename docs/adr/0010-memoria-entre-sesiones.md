# Qué recuerda rFirma entre sesiones, y dónde lo guarda

El recorrido de firma validado en el
[ADR-0006](0006-firma-visible-se-configura-sobre-el-documento.md) da por hecho
que la aplicación recuerda cosas: la bandeja lista documentos recientes, y
Preferencias promete reutilizar la última configuración de firma visible. Nada
de eso estaba en el inventario cerrado de capacidades del prototipo, y AutoFirma
no sirve de oráculo porque **no tiene lista de recientes en absoluto** (sí
guarda la configuración de firma visible, en `java.util.prefs`, y la rúbrica
**como ruta**, que es justo lo que aquí se rechaza).

Se recuerdan **seis cosas**, partidas en dos grupos según quién las decide.

**Configuración** (la elige el usuario): el idioma, el tema, dónde se guarda el
documento firmado, los interruptores, y el fichero de la rúbrica.

**Estado** (lo acumula la aplicación sola): los documentos recientes, la última
configuración de firma visible y el certificado usado la última vez. La enmienda
del final le suma la última carpeta abierta.

La distinción no es cosmética: en Windows el estado no debe viajar en un perfil
móvil y la configuración sí, y en Linux `XDG_STATE_HOME` existe exactamente para
esto. Borrar el estado no reconfigura la aplicación; borrar la configuración no
pierde el trabajo.

## Reglas que se derivan

- **Los recientes cachean metadatos**, no una ruta: nombre, insignia, `mtime` y
  fecha de último uso. Sin caché habría que parsear diez PDFs antes de pintar
  la bandeja, porque la insignia `Firmado`/`Sin firmar` no se deduce del
  identificador. Se revalida solo el documento que se selecciona, comparando
  el `mtime`.
- **Diez entradas, desalojo por último uso.** La bandeja no tiene buscador; si
  algún día hace falta uno, el límite estaba mal.
- **Un reciente se guarda por su ruta canónica; lo que cruza a la ventana es
  un asa opaca.** Son las dos mitades de la misma decisión y conviene no
  colapsarlas, porque este ADR las colapsó y se contradijo con el código
  ([#232](https://github.com/sgomez/rfirma/issues/232)):
  - **En disco** (`memory::recents`) la fila se identifica por la **ruta
    absoluta canónica**. Ni hashes ni inodos: rompen con las copias y con los
    sistemas de ficheros de red, y la ruta es además el mismo criterio que usa
    el portal de flatpak, cuyo permiso va con la ruta y no con el inodo
    (ID-38).
  - **Hacia la ventana** (`memory::opened`, ID-62,
    [#82](https://github.com/sgomez/rfirma/pull/92)) lo que sale es un
    **identificador opaco** que acuña el backend al abrir el documento. De él
    no se reconstruye ninguna ruta, y **no se puede recorrer por fuerza bruta
    como una ruta**, que es la fuga que cierra.

  Lo que la ventana **enseña** es otra cosa más, y la decide el
  [ADR-0011](0011-destino-del-documento-firmado.md): la ruta real donde se
  conoce, y sólo el nombre donde no —que bajo el portal es siempre—. El asa no
  se retira por eso: sigue siendo cómo se **referencia** un documento, aunque
  al lado viaje una ruta que se pueda leer.
- **Al firmar entran dos filas**, el original y el firmado, y el firmado pasa a
  ser el documento activo. Fusionarlos en una fila que «evoluciona» esconde que
  hay dos ficheros en el disco, que es lo que el usuario necesita saber para no
  mandar el equivocado.
- **Un documento que ya no responde no se purga en silencio**: la fila se
  atenúa con la insignia `No disponible` y ofrece quitarla. Un PDF en un USB
  desmontado, o cuyo permiso del portal ya no vale, no está borrado.
- **La rúbrica se copia**, no se referencia. Es una sola, y se sustituye al
  elegir otra. Guardar la ruta —lo que hace AutoFirma— pierde la rúbrica en
  silencio en cuanto el usuario mueve el PNG.
- **Del certificado se guarda cómo volver a encontrarlo, no quién es**: el
  módulo PKCS#11 y la etiqueta o ID en el token, nunca el titular ni el DNI. Se
  relee del token al arrancar; si no está, el panel vuelve a «Sin certificado»
  sin ruido.
- **Apagar «Recordar mi actividad» vacía el estado**, con confirmación; las
  rondas de firmas recordadas se quedan (enmienda del final). Conservar
  el fichero mientras la preferencia dice que no se recuerda nada incumple lo
  que promete el rótulo. «Vaciar la lista» sigue existiendo aparte: es «hoy no,
  mañana sí».
- **Apagar «Recordar la configuración de firma visible» significa no guardarla**,
  no guardarla y no aplicarla. Estado invisible que reaparece meses después al
  reencender el interruptor es peor que no tenerlo.
- **Escritura atómica** (temporal + `rename`) y `"version": 1` en ambos ficheros.
  Si no parsea o la versión es desconocida, se renombra a `.bak` y se arranca con
  los valores por omisión, avisando una vez. Una preferencia corrupta no puede
  impedir firmar.
- **El idioma sale del locale del sistema** mientras no haya configuración
  guardada: el primero de los locales preferidos que sea uno de los cinco
  admitidos, con español como recurso. La bienvenida del asistente lo enseña ya
  resuelto y deja cambiarlo; no pregunta lo que la aplicación ya sabe.

## Las rutas son la implementación en Linux de tres nombres

Un único módulo, `paths.rs`, es el **único sitio del código que decide rutas
por sistema operativo**. Expone `config_file()`, `state_file()` y `rubric_path()`;
el resto de la aplicación no sabe qué sistema hay debajo, y añadir macOS o
Windows a las rutas toca un fichero. Los demás condicionales de sistema, los de
los adaptadores que solo existen en un escritorio Linux, viven en la lista
cerrada del [ADR-0035](0035-windows-como-segunda-plataforma-dependencias-por-target-y-adaptadores-no-disponibles.md). Se apoya en el resolutor de rutas de Tauri v2, que ya
está en el proyecto: ni `directories` ni Tauri ofrecen un directorio de estado
fuera de Linux, así que esa parte la pone el módulo.

|         | configuración                          | estado                     | rúbrica                |
| ------- | -------------------------------------- | -------------------------- | ---------------------- |
| Linux   | `$XDG_CONFIG_HOME/rfirma/`             | `$XDG_STATE_HOME/rfirma/`  | `$XDG_DATA_HOME/rfirma/` |
| Windows | `%APPDATA%\rfirma\`                    | `%LOCALAPPDATA%\rfirma\`   | `%APPDATA%\rfirma\`    |
| macOS   | `~/Library/Application Support/rfirma/` | el mismo, otro fichero     | el mismo               |

Formato JSON en los dos ficheros, porque los escribe la aplicación y nadie los
edita a mano. macOS no distingue configuración de estado y ahí la separación se
colapsa a dos ficheros en el mismo directorio; Windows encaja mejor que Linux,
porque `%LOCALAPPDATA%` impide solo que una lista de rutas locales viaje por la
red.

## Consequences

- La bandeja gana un tercer valor de insignia, `No disponible`, que el
  vocabulario de dos valores de su ficha no contemplaba.
- Preferencias gana un interruptor, «Recordar mi actividad», y un botón «Vaciar
  la lista». El interruptor cubre recientes **y** certificado: son la misma
  promesa al usuario del ordenador compartido.
- La carpeta de destino se comprueba **antes de firmar**, no al guardar. Qué
  pasa cuando no está lo fija el
  [ADR-0011](0011-destino-del-documento-firmado.md), que retira la degradación
  «junto al documento original» que aquí se describía. Ojo al matiz: ese destino
  **existe** —es el modo de destino por omisión—, pero no como repuesto de otro
  ajuste cuando algo falla: si la carpeta que toca no está, se avisa antes de
  firmar. Firmar y luego no poder escribir obliga a explicar que el documento
  está firmado pero en ningún sitio.
- El formato de la rúbrica se valida al elegirla, no al firmar, porque los
  formatos admitidos se fijan en tiempo de construcción
  ([ADR-0004](0004-libreria-nativa-distribuida-en-el-paquete.md)).
- El hito v0.1 es solo Linux; las columnas de macOS y Windows se registran ahora
  porque el momento de saberlo es antes de escribir `paths.rs`, no después.

## Enmienda: el tema

La configuración gana una sexta memoria, **el tema** (`system`, `light`,
`dark`), que no estaba cuando se escribió este ADR. Es del grupo de la
configuración por la misma razón que el idioma: lo elige el usuario y la
aplicación obedece. Por omisión vale `system`, que **no es «claro»** sino no
forzar nada y dejar que mande `prefers-color-scheme`: es lo que hacía la ventana
antes de que el ajuste existiera, y abrir en claro dentro de un escritorio
oscuro parece un fallo.

## Enmienda: la última carpeta abierta

El estado gana una memoria más, **la última carpeta de la que se abrió un
documento**, para que el diálogo de abrir vuelva a aparecer ahí. La decide la
enmienda del [ADR-0011](0011-destino-del-documento-firmado.md); lo que le toca a
este es dónde vive y qué se la lleva.

Es **estado y no configuración**: nadie la elige, la acumula la aplicación sola
al abrir documentos. Así que va al fichero de `XDG_STATE_HOME` y **«Recordar mi
actividad» se la lleva** igual que a los recientes y al certificado —es la misma
promesa a quien firma en un ordenador compartido, y una carpeta del anfitrión
que sobreviviera a «Vaciar la lista» diría por dónde anduvo el anterior—.

En el flatpak vale `None` siempre: el portal no dice de qué carpeta salió el
documento, así que no hay nada que apuntar. No es un campo que se apague por
prudencia, es uno que allí nunca llega a tener valor.

## Enmienda: la ventana, y la posición del recuadro por documento

Añadido con el hito v0.2 ([#123](https://github.com/sgomez/rfirma/issues/123)).
Son dos cosas: una memoria nueva y un reparto distinto de una que ya estaba.

### El tamaño de la ventana no se recuerda

rFirma abre siempre al tamaño con que se construye la ventana principal —1280x720, con un mínimo de
800x560— y quien quiera otra cosa maximiza o arrastra un borde. No hay ninguna
memoria de ventana en `state.json`, ni se llama a `set_size` en el arranque.

**Recordarlo se probó y salió mal.** La medición está en el cuerpo de esta
decisión y no en un issue porque es la razón entera:

- Bajo GTK, `set_size` y `inner_size()` **no miden lo mismo**. El primero fija
  el contenido; el segundo devuelve la superficie con las sombras del CSD
  dentro. Guardar la segunda medida para reponerla con la primera sumaba
  **52x99 px en cada arranque** (GNOME 49/Wayland), y a los ocho arranques la
  ventana ya no cabía en una pantalla de 1440 de alto.
- Ese error concreto tiene arreglo —preguntarle el contenido a GTK—, pero deja
  en pie el resto: un tamaño guardado en un monitor no tiene por qué caber en
  otro, y **recortarlo no es implementable en Wayland**. El área útil no es
  consultable (`work_area` devuelve el monitor entero, comprobado en Tauri y en
  GDK: un panel superior de 48 px no lo sabe nadie), y `current_monitor()`
  contesta el monitor equivocado durante los primeros ~200 ms, que es
  justamente cuando habría que decidir.
- Y el sistema operativo no lo hace por nosotros: ningún compositor Wayland
  restaura geometría entre arranques, porque no hay protocolo para eso.

Así que la opción descartada es **recordar el tamaño**, con o sin
`tauri-plugin-window-state` —ese plugin, además, trae su propio fichero, su
propio formato y su propio momento de escritura, que es una cuarta ruta de
persistencia al lado de las tres que este ADR se ha molestado en nombrar—. Lo
que se gana a cambio: la ventana **siempre** cabe, y no hay ni un píxel de
código que dependa de lo que el compositor tenga a bien contestar.

**La posición tampoco se repone**, y por el mismo sitio: `xdg_toplevel` no tiene
ninguna petición de posición y el compositor decide. Que en X11 funcionara no
basta para que la misma memoria signifique dos cosas distintas según la sesión.

### La posición del recuadro se recuerda por documento, no en Preferencias

Este ADR guardaba «la última configuración de firma visible» como una sola cosa
del grupo de estado. Se parte en dos:

- **Global**, y gobernado por el interruptor de Preferencias: el propio
  interruptor de firma visible, el modelo de su contenido —con la frase, si es
  *Personalizada*—, «Con rúbrica» y el tamaño del recuadro. Eso es lo que se
  reutiliza en el siguiente documento.
- **Por documento**: la **página y la posición** del recuadro, guardadas en la
  fila de recientes de ese documento.

Reponer sobre un documento nuevo una posición elegida para otro es lo que
rechaza el ID-22: el recuadro acaba fuera de página, o encima del texto, y el
usuario tiene que arreglarlo cada vez. Un recuadro colocado a mano en la
página 3 de un contrato no dice nada de dónde va en un modelo 036.

Cuesta acoplar la ficha 3 a la 2 —sin fila de recientes no hay dónde guardar la
posición—, y se acepta: es el mismo sitio donde ya viven los metadatos de ese
documento, y desaparece con él cuando se olvida o se vacía la lista, sin ninguna
regla de caducidad nueva.

## Enmienda: quién escribe la memoria

La instancia única que `lib.rs` registra citando este ADR es del **proceso de
escritorio** y solo de él (ADR-0024). Toda mutación relee el fichero y toca
un solo campo, y el fichero de estado se lee del disco en cada acceso. El
proceso de sede solo escribe el certificado por defecto en las sedes (ADR-0024);
todo lo demás lo escribe el escritorio.

## Enmienda: `setupWizardSeen` sustituye a `trustNoticeSeen`

El grupo de configuración guardaba si el aviso de confianza del primer
arranque ya se había descartado. Ese aviso desaparece entero
([#786](https://github.com/sgomez/rfirma/issues/786)) y lo sustituye el
asistente del primer arranque (docs/design/primer-arranque.md), así que la
memoria cambia de nombre y de sentido: `setupWizardSeen` se marca al pulsar
«Terminar», pase lo que pase con las dos acciones que ofrece el asistente.

**No hay migración de la clave vieja.** El campo `trust_notice_seen` de un
fichero de disco anterior se ignora al leer —`#[serde(default)]` completa
`setup_wizard_seen` a `false`, que es lo correcto: quien ya había descartado el
aviso ve el asistente una vez tras actualizar—. No se escribe código para
trasladar el valor de una clave a la otra.

## Enmienda: el certificado recordado no le responde a una sede por sí solo

La memoria del último certificado que describe este ADR es del escritorio.
Una sede nunca la escribe, y la lee solo para marcar una fila en su ventana:
de ella no sale nunca una respuesta. Tres reglas:

1. **`selectcert` con `sticky=true` preselecciona, no contesta.** La fila
   recordada llega marcada a la ventana, igual que ya ocurre al firmar con
   `already_chosen`. Sin ventana no hay certificado.
2. **El recuerdo que gobierna `sticky` pertenece a la sesión de sede que lo
   fijó**, y muere con ella; con un proceso por invocación (ADR-0024), la
   sesión es ese proceso: con WebSocket, todas las operaciones que llegan
   mientras siga su primer cliente. Lo que persiste en `state.json`
   entre sesiones sigue existiendo, pero solo para preseleccionar: en el panel
   de firma y, cuando la sesión no ha fijado ninguno, en la ventana de sede.
3. **`resetsticky` borra el recuerdo de su propia sesión**, nunca la memoria
   del usuario.

Se descartó que la sede tampoco leyera la memoria del escritorio: la ventana
de sede ya preselecciona la fila recordada, y quitarle esa marca obliga a la
persona a buscar su certificado cada vez sin cambiar lo que recibe la sede,
que sigue sin recibir nada hasta que consiente.

Lo anterior era copiar al original, y era defensible **mientras la retención
muriera con el proceso**: allí el certificado fijado vive en un estático de JVM
que se lleva por delante el cierre del canal de la sede que lo fijó. Aquí no
muere: se guarda en disco, bajo un interruptor encendido por defecto, y sin
clave de sede ni de sesión. La misma regla produce entonces otro efecto —
cualquier sede que pida `selectcert` con `sticky=true` obtiene el certificado
entero, nombre y NIF incluidos, sin que se abra nada— y dos sedes distintas
reciben el mismo, que es una huella para correlacionar a quien firma. No es
fuga de clave: la clave no sale del token (ADR-0001). Es entrega de datos
personales sin que nadie los conceda, y por eso cambia la regla.

## Enmienda: `sign` y `signandsave` preseleccionan igual que `selectcert`, y solo si el filtro nuevo acepta

Las tres reglas de la enmienda anterior son de `selectcert`, pero el recuerdo
que gobierna `sticky` es de la sesión de sede entera, no de una operación. Dos
reglas más las extienden a `sign` y `signandsave`:

1. **`sign` y `signandsave` con `sticky=true` preseleccionan, no contestan**,
   igual que `selectcert` y el lote: la fila que la sesión fijó llega marcada
   a la ventana de firma como `already_chosen`, y la firma sigue esperando el
   consentimiento de la persona.
2. **El certificado fijado solo se preselecciona si el filtro de la petición
   nueva lo acepta.** Si no, la ventana se abre sin preselección, con los
   certificados que ese filtro admite.

La suite de conformidad mide la fijación del original, y tres de sus
comprobaciones exigen justo lo que estas dos enmiendas deciden no hacer:
`selectcert_answers_the_pinned_certificate_without_asking` (la regla 1 de la
enmienda anterior), `a_certificate_pinned_by_selectcert_signs_without_asking`
(la regla 1 de esta) y
`a_pinned_certificate_ignores_the_filters_of_the_next_request` (la regla 2).
Llevan la etiqueta `rfirma:adr-0010`, y su NO CONFORME en rFirma cuenta como
explicado.

### Considered Options

- **Que el fijado se salte el filtro nuevo, como el original.** Es lo que hace
  `AutoFirma` (`ProtocolInvocationLauncherSign`, 1.9.2): con `sticky=true`
  contesta directamente con el certificado fijado, sin mirar si el filtro de
  la petición lo admite. Se descarta: contestar con un certificado que
  incumple el filtro que la propia petición declara es contradecirse, una de
  las excepciones del ADR-0023 al «se sigue al original».

## Enmienda: el certificado fijado contesta sin preguntar, como en el original

Esta enmienda deroga la regla 1 de las dos anteriores: con `sticky=true`, el
certificado que la sesión fijó **contesta sin preguntar**. `selectcert` lo
devuelve sin abrir la ventana, y `sign`, `signandsave` y el lote firman con
él sin esperar a la persona, como `AutoFirma`
(`ProtocolInvocationLauncherSign.java:518-521`,
`ProtocolInvocationLauncherSelectCert.java:139-142`, 1.9.2). Lo fija
cualquier operación con `sticky` que la persona consienta, también una
firma (`ProtocolInvocationLauncherSign.java:643`), no solo `selectcert`.

La regla derogada nació contra un recuerdo que vivía en disco, sin clave de
sede ni de sesión, y que cualquier sede leía. La regla 2 de la primera
enmienda ya lo ató a la sesión que lo fijó, que con el ADR-0024 muere con su
proceso: es la condición en que esa enmienda daba por defendible copiar al
original. Preguntar otra vez solo añadía una ventana que la gente que llega
de `AutoFirma` no espera y que un portafirmas repite en cada petición.

Se mantienen el resto de reglas: el fijado es de la sesión y no del
escritorio, `resetsticky` lo suelta, y solo se usa si el filtro de la
petición nueva lo acepta; si no, se pregunta con los que ese filtro admite.
Por esta última, `a_pinned_certificate_ignores_the_filters_of_the_next_request`
sigue con la etiqueta `rfirma:adr-0010`;
`selectcert_answers_the_pinned_certificate_without_asking` y
`a_certificate_pinned_by_selectcert_signs_without_asking` la pierden.

### Considered Options

- **Firmar sin preguntar solo si la persona lo permite en Preferencias**, como
  `headless` (ADR-0032). Se descarta: la persona ya eligió el certificado con
  `sticky` en esa misma sesión, y el original no lo condiciona a nada.

## Enmienda: las rondas de firmas

Cada equipo recuerda sus rondas de firmas (ADR-0056), las que organiza y en las
que participa: el nombre del documento, quién es la persona y el último estado.
**El enlace, solo entre los secretos cifrados** (abajo): sin llavero no se guarda nada y hay que
volver a pegarlo, también quien organiza la ronda. El documento no se guarda en disco
sin que la persona lo pida. Van en su propio fichero, `rounds.json`, junto al
estado: así ni se borran con él ni la consulta periódica compite por escribirlo.

**No dependen de «Recordar mi actividad»**: apagado, se guardan igual, porque sin
ellas no habría forma de seguirlas ni de dejar de compartirlas. «Vaciar la
lista» tampoco las borra. Una ronda sale de la lista con «Quitar de la lista», si
la organiza otra persona, o con «Dejar de compartir…», si la organizas tú.

El enlace, los nombres y las URL no aparecen en registros ni en un informe de
problema (ADR-0054).

### Los secretos van en un fichero cifrado, y su clave, en el llavero

Los enlaces de las rondas, la sesión de Google y el secreto del cliente propio van juntos en
`secrets.sealed`, junto al estado, cifrado con `age`. En el llavero hay **una sola entrada**, la clave
de 256 bits que lo abre, para que macOS pregunte una vez y no una por secreto (ADR-0040). Es igual en
las tres plataformas. **El PIN del Almacén de rFirma no va ahí**: sigue en su propia entrada
(ADR-0034), porque perderlo deja sin abrir los certificados instalados.

- **Los nombres de los secretos van dentro del cifrado.** Fuera solo queda la versión del formato, para
  reconocer un fichero de una versión futura aunque cambie el cifrado: ese no se toca, y rFirma se porta
  como sin llavero.
- **La clave se crea al guardar el primer secreto, nunca al leer**, y se lee del llavero una vez por
  proceso. Sin fichero no se acude al llavero; al borrar el último secreto, se borra el fichero.
- **Negar no es perder.** Con el llavero negado o sin contestar no se crea otra clave ni se toca el
  fichero. Los secretos se dan por perdidos solo si el llavero contesta que no tiene la clave o si el
  fichero no se abre con ella: leer dice que no hay nada, el siguiente guardado empieza otro fichero y
  borrar un secreto borra el fichero entero.

## Enmienda: el certificado por defecto en las sedes

El estado gana **el certificado por defecto en las sedes**, el que la persona
elige para que llegue marcado en la ventana de sede. Es una memoria distinta de
la del último usado, y en las sedes la sustituye: **la ventana de sede ya no
marca el último usado**, que queda para la ventana principal y para
`-certtui`. Esto deroga lo que decía la regla 2 de «El certificado recordado no
le responde a una sede por sí solo» sobre preseleccionar con lo que persiste en
`state.json`. Marcar sigue sin ser contestar: la sede no recibe nada hasta que
la persona consiente. El fijado de `sticky` no cambia.

- **Lo elige la persona, y aun así es estado.** El estado se relee en cada
  acceso y cada cambio toca un solo campo; de la configuración, el escritorio
  guarda una copia viva y pisaría lo que escribiera el proceso de sede.
- **Es un dato exento**, como la comprobación de versión: ni apagar «Recordar mi
  actividad» ni «Vaciar la lista» lo borran, y se guarda también con el
  interruptor apagado.
- **Lo escribe la persona, nunca la sede.** En la ventana de sede se guarda al
  consentir, según la casilla: marcada pone el elegido; sin marcar lo quita solo
  si el elegido era el de por defecto. Ningún parámetro de la sede lo toca, y
  si la ventana consiente sola no se guarda nada.
- **Mismas coordenadas, sin la etiqueta.** La etiqueta de un certificado del
  navegador suele ser el nombre y el DNI del titular, así que no se guarda si
  hay `CKA_ID`. Sin `CKA_ID`, como en el DNIe leído con rdnie, la etiqueta
  separa los certificados de una misma tarjeta y se conserva.
- **Y la huella del certificado**, el SHA-256 de su DER: solo es el de por
  defecto si coinciden las coordenadas y la huella. Las coordenadas de un DNIe
  leído con rdnie son las mismas en todos los DNIe, así que sin ella llegaría
  marcado el de otra persona. Un certificado renovado es otro y hay que volver a
  ponerlo por defecto.
- **Uno que no se encuentra no se olvida**: puede ser una tarjeta fuera del
  lector. Se olvida cuando la persona lo quita, o al quitar su `.p12` del
  Almacén de rFirma o vaciarlo entero.
- **Las escrituras del fichero se turnan con un cerrojo**, `state.json.lock`:
  con dos procesos que lo escriben, releer antes de guardar no basta si lo hacen
  a la vez.
