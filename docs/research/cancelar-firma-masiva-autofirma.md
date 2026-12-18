# Cancelar a medias una Firma masiva en AutoFirma 1.9.2

Pregunta del [#2297](https://github.com/sgomez/rfirma/issues/2297), del mapa
[#2286](https://github.com/sgomez/rfirma/issues/2286): ¿qué hace AutoFirma 1.9.2 cuando la
persona cancela a medias una firma masiva desde el escritorio? Es un hecho para el
[ADR-0023](../adr/0023-se-sigue-al-original-salvo-contradiccion-o-riesgo-grave.md), que sigue al original.

Fuente: el código de [`ctt-gob-es/clienteafirma`](https://github.com/ctt-gob-es/clienteafirma)
en el tag `v1.9.2`, leído; no se ha ejecutado AutoFirma. Las rutas abrevian
`afirma-simple/src/main/java/es/gob/afirma/standalone/` como `standalone/` y
`afirma-simple/src/main/resources/properties/simpleafirmamessages.properties` como
`messages.properties`. Cada apartado separa lo **leído** de lo **deducido**.

## Veredicto

| Pregunta | Respuesta |
|---|---|
| ¿Se puede cancelar una vez empezada? | **No**: el diálogo de espera no tiene botón ni se cierra, y el bucle no consulta ninguna señal de cancelación |
| ¿Hay alguna salida a medias? | Solo **indirecta**: cancelar un diálogo que el almacén o la tarjeta abran durante una firma corta el lote |
| ¿Qué pasa con los ya firmados? | **Se quedan** en la carpeta de salida; no se borra nada |
| ¿Fichero a medio escribir? | **Posible**: escritura directa con `FileOutputStream` sobre el nombre final, sin temporal ni renombrado |
| ¿Qué enseña al terminar? | Lista por fichero con estado y tamaño, si el bucle llega al final; **nada** si se corta |
| ¿Progreso? | **No**: barra indeterminada y un texto fijo |
| ¿Límite de número o tamaño? | **Ninguno** en el código; cada fichero se lee entero en memoria |

## 1. Cancelar una vez empezada

**Leído.**

* Antes de empezar hay dos puntos de salida: el diálogo de confirmación de firma, si la
  preferencia lo pide (`standalone/ui/SignPanel.java:233-241`), y la elección de la carpeta
  de salida, que se pide antes del bucle cuando hay más de un fichero; cancelarla termina sin
  firmar nada (`standalone/ui/SignPanelSignTask.java:190-199`, `:787-808`).
* El trabajo corre en un `SwingWorker` (`standalone/ui/SignPanelSignTask.java:82`, `:136-142`)
  y se lanza con `execute()` sin guardar la referencia (`standalone/ui/SignPanel.java:335-343`).
  Nadie llama a `cancel()` y el bucle no consulta `isCancelled()` ni el estado de interrupción
  (`standalone/ui/SignPanelSignTask.java:215-500`).
* El diálogo de espera es `APPLICATION_MODAL` (`standalone/ui/CommonWaitDialog.java:47`), solo
  tiene una etiqueta y una `JProgressBar` (`:56-77`) y no se cierra desde la ventana
  (`DO_NOTHING_ON_CLOSE`, `:80`). Se oculta en `finishTask()` (`standalone/ui/SignPanel.java:365-371`).
* Dentro del bucle, una `AOCancelledOperationException` que suba de `signData` hace `return`
  (`standalone/ui/SignPanelSignTask.java:335-336`); una `AOCancelledSMOperationException`
  (cancelación con tarjeta) refresca el almacén y hace `return` (`:340-343`).
* Con más de un fichero se añade `headless=true` a cada firma para no abrir diálogos que
  bloqueen el proceso (`standalone/ui/SignPanelSignTask.java:226-235`).

**Deducido.** No existe un «Cancelar» de la firma masiva. La única forma de cortarla a medias
es cancelar un diálogo que no es de AutoFirma sino del almacén o del controlador de la tarjeta
(PIN, confirmación de la firma) mientras se firma un documento; `headless` evita los diálogos
del firmador, no los del almacén. Ese corte se atiende entre la firma de un documento y la
del siguiente, nunca durante la escritura. Fuera de eso, solo queda matar el proceso.

## 2. Los documentos ya firmados

**Leído.** Cada firma se guarda en la carpeta de salida en cuanto se genera, dentro de la misma
iteración (`standalone/ui/SignPanelSignTask.java:465-490`; el comentario de `:188-189` lo
dice). En ninguna rama de salida se borra un fichero ya escrito: los `return` de
`:335-343`, `:372-384` y el de `:369-370` tras un PIN incorrecto salen sin tocar el disco.

**Deducido.** Al cortar el lote, los firmados hasta ese momento se quedan en la carpeta de
salida, con su ruta relativa conservada (`:470-477`), y el resto no se firma.

Una rama relacionada: ante un PIN incorrecto, AutoFirma vuelve a pedir el mismo certificado y
llama otra vez a `doSignature()`, que recorre **la lista entera desde el principio**
(`standalone/ui/SignPanelSignTask.java:344-376`). Deducido: los documentos ya firmados antes
del fallo se firman de nuevo y, con la sobrescritura desactivada (el valor por omisión,
`afirma-ui-simple-configurator-common/src/main/resources/properties/preferences.properties:33`),
se guardan al lado como `nombre_signed(1).pdf` (`:817-829`). Abierto, sin medir: si un PIN
erróneo llega a lanzar `PinException` a mitad de lote con cada tipo de almacén.

## 3. Fichero a medio escribir

**Leído.** `saveDataToFile` (`standalone/ui/SignPanelSignTask.java:817-839`):

* sin sobrescritura, busca el primer nombre libre añadiendo `(1)`, `(2)`… (`:819-829`);
* crea los directorios que falten (`:831-833`);
* abre `new FileOutputStream(outFile)` **sobre el nombre final** y escribe el `byte[]` de la
  firma en una sola llamada (`:834-836`). No hay temporal, ni renombrado, ni `fsync`.

Si la escritura lanza una excepción, se registra y se pasa al siguiente sin borrar lo escrito
(`:484-487`); ese fichero queda sin `setSignatureFile` y la lista final lo marca como fallido.

**Deducido.** La firma está entera en memoria antes de abrir el fichero, así que la ventana
de riesgo es la de una sola escritura. Aun así, si el proceso muere en ella o el disco se
llena, queda un fichero truncado con el nombre definitivo. Con la sobrescritura activada,
`FileOutputStream` trunca primero el fichero que ya existía, que se pierde también. Como la
cancelación indirecta del §1 solo se atiende entre documentos, nunca deja un fichero a medias
por sí misma.

## 4. Qué enseña al terminar

**Leído.**

* Si el bucle termina, llama a `showResultsInfo` con todas las configuraciones y la carpeta
  (`standalone/ui/SignPanelSignTask.java:525-531`). `SignResultListPanel` marca el resultado
  global como KO si a algún fichero le falta el firmado (`standalone/ui/SignResultListPanel.java:96-112`),
  con el título «Proceso finalizado con errores» (`standalone/ui/SignResultPanel.java:199-200`,
  `messages.properties:777`).
* `MassiveResultProcessPanel` enseña la carpeta de salida con un botón para abrirla y una lista
  con columnas Fichero, Tamaño y Estado; el estado es «Firma correcta» si hay fichero firmado y
  «Firma incorrecta» si no (`standalone/ui/MassiveResultProcessPanel.java:224-249`,
  `messages.properties:604-614`). Doble clic abre la firma (`:318-330`).
* Detrás, si algún PDF no tenía la página o la posición de la firma visible, un aviso lista
  sus nombres (`standalone/ui/SignPanelSignTask.java:533-547`, `messages.properties:781`);
  esos se firman igualmente sin la colocación pedida (`:636-662`).
* Los ficheros que se saltan porque ya traen una firma no válida no producen nada (`:218-224`)
  y salen en la lista como «Firma incorrecta».

**Deducido.** Si el lote se corta (§1), los `return` saltan `showResultsInfo` y el aviso de
páginas: se cierra el diálogo de espera (`SignPanelSignTask.done()`, `:154-163`) y la persona
vuelve a la pantalla de firma **sin ningún resumen** de qué se firmó. Además, la lista de PDFs
con colocación fallida es `static` (`:100`) y solo se vacía tras enseñarla (`:546`): tras un
corte, sus nombres se arrastran al aviso del lote siguiente.

## 5. Progreso y límites

**Leído.**

* La barra es indeterminada (`standalone/ui/CommonWaitDialog.java:60-61`) y el texto es fijo:
  «Realizando la firma electrónica... Esta tarea puede tardar varios minutos.»
  (`standalone/ui/SignPanel.java:226-230`, `messages.properties:658`). La tarea nunca llama a
  `setProgress`, `publish` ni `setMessage` (`standalone/ui/SignPanelSignTask.java`, en todo el
  fichero).
* Al cargar, las carpetas se recorren de forma recursiva sin tope de profundidad ni de número
  (`standalone/ui/SignPanel.java:453-480`), y cada fichero se lee entero con
  `Files.readAllBytes` para decidir su firmador (`:482-499`). Una falta de memoria salta ese
  fichero (`:488-490`, `:431-435`). En el bucle se vuelve a leer entero (`SignPanelSignTask.java:770-780`)
  y un `OutOfMemoryError` en la firma pasa al siguiente (`:448-455`).
* No hay constantes de número ni de tamaño máximo en `afirma-simple` para la firma masiva; la
  única `MAX_SIZE` del módulo es la de las respuestas del protocolo
  (`standalone/protocol/CommandProcessorThread.java:54`).

**Deducido.** El límite real es la memoria de la JVM, por fichero; el número de ficheros solo
alarga el tiempo, sin aviso de cuánto falta.

## Abierto, sin medir

* Qué almacenes abren un diálogo por firma a mitad de lote (DNIe, tarjetas con PIN por firma,
  Windows con protección fuerte de clave) y, por tanto, en cuáles existe la cancelación
  indirecta del §1.
* Si el aviso de páginas arrastrado de un lote cortado llega a verse en el siguiente.
* El comportamiento del `masssign` de la línea de comandos queda fuera de esta nota.
