# Qué ofrece AutoFirma para firmar varios documentos desde el escritorio y la línea de órdenes (issue #2287)

## La pregunta

¿Qué ofrece AutoFirma 1.9.x para firmar varios documentos de una vez **sin que lo pida una sede**?
En el escritorio: si se eligen varios ficheros o una carpeta, con qué configuración se firman, qué
pasa con la firma visible en PDF, adónde van las firmas y con qué nombre, cuántas veces se pide el
PIN, qué pasa si falla uno y qué resultado se enseña. En la línea de órdenes: si hay una orden de
lote, sus parámetros, su entrada, su salida y sus códigos de salida. Y desde qué versión existe cada
cosa y qué dicen los manuales.

## La respuesta corta

* **En el escritorio sí hay lote («firma masiva»), desde la 1.6.5.** Se eligen varios ficheros en
  el diálogo o se arrastran ficheros y carpetas, que se recorren enteras. No hay configuración por
  documento: cada fichero toma el formato que las preferencias asignan a su tipo, se elige un
  certificado para todos, se pide una carpeta de salida y las firmas se guardan allí, con el
  sufijo `_signed` y la estructura de subcarpetas. Un fallo no detiene el lote: el documento queda
  marcado como «Firma incorrecta», sin motivo, y la cabecera dice «Proceso finalizado con errores».
* **En la línea de órdenes no hay un equivalente.** `batchsign` existe, pero no firma ficheros
  locales: es el lote XML **trifásico remoto** de las sedes, que exige `-preurl` y `-posturl` de un
  servidor de lotes. No admite JSON, ni lote local, ni una lista o carpeta de ficheros. Además, casi
  todo fallo de `batchsign` sale con código 0.
* **Los manuales del CTT apenas lo cuentan.** El *whatsnew* anota la firma masiva (1.6.5) y la firma
  visible masiva (1.8); el manual de usuario 1.8.2 lista `batchsign` sin explicarlo y avisa de que
  con JMulticard el PIN puede pedirse por cada documento. Del 1.9 no hay *whatsnew* ni manual en
  `clienteafirma-docs`.

## Fuentes y su alcance

| Fuente | Qué es | Cómo se obtuvo |
|---|---|---|
| `ctt-gob-es/clienteafirma`, tag `v1.9.2`, commit `b4fe147c322932ebdd11e25db3134af934e0e832` | El código de AutoFirma | `git clone`, leído como datos, sin compilar |
| `ctt-gob-es/clienteafirma-docs`, commit `c8d1ec4c2fa991e897839e6512e06aaedfcf0d62` (22-06-2023, la cabeza de la rama) | `AF_whatsnew_ES.txt` y los manuales de AutoFirma 1.8.2 en `.docx` | `git clone`; el texto de los `.docx` se extrajo de `word/document.xml` |

Abreviaturas de las citas: `std/` es `afirma-simple/src/main/java/es/gob/afirma/standalone/`;
`props/` es `afirma-simple/src/main/resources/properties/`. Los mensajes se citan por su clave y su
fichero de propiedades en castellano. Los `.docx` no tienen páginas fijas: se citan por apartado.

El módulo `afirma-standalone` (el antiguo Cliente @firma de escritorio, con su asistente
`wizardmultifirmamasiva`) **no es AutoFirma**: no figura entre los módulos de `pom.xml` y no se
ha tenido en cuenta.

## El escritorio: la firma masiva

### Cómo se eligen los documentos

* El botón «Seleccionar ficheros a firmar» abre `AOUIFactory.getLoadFiles(…, false, true, …)`
  (`std/ui/SignPanel.java:939-950`): `selectDirectory=false`, `multiSelect=true`
  (`afirma-core/src/main/java/es/gob/afirma/core/ui/AOUIFactory.java:264-272`). En el diálogo se
  eligen **varios ficheros, no una carpeta**.
* Arrastrar a la ventana pasa la lista tal cual, carpetas incluidas; solo se descartan las URL
  `http`, `https` y `ftp` (`std/ui/DropDataFileListener.java:77-103`).
* `filterFiles` recorre cada carpeta **recursivamente** y se queda con todo fichero legible, sin
  filtrar por extensión ni saltarse los ocultos (`std/ui/SignPanel.java:455-479`).
* Un fichero que no se puede leer o analizar se registra en el log («se salta al siguiente») y
  desaparece de la lista sin avisar a la persona (`std/ui/SignPanel.java:421-437`).
* Con más de un documento, el panel inferior cambia a `SignPanelMultiFilePanel`
  (`std/ui/SignPanel.java:1087-1095`), una lista con nombre, formato de firma y tamaño
  (`std/ui/SignPanelMultiFilePanel.java:76-86`).

### Con qué configuración se firma

**Una sola, la de las preferencias, aplicada según el tipo de cada fichero.** No hay ajustes por
documento:

* `configureDataSigner` detecta el tipo (PDF, FacturaE, OOXML, ODF, firma CAdES/XAdES, XML o
  binario) y toma el formato de la preferencia `PREFERENCE_GENERAL_DEFAULT_FORMAT_*` de ese tipo
  (`std/ui/SignPanel.java:523-590`). Un PDF ya firmado y una firma CAdES/XAdES pasan a cofirma
  (`std/ui/SignPanel.java:531-535`, `566`).
* Al firmar, las firmas CAdES y XAdES de entrada reciben la multifirma de las preferencias
  (cofirma, contrafirma de hojas o de árbol) (`std/ui/SignPanel.java:874-910`).
* Las propiedades del sistema (`-D…`) se añaden a los extraParams de cada documento
  (`std/ui/SignPanelSignTask.java:226-230`).
* Con más de un documento se añade `headless=true` a cada uno: no se abre ningún diálogo por
  documento (`std/ui/SignPanelSignTask.java:236-239`). Lo que en un documento suelto sería una
  pregunta (una contraseña de PDF, una confirmación) es, en el lote, un fallo de ese documento
  (`std/ui/SignPanelSignTask.java:384-427`).
* Los documentos cuya firma de entrada es inválida se omiten si la preferencia no lo permite
  (`std/ui/SignPanelSignTask.java:218-224`).
* Si la preferencia `PREFERENCE_GENERAL_CONFIRMTOSIGN` está activa, antes de firmar se pide **una
  sola** confirmación con el número de documentos (`std/ui/SignPanel.java:232-256`; «Se va a
  realizar la firma electrónica de %0 documentos», `ConfirmSignatureDialog.2`,
  `props/simpleafirmamessages.properties:34`).

### La firma visible en PDF

Existe desde la 1.8 (commit `d34c87395`, 26-01-2022, «Firma masiva visible en PDF»; *whatsnew*
abajo). Con más de un documento:

* Si es visible o no lo decide la preferencia `padesVisibleSignature`, no la casilla del panel de
  un documento, y la marca (sello de imagen) queda desactivada (`std/ui/SignPanel.java:273-286`).
  El nivel de certificación se lee tras comprobar esa misma preferencia de firma visible, no una de
  PDF certificado (`std/ui/SignPanel.java:282-285`).
* **El primer PDF de la lista hace de plantilla**: de él se sacan los campos de firma vacíos y en él
  se dibuja el recuadro (`std/ui/pdf/VisiblePdfSignatureManager.java:42-59`). El campo elegido se
  aplica por nombre a todos los documentos (`…/VisiblePdfSignatureManager.java:112-115`), y los
  parámetros del recuadro, a todos los PDF (`…/VisiblePdfSignatureManager.java:180-193`).
* El diálogo sabe que es masivo y lo dice: «Inserte o seleccione el área de firma visible para todos
  los documentos» (`std/ui/pdf/SignPdfUiPanel.java:419-427`; `SignPdfUiPanel.20`,
  `props/signpdfuimessages.properties:26`).
* Si en un PDF no existe la página o el recuadro se sale de ella, se reintenta sin página ni
  posición (`std/ui/SignPanelSignTask.java:635-660`) y al final se avisa con la lista de esos
  ficheros: «No se pudo aplicar la firma visible correctamente a los siguientes documentos…»
  (`std/ui/SignPanelSignTask.java:533-548`; `SignResultPanel.34`,
  `props/simpleafirmamessages.properties:781`).

### Certificado y PIN

* Se elige **un certificado para todo el lote**, antes de pedir la carpeta de salida
  (`std/ui/SignPanelSignTask.java:171-187`, `737-761`), y se firma documento a documento con esa
  clave (`…/SignPanelSignTask.java:215-334`).
* AutoFirma no agrupa los PIN: cuántas veces se pide depende del almacén. Con el DNIe por
  JMulticard, el diálogo del PIN tiene una casilla para recordarlo; marcada, el PIN se reutiliza
  durante una hora (`afirma-keystores-jmulticard-ui/…/DnieCacheCallbackHandler.java:24`, `76-116`),
  y la confirmación de firma del DNIe se pide una vez (`…/DnieCacheCallbackHandler.java:66-72`). El
  manual de usuario lo cuenta así: «La biblioteca JMulticard pedirá el PIN de las tarjetas siempre
  que lo requiera, lo que puede suponer insertarlo por cada documento de firma en los procesos de
  firma masiva» (`AF_manual_instalacion_usuarios_ES.docx`, apartado «Uso de DNIe y tarjetas
  inteligentes»).
* **Un PIN incorrecto reinicia el lote entero**: se recarga el almacén, se vuelve a pedir el mismo
  certificado y se llama otra vez a `doSignature()` (`std/ui/SignPanelSignTask.java:344-371`), que
  pide de nuevo la carpeta de salida y firma desde el primer documento, también los ya guardados
  (`…/SignPanelSignTask.java:189-198`).
* Un almacén bloqueado, un fallo de autenticación o cancelar en la tarjeta detienen el lote con un
  mensaje (`std/ui/SignPanelSignTask.java:335-383`).

### Adónde van las firmas y con qué nombre

* Con más de un documento se pide **una carpeta de salida** antes de firmar; el diálogo se abre en
  la carpeta del primer fichero (`std/ui/SignPanelSignTask.java:189-198`, `787-809`; «Seleccione el
  directorio de salida», `SignPanelSignTask.3`, `props/simpleafirmamessages.properties:752`).
* El nombre sale de `getSignedName(nombre, "_signed")` del firmador
  (`std/ui/SignPanelSignTask.java:469-470`): `informe_signed.pdf` en PAdES
  (`afirma-crypto-pdf/…/AOPDFSigner.java:353-356`), `informe.pdf_signed.csig` en CAdES
  (`afirma-crypto-cades/…/AOCAdESSigner.java:450`), `…_signed.xsig` en XAdES
  (`afirma-crypto-xades/…/AOXAdESSigner.java:1216`), y en OOXML y ODF se conserva la extensión
  (`afirma-crypto-ooxml/…/AOOOXMLSigner.java:164-173`, `afirma-crypto-odf/…/AOODFSigner.java:770-777`).
* **Se reproduce la estructura de subcarpetas** respecto a una carpeta base, que es la carpeta padre
  de ruta más corta entre los documentos, no su prefijo común (`std/ui/SignPanelSignTask.java:200-211`,
  `471-477`). Las subcarpetas que faltan se crean (`…/SignPanelSignTask.java:830-832`).
* Si ya existe un fichero con ese nombre, se añade `(1)`, `(2)`… antes de la extensión, salvo que
  la preferencia `massiveOverride` (por defecto `false`) mande sobrescribir
  (`std/ui/SignPanelSignTask.java:479`, `817-837`;
  `afirma-ui-simple-configurator-common/src/main/resources/properties/preferences.properties:33`).
  Se configura en las preferencias generales (`std/ui/preferences/PreferencesPanelGeneral.java:702`,
  `742`) y en el registro de Windows (`AF_manual_instalacion_y_gestion_ES.docx`, apartado
  «Opciones Generales»).
* Un documento suelto no usa nada de esto: al final se pide dónde guardar su firma
  (`std/ui/SignPanelSignTask.java:498-516`).

### Qué pasa si falla uno

**El lote sigue.** Un fallo al leer el fichero, al firmarlo o al guardarlo hace `continue`, y ese
documento se queda sin fichero de firma (`std/ui/SignPanelSignTask.java:291-301`, `428-464`,
`485-488`). Los errores solo van al log; no se guarda el motivo en la configuración del documento.

### Qué resultado se enseña

* La pantalla `SignResultListPanel` (`std/SimpleAfirma.java:705-720`). Si algún documento no tiene
  fichero de firma, la cabecera es de error (`std/ui/SignResultListPanel.java:96-114`): «Proceso
  finalizado con errores» y «Ocurrió un error al firmar uno o varios de los documentos
  seleccionados… Firme los documentos individualmente si persiste el problema»
  (`std/ui/SignResultPanel.java:199-203`; `SignResultPanel.30` y `.31`,
  `props/simpleafirmamessages.properties:777-778`).
* Debajo, `MassiveResultProcessPanel`: la carpeta de salida con un botón para abrirla, los datos
  del certificado y la lista de documentos. Un acierto enseña la ruta relativa de la firma, su
  tamaño y un icono de éxito; un fallo, la ruta del original, tamaño 0 y un icono de error
  (`std/ui/MassiveResultProcessPanel.java:85-130`, `513-524`), con el texto accesible «Firma
  correcta» o «Firma incorrecta» (`…/MassiveResultProcessPanel.java:242-248`;
  `props/simpleafirmamessages.properties:609-610`). **No se dice por qué falló.**
* Un doble clic sobre una firma correcta la abre en el visor (`…/MassiveResultProcessPanel.java:359-360`).

## La línea de órdenes: `batchsign`

### Qué es

`batchsign` es una orden de `CommandLineCommand` (`std/CommandLineCommand.java:12-18`), anunciada
en la ayuda como «firma/multifirma de lotes de ficheros» (`std/CommandLineLauncher.java:1053`;
`CommandLineLauncher.69`, `props/commandlinemessages.properties:67`). Pese al nombre, **no firma
ficheros locales**: lee un fichero con la definición XML de un lote y llama a
`BatchSigner.signXML` con las URL de prefirma y postfirma (`std/CommandLineLauncher.java:453-510`).
Es el lote trifásico remoto XML de `afirma://batch`
([`docs/afirma/1.9.2/08-operacion-batch.md`](../afirma/1.9.2/08-operacion-batch.md)): el cliente
manda el lote y la cadena de certificados a `preurl`, firma los PKCS#1 que le devuelven y manda el
resultado a `posturl`, que compone y guarda las firmas
(`afirma-crypto-batch-client/…/BatchSigner.java:212-300`). Los datos los lee y las firmas las
escribe el servidor, según cada `datasource` y `signsaver` del lote.

No hay más camino: `CommandLineLauncher` no usa `signJSON` ni `LocalBatchSigner`, que solo llama
el protocolo (`std/protocol/ProtocolInvocationLauncherBatch.java`).

### Parámetros

La ayuda de `batchsign -help` (`std/CommandLineParameters.java:605-632`):

| Parámetro | Uso en `batchsign` | Cita |
|---|---|---|
| `-i` | Fichero con el XML del lote, en claro o en Base64 | `std/CommandLineLauncher.java:455-458`, `489-501` |
| `-o` | Fichero donde se escribe el XML de resultado | `…:465-468`, `512-518` |
| `-preurl`, `-posturl` | URL de los servicios de prefirma y postfirma de lotes; obligatorias | `…:470-476` |
| `-alias` o `-filter` | Certificado; uno de los dos es obligatorio y no se admite `-certgui` | `…:460-463`, `480-482` |
| `-store`, `-password` | Almacén y su contraseña, como en `sign` | `…:479`, `951-1018` |
| `-config` | Properties del cliente (p. ej., diálogos de confianza SSL), no de cada firma | `…:509`, `1142-1170` |
| `-xml` | Respuesta en XML `<afirma><result>…` por la consola | `…:520-526`, `1094-1112` |

El formato del lote es el `signbatch` del `BatchSigner`: `algorithm` y `stoponerror` en la raíz, y
un `singlesign` por documento con `datasource`, `format`, `suboperation`, `extraparams` y
`signsaver` (`afirma-crypto-batch-client/…/BatchSigner.java:72-170`).

### Salida y códigos de salida

* Con éxito, el XML de resultado del servidor (`<signs>`, un `<sign id>` por documento con
  `result` `OK`, `KO` o `NP` y un `reason` opcional, `…/BatchSigner.java:175-205`) se escribe en `-o`
  y por la consola sale «La operacion ha terminado correctamente»
  (`std/CommandLineLauncher.java:512-527`; `CommandLineLauncher.22`,
  `props/commandlinemessages.properties:16`).
* **Un fallo parcial no se distingue de un acierto**: los `KO` y `NP` van dentro del XML de `-o` y
  la orden sale con 0. Si sigue tras un error lo decide el `stoponerror` del lote, que aplica el
  servidor (`afirma-server-triphase-signer/…/batch/xml/SignBatch.java:148`).
* **Los errores de red, de almacén o de firma también salen con 0.** `batchByCommandLine` captura
  `IOException`, `AOException`, `KeyStoreException` y otras y **devuelve** su mensaje en vez de
  lanzarlo (`std/CommandLineLauncher.java:529-544`); `processCommandLine` imprime la respuesta y,
  como no es nula, hace `System.exit(0)` (`…:197-203`).
* Salen con `-1` (255 en el proceso) los errores de parámetros y los no capturados
  (`std/CommandLineLauncher.java:99-100`, `151-195`): falta de `-i`, de `-alias`/`-filter`, de
  `-o` sin `-xml` o de las URL; alias inexistente; y una URL o cadena de certificados vacía, que
  `BatchSigner` rechaza con `IllegalArgumentException` (`…/BatchSigner.java:220-239`).
* **`-xml` sin `-o` no funciona**, aunque la validación lo permite (`…:466`): el resultado se
  escribe con `new FileOutputStream(outputFile)` antes de mirar `-xml`, con `outputFile` nulo
  (`…:512-514`), y el `NullPointerException` acaba en «Error no reconocido» y código `-1`
  (`…:186-193`; `CommandLineLauncher.50`, `props/commandlinemessages.properties:47`). La rama que
  pondría el resultado en la consola (`…:525`) no se alcanza.

### Lo que no hay

Ninguna orden de AutoFirma 1.9.2 firma una lista de ficheros o una carpeta. `sign`, `cosign` y
`countersign` toman un solo `-i` y un solo `-o` (`std/CommandLineLauncher.java:602-705`). El
parámetro `-r` («recursivo») se lee (`std/CommandLineParameters.java:157-159`), pero
`CommandLineLauncher` no lo consulta: es de las órdenes de huellas del plugin de *hash*.

## Desde qué versión y qué dicen los manuales

| Qué | Desde | Fuente |
|---|---|---|
| Línea de órdenes | 1.4 | «Se da acceso a funcionalidades criptográficas por consola» (`AF_whatsnew_ES.txt:375`) |
| `batchsign` | Ya en el primer commit de GitHub (`7de6adaee`, 11-04-2016) y en todas las etiquetas desde `v1.6` | `git log -S`, `git grep` por etiqueta; el *whatsnew* no la anota |
| Firma masiva en el escritorio | 1.6.5 | «Se agrega la funcionalidad de firma masiva para la firma de múltiples documentos o directorios desde la interfaz gráfica» (`AF_whatsnew_ES.txt:208`); commit `a4ac6caa4` (18-05-2018), ausente de `v1.6.3` y presente en `v1.6.5` |
| Firma visible masiva en PDF | 1.8 | «Se permite la firma masiva visible de documentos PDF y que esta se agregue en más de una página» (`AF_whatsnew_ES.txt:41`); commit `d34c87395` |

Lo que documentan los manuales de `clienteafirma-docs`, todos de la 1.8.2:

* **Manual de usuario** (`AF_manual_instalacion_usuarios_ES.docx`): el apartado «Uso por línea de
  comandos» dice que AutoFirma ofrece por consola «firma, firma de lotes y creación y verificación
  de hashes» y copia la ayuda general con `batchsign`, pero solo detalla `sign -help`; de
  `batchsign` no explica parámetros, entrada ni salida. El apartado del DNIe trae la nota del PIN
  por documento citada arriba. No hay apartado sobre la firma masiva en la interfaz.
* **Manual de instalación y gestión** (`AF_manual_instalacion_y_gestion_ES.docx`): documenta
  `massiveOverride` en «Opciones Generales» y repite la nota del PIN.
* **Manual de plugins** (`AF_manual_desarrollo_plugins_ES.docx`, para la 1.8): los plugins pueden
  poner botones en la pantalla de resultado de una firma masiva (`multi_result`) y su fin de
  operación se ejecuta una vez tras todo el lote.
* `clienteafirma-docs` termina en el *whatsnew* de la 1.8.2: de la 1.9 no hay notas ni manuales.

## Lo que queda abierto

* Cuántos PIN pide cada almacén fuera de JMulticard (PKCS#11 de la persona, CAPI, llavero de macOS)
  depende del controlador y no se ha medido; el código de AutoFirma no hace nada por agruparlos.
* No se ha ejecutado AutoFirma: lo descrito es lo que hace el código de `v1.9.2`.
