# Elegir y escribir los ficheros de una Firma masiva bajo el portal del flatpak

Pregunta del [#2292](https://github.com/sgomez/rfirma/issues/2292), del mapa
[#2286](https://github.com/sgomez/rfirma/issues/2286): bajo el sandbox, ¿qué deja hacer el
portal de documentos para la **Firma masiva** tal como la fijó el
[#2288](https://github.com/sgomez/rfirma/issues/2288)? Entran ficheros y carpetas, recorridas
de forma recursiva, elegidos en un diálogo o soltados; el destino sigue los dos modos del
[ADR-0011](../adr/0011-destino-del-documento-firmado.md) y, si entra una carpeta y el modo es
«en esta carpeta», se conserva su estructura de subcarpetas.

Fuentes:

* Especificación y código de `xdg-desktop-portal` en `main` (`383383e0`): las interfaces
  [`org.freedesktop.portal.FileChooser`](https://github.com/flatpak/xdg-desktop-portal/blob/383383e02538af1487e14b9e2acda7a3684bc410/data/org.freedesktop.portal.FileChooser.xml),
  [`Documents`](https://github.com/flatpak/xdg-desktop-portal/blob/383383e02538af1487e14b9e2acda7a3684bc410/data/org.freedesktop.portal.Documents.xml)
  y [`FileTransfer`](https://github.com/flatpak/xdg-desktop-portal/blob/383383e02538af1487e14b9e2acda7a3684bc410/data/org.freedesktop.portal.FileTransfer.xml),
  y los ficheros `src/desktop-portal/file-chooser.c`, `src/desktop-portal/xdp-documents.c`,
  `document-portal/document-portal.c`, `document-portal/document-portal-fuse.c` y
  `document-portal/file-transfer.c` del mismo commit.
* GTK `gtk-3-24` (`11ba24a1`): `gtk/gtkfilechoosernativeportal.c`, `gtk/gtkselection.c` y
  `gtk/filetransferportal.c`. GTK `main` (`d16ea381`): `gdk/filetransferportal.c`.
* `tauri-plugin-dialog` 2.8.3, `rfd` 0.16.1 y `wry` 0.57.1, las versiones de `Cargo.lock`,
  leídas en el registro de cargo.
* Medición propia sobre el FUSE del portal (§5), en Ubuntu 26.04, GNOME sobre Wayland,
  `xdg-desktop-portal` 1.21.1.

## Veredicto

| Pregunta | Respuesta |
|---|---|
| ¿Muchos ficheros de una vez? | **Sí**: `multiple` en `OpenFile`; `blocking_pick_files` ya lo pide |
| ¿Una carpeta, elegida o soltada? | **Sí**: `directory` (versión 3 de `FileChooser`) y `FileTransfer` exportan la carpeta entera |
| ¿Ficheros y carpetas en un mismo diálogo? | **No**: `directory` elige carpetas *en vez de* ficheros. Al soltar, sí se mezclan |
| ¿Recorrido recursivo legible? | **Sí, medido**: todo el subárbol se lee con `read_dir` normal |
| ¿Con qué ruta? | `/run/user/<uid>/doc/<id>/<Carpeta>/sub/…/x.pdf`; la ruta real del anfitrión no se sabe |
| ¿«Junto al original» con un fichero suelto? | **No**: sigue la trampa del `.xdp-…` huérfano |
| ¿«Junto al original» con un fichero que entró dentro de una carpeta? | **Sí, medido**, si la concesión es de escritura |
| ¿«En esta carpeta» con subcarpetas? | **Sí**: `mkdir` y escritura reales dentro de la carpeta de destino |

## 1. Elegir muchos ficheros y una carpeta

### Lo que dice la especificación

`OpenFile` admite `multiple` («Whether multiple files can be selected or not») y, desde la
versión 3 de la interfaz, `directory` («Whether to select for folders **instead of** files»).
Las dos opciones son independientes en la especificación, pero `directory` sustituye los
ficheros por carpetas: **un mismo diálogo no devuelve ficheros y carpetas a la vez.** La
respuesta es `uris`, siempre `file://`.

### Qué concede el portal por cada elección

En `file-chooser.c` (`send_response_in_thread_func`), cada URI elegida se registra en el
portal de documentos con `XDP_DOCUMENT_FLAG_WRITABLE`, y con `XDP_DOCUMENT_FLAG_DIRECTORY` si
la llamada llevaba `directory`. La escritura solo se quita si el backend contesta
`writable=false`. `xdp-documents.c` (`get_document_add_flags`) lo traduce a
`AddFull` con los permisos `read`, `write` y `grant-permissions`, y las banderas
`REUSE_EXISTING | PERSISTENT | AS_NEEDED_BY_APP`, más `DIRECTORY` (la bandera 8,
`export-directory`, de `Documents.AddFull`).

Dos consecuencias:

* **La ruta** que llega es `<punto de montaje>/<doc_id>/<nombre>` (`get_document_uri`): para
  una carpeta, `/run/user/<uid>/doc/<id>/<Carpeta>`.
* **`AS_NEEDED_BY_APP`**: si la aplicación ya alcanza la ruta por sus permisos estáticos
  (`app_has_file_access` en `document-portal.c`), el `doc_id` es `""` y vuelve la ruta del
  anfitrión tal cual. En rFirma eso pasa con todo lo que está bajo `~/Documents`
  (`--filesystem=xdg-documents`), igual que midió `arrastre-bajo-el-sandbox` para el
  arrastre.
* **`PERSISTENT`**: la concesión de una carpeta sobrevive a la sesión, como hoy la de cada
  fichero y la de la carpeta de destino. Elegir una carpeta para un lote deja a rFirma con
  lectura y escritura sobre todo ese subárbol hasta que se revoque. No es un permiso nuevo
  en el manifiesto, pero sí más alcance por cada gesto.

### Cómo se llega desde Tauri

`tauri-plugin-dialog` 2.8.3 usa por omisión la feature `gtk3` de `rfd` y ofrece
`blocking_pick_files`, `blocking_pick_folder` y `blocking_pick_folders`. En `rfd` 0.16.1
(`backend/gtk3/file_dialog/dialog_ffi.rs`), `build_pick_files` y `build_pick_folders` crean un
`GtkFileChooserNative` con `gtk_file_chooser_set_select_multiple(…, 1)`, este último con la
acción `SelectFolder`. En GTK 3.24, `gtkfilechoosernativeportal.c` pasa al portal
`multiple` desde `get_select_multiple` y `directory` cuando la acción es
`SELECT_FOLDER`; si la versión de `FileChooser` del anfitrión es menor que 3, rechaza el
portal para carpetas y avisa de que es demasiado viejo. El enrutado al portal bajo flatpak es
forzoso (`rutas-reales-con-filesystem-home`, §2).

**Abierto, sin medir:** si el backend de GNOME (y el de KDE) deja seleccionar **varias
carpetas** en un mismo diálogo cuando llegan `directory` y `multiple` juntos. La
especificación no lo prohíbe y GTK lo pide, pero el backend puede ignorarlo; hace falta
abrir el diálogo en un escritorio real (labvm).

### Al soltar

`wry` 0.57.1 (`webkitgtk/drag_drop.rs`) lee lo soltado con `SelectionData::uris()`. En GTK
3.24, desde la 3.24.37, `gtk_selection_data_get_uris` acepta los destinos
`application/vnd.portal.filetransfer` y `application/vnd.portal.files` y recoge los ficheros
con `file_transfer_portal_retrieve_files_sync` (`gtkselection.c`). En el portal,
`file-transfer.c` marca cada descriptor como carpeta si `S_ISDIR` y lo exporta con
`DOCUMENT_ADD_FLAGS_DIRECTORY`; la interfaz dice «Either regular files or directories can
be registered». Así que **una carpeta soltada llega como carpeta del portal**, con el mismo
`/run/user/<uid>/doc/<id>/<Carpeta>` que la elegida.

La escritura al soltar depende de quien arrastra: `FileTransfer.StartTransfer` tiene
`writable` (por omisión `false`), y GTK 3 y GTK 4 lo registran con `TRUE`
(`file_transfer_portal_register_files (…, TRUE, …)`). Pero `file-transfer.c` rechaza
**toda** la transferencia con `Can't export file` si se pidió `writable` y el descriptor no
lo es. **Abierto, sin medir:** qué llega al soltar desde una carpeta en la que la persona no
puede escribir (un USB de solo lectura, una carpeta compartida): si GTK cae al
`text/uri-list` y la ruta del anfitrión acaba en `ENOENT` (la cuarta fila de
`arrastre-bajo-el-sandbox`) o si no llega nada.

## 2. Recorrer la carpeta: legibilidad y ruta

En `document-portal-fuse.c`, un documento de carpeta es un dominio cuyo contenido es
**físico**: las operaciones se hacen con `openat`, `mkdirat` y compañía sobre el descriptor
real del subdirectorio (`xdp_document_inode_open_child_fd`, rama `inode->physical`). No hay
lista blanca de ficheros: se ve el subárbol entero. Medido (§5): `find` sobre
`/run/user/1000/doc/<id>/Lote` devuelve las tres profundidades, y el PDF más hondo se lee.

La ruta de cada fichero es la del portal más su camino relativo:
`/run/user/<uid>/doc/<id>/Lote/sub/hondo/c.pdf`. **El camino relativo a la carpeta que entró
sí se sabe**, porque es la ruta menos la raíz que devolvió el diálogo o el arrastre; lo que
no se sabe es dónde está `Lote` en el anfitrión (`Documents.Info` y `.Lookup` contestan
`Not allowed in sandbox`, ya medido en `rutas-reales-con-filesystem-home`, §4).

**Abierto, sin medir:** el coste de recorrer una carpeta grande por el FUSE (cada `LOOKUP`
hace un `statat` sin caché, según el comentario de cabecera de `document-portal-fuse.c`), y
qué pasa con los enlaces simbólicos que salen del subárbol.

## 3. Escribir las firmas

### «Junto al documento original»

Depende de **cómo entró el fichero**, no del modo:

* **Fichero suelto** (elegido o soltado como fichero): es un documento de fichero, con un
  directorio virtual `/run/user/<uid>/doc/<id>/` que solo contiene ese fichero. Crear otro
  nombre ahí no crea un fichero real: `xdp_document_inode_open_child_fd` lo convierte en un
  temporal `.xdp-<nombre>-XXXXXX` en la carpeta real (`create_tempfile`), el huérfano que ya
  midieron el #22 y `rutas-reales-con-filesystem-home` (§4). **No hay carpeta del original.**
  Es la regla del ADR-0011 y no cambia.
* **Fichero que entró dentro de una carpeta**: su carpeta es física y escribible si la
  concesión lo es. Medido: escribir `sub/b_firmado.pdf` junto a `sub/b.pdf` devuelve OK y el
  fichero aparece en el anfitrión con su nombre, sin `.xdp-…`. Con una concesión de solo
  lectura, la misma escritura da `Permission denied` limpio.
* **Fichero bajo `~/Documents`**: llega con su ruta del anfitrión (`AS_NEEDED_BY_APP`) y su
  carpeta es escribible por `--filesystem=xdg-documents`.

Escribir en la raíz virtual del documento de carpeta (`/run/user/<uid>/doc/<id>/x.pdf`) da
`Operation not permitted` (medido): solo se escribe *dentro* de `<Carpeta>`.

### «En esta carpeta», con subcarpetas

La carpeta de destino es una concesión de carpeta del portal
(`/run/user/<uid>/doc/<id>/Documentos`, ADR-0011) o la ruta del anfitrión de `~/Documents`.
En las dos, `mkdir` es real: en el FUSE, `xdp_fuse_mkdir` exige `CHECK_CAN_WRITE |
CHECK_IS_DIRECTORY | CHECK_IS_PHYSICAL` y hace `mkdirat` sobre el directorio real. Medido:
`mkdir -p Lote/salida/sub/hondo` y la escritura dentro aparecen en el anfitrión.

La regla del ADR-0011 «la carpeta de destino no se crea nunca» viene de la trampa del #27:
una carpeta de `--filesystem` que no existe en el anfitrión se crea solo dentro del sandbox.
**Esa trampa no alcanza a las subcarpetas** de una carpeta de destino que ya se comprobó que
existe, porque ya no son un punto de montaje de `--filesystem`: dentro de una concesión del
portal lo dicen el código y la medición; dentro de `~/Documents` (montaje de enlace de
`--filesystem=xdg-documents`) **no está medido** en el flatpak de rFirma, aunque se espera lo
mismo.

Lo que no tiene estructura: los ficheros sueltos no traen subcarpeta, así que caen planos
en la carpeta de destino, y dos ficheros con el mismo nombre de carpetas distintas chocan.
El nombre libre lo resuelve hoy `documents/domain/naming.rs` para una firma; en un lote hay
que resolverlo también contra los ficheros que el propio lote acaba de escribir.

## 4. Qué hace hoy rFirma y qué cambiaría

Hoy (`origin/main`, `2f45f018`):

* **El diálogo de abrir** del escritorio pide **un fichero** (`pick_file` en
  `documents/adapters/tauri.rs`). `pick_files`, que sí pide varios, solo lo usa la carga de
  ficheros de la sede (`site_load_files`). No se elige ninguna carpeta como entrada:
  `blocking_pick_folder` solo sirve a la carpeta de destino (`choose_destination`).
* **Al soltar**, una carpeta se expande con `DocumentFiles::files_within`
  (`documents/adapters/files.rs`), que lee **un solo nivel** (`read_dir` y `is_file`), y
  después se abre el primer PDF (`dropped::first_pdf`). No hay recorrido recursivo.
* **El origen del documento** lo decide `portal_id_in` (`documents/domain/document.rs`), que
  solo reconoce `/run/user/*/doc/<id>/<fichero>`: el abuelo tiene que llamarse `doc`. Un
  fichero que entró dentro de una carpeta del portal,
  `/run/user/<uid>/doc/<id>/Lote/a.pdf`, **se toma por `Origin::Host`**. Hoy tiene dos
  efectos, por lectura del código y sin medir en el flatpak:
  * con el modo «junto al original», que es el de omisión y bajo el sandbox no se puede
    cambiar porque no hay radios, el firmado cae en `/run/user/<uid>/doc/<id>/Lote`, que es
    la carpeta real (§3), así que **funciona por accidente**;
  * `containing_location`, `containing_folder` y `real_path_of` no ven el portal y dejan
    pasar `/run/user/…/doc/…` a la ventana y a la bandeja de recientes, que es lo que la
    guarda `the_portal_path_never_crosses_to_the_window` quiere impedir y que esta no ve,
    porque construye sus enlaces del portal con la forma de un fichero suelto.
* **Escribir** es `DocumentFiles::write` sobre una carpeta ya comprobada (`deliver`); no se
  crea ninguna carpeta.

Para la Firma masiva cambiaría:

1. **Dos gestos de diálogo**, porque el portal no mezcla: «elegir ficheros»
   (`blocking_pick_files`, con filtro PDF solo como ayuda, ya que el portal deja elegir lo
   que no casa y el tipo se decide por los bytes, ADR-0050) y «elegir una carpeta»
   (`blocking_pick_folder`, o `blocking_pick_folders` si el backend deja varias). Al soltar,
   ficheros y carpetas mezclados.
2. **Recorrido recursivo** en el puerto `DocumentFiles`, que guarde para cada fichero la
   **raíz que entró** y su camino relativo: sin la raíz no se reconstruyen las subcarpetas en
   «en esta carpeta».
3. **Reconocer el portal a cualquier profundidad**: el origen pasa a ser «concesión de
   fichero» (sin carpeta del original), «dentro de una concesión de carpeta» (con carpeta
   escribible, pero sin ruta que enseñar) o «anfitrión». Las dos primeras no enseñan la ruta;
   la segunda sí puede caer «junto al original». Eso pide revisar la guarda de la frontera
   para que construya también rutas anidadas.
4. **«Junto al original» bajo el sandbox** deja de ser imposible para todo el lote: lo es
   para los ficheros sueltos y no para los que entraron dentro de una carpeta. ADR-0011 hoy
   esconde los radios en el flatpak porque «todo documento llega por el portal» sin
   carpeta; para la Firma masiva esa premisa ya no es cierta en todos los casos, y
   decidir si se ofrece el modo, o se aplica por documento con respaldo a la carpeta de
   destino, es una pregunta de diseño, no del portal.
5. **Crear subcarpetas** dentro de la carpeta de destino para «en esta carpeta», sin tocar
   la regla de no crear la carpeta de destino misma.
6. **Homónimos contra el propio lote**, no solo contra el disco.
7. **El manifiesto no cambia**: no hace falta ningún permiso nuevo; todo llega por los
   portales que ya se usan.

## 5. Medición

Sin rFirma instalado como flatpak en el equipo, se midió el FUSE del portal con otra
aplicación del anfitrión sin ningún permiso de ficheros (sus `filesystems` solo incluyen un
socket de `xdg-run`), que es lo que importa: el comportamiento es del portal, no de la
aplicación. Una carpeta `Lote/` con `a.pdf`, `sub/b.pdf` y `sub/hondo/c.pdf` en el `/tmp`
del anfitrión, que el sandbox no ve, exportada con `Documents.AddFull` (bandera 8,
`export-directory`) a esa aplicación, y luego `flatpak run --command=sh`:

```
== ls /run/user/1000/doc/82035c98
dr-x------ … .
drwxrwxr-x … Lote
== find
/run/user/1000/doc/82035c98/Lote
/run/user/1000/doc/82035c98/Lote/a.pdf
/run/user/1000/doc/82035c98/Lote/sub
/run/user/1000/doc/82035c98/Lote/sub/b.pdf
/run/user/1000/doc/82035c98/Lote/sub/hondo
/run/user/1000/doc/82035c98/Lote/sub/hondo/c.pdf
== leer
%PDF-1.4 c
== hermano junto a b.pdf
OK
== mkdir + escribir
OK
== hermano en la raiz del doc
… /run/user/1000/doc/82035c98/fuera.pdf: Operation not permitted
```

En el anfitrión, a la vez, sin ningún `.xdp-…`:

```
a.pdf
salida/sub/hondo/c_firmado.pdf
sub/b.pdf
sub/b_firmado.pdf
sub/hondo/c.pdf
```

Con la misma carpeta exportada **solo con `read`**: la lectura funciona y tanto escribir un
hermano como `mkdir` dan `Permission denied`. Al terminar, `Documents.Delete` retiró las dos
concesiones.

Lo que esta medición **no** cubre: el diálogo de verdad (qué devuelve el backend con
`directory` y `multiple`, y si contesta `writable=false`), el arrastre de una carpeta desde
Nautilus hasta la ventana de rFirma, y las subcarpetas dentro de `~/Documents` en el flatpak
de rFirma. Las tres necesitan el flatpak y un escritorio real (labvm).

## Reproducirlo

Con cualquier aplicación flatpak instalada (`<app>`), un script con `Gio` que abra la
carpeta con `O_PATH`, la pase en un `UnixFDList` y llame a
`org.freedesktop.portal.Documents.AddFull` con `([fd], 8, '<app>', ['read', 'write'])`; el
`doc_id` que devuelve da la ruta `/run/user/<uid>/doc/<doc_id>/<Carpeta>`. Después,
`flatpak run --command=sh <app> -c '…'` con `find`, `cat`, `mkdir -p` y una escritura, y
`gdbus call --session --dest org.freedesktop.portal.Documents --object-path
/org/freedesktop/portal/documents --method org.freedesktop.portal.Documents.Delete <doc_id>`
para retirar la concesión.
