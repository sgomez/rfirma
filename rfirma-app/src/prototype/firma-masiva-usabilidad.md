# Firma masiva: estudio de usabilidad y especificación

Revisión heurística de la Firma masiva tal como está en `main` (`docs/design/firma-masiva.md`,
historias «Pantallas/Firma/Firma masiva») y la propuesta que la sustituye. Maquetas en
Storybook: «Prototipo/Firma masiva/Propuesta de usabilidad».

Caso de referencia: firmar la carpeta «Contratos 2026» (tres subcarpetas, diez PDF, uno con
contraseña, dos que no son PDF), con la firma visible en la última página, y dejar los
firmados en otra carpeta.

| | Hoy | Propuesta |
| --- | --- | --- |
| Entrar | flecha del botón partido → «Carpeta…» → diálogo (3) | soltar la carpeta (1), o «Abrir carpeta…» → diálogo (2) |
| Colocar en la última | pestaña «Plantilla» → «Varias» → teclear `-1` → arrastrar (4) | «Varias» → teclear `-1` → arrastrar (3) |
| Carpeta de salida | Preferencias → «En esta carpeta» → «Cambiar carpeta…» → diálogo → cerrar (5) | «Cambiar» → diálogo (2) |
| Firmar | «Firmar» → PIN (2) | «Firmar 10 documentos» → PIN (2) |
| **Total** | **14 gestos, 3 vistas** | **8 gestos, 1 vista** |

## Problemas encontrados

Por gravedad. Los cuatro primeros los señaló el titular; el resto salen del estudio.

1. **La carpeta no se ve arrastrable.** La zona de soltar dice «Arrastra un PDF o pulsa para
   abrirlo», y la entrada a la Firma masiva está en la flecha del botón partido (en Linux, en el
   menú de la barra de título). Nada en la pantalla dice que una carpeta entra, y al arrastrar
   no hay respuesta hasta soltar.
2. **«-1 es la última» y «se cuentan desde el final» son ayuda fija que suple un eco pobre.**
   El eco del campo solo habla si hay páginas desde el final, y entonces las da en números de
   la plantilla, que en los demás documentos no valen; la pantalla lo arregla con dos frases que
   están siempre, se escriba lo que se escriba.
3. **La carpeta de salida no se elige donde se firma.** En la Firma masiva el pie no ofrece
   «Cambiar»: manda la preferencia. Con «Junto al original», que es la de omisión, los firmados
   se mezclan con los originales y separarlos es trabajo a mano, fichero a fichero.
4. **La recursión es obligatoria y muda, y la estructura replicada no se ve.** Una carpeta entra
   entera, con todas sus subcarpetas, sin forma de dejar una fuera; y que en el destino se
   reproduzcan las subcarpetas (ADR-0011, enmienda) solo se descubre al abrir la carpeta.
5. **No se puede quitar un documento.** Lo añadido por error solo sale vaciando la lista entera
   con «Firmar otros documentos».
6. **Dos vistas para una decisión.** «Documentos» y «Plantilla» son pestañas: para ver dónde
   cae el recuadro se deja de ver la lista, y para elegir otro documento de muestra hay un
   desplegable que repite la lista.
7. **Columnas que no deciden nada.** «Págs.» solo servía para «Solo tiene *n* páginas»;
   «Carpeta» repite la ruta en cada fila.
8. **«Firma masiva» se lee como «una firma enorme».** Es el término del glosario, pero en
   pantalla se dice lo que hace: firmar varios documentos.
9. **Tras un fallo o «Detener», repetir los que faltan es empezar de cero**: volver a elegir la
   carpeta y desmarcar a mano lo ya firmado, que además no se puede desmarcar (problema 5).
10. **«Solo con problemas» es un conmutador para algo que puede ser el orden**: los que fallan,
    primero en su grupo.

## Especificación

### E1. Entrada

- La zona de soltar de la ventana vacía dice **«Arrastra aquí un PDF o una carpeta»** y lleva dos botones,
  **«Abrir PDF…»** y **«Abrir carpeta…»**. Historia: `1 · Ventana vacía`.
- **«Abrir PDF…» admite varios ficheros.** Uno abre su pestaña, como hoy; varios abren la Firma
  masiva, igual que al soltarlos. Así desaparece «Ficheros…» del menú del botón partido, que se
  queda con «Abrir carpeta…» junto a los recientes.
- **Al arrastrar sobre la ventana, un velo dice qué pasará al soltar**: «Suelta para firmar
  varios documentos» si son varios ficheros o una carpeta, y «Suelta para abrir el documento» si
  es un solo PDF. Tauri da las rutas al entrar el arrastre (`DragDropEvent::Enter`). Historias: `2 · Arrastrando una carpeta`,
  `2b · Arrastrando varios PDF`.

### E2. Una sola vista

- Desaparecen las pestañas «Documentos (N)» y «Plantilla», y el desplegable de la plantilla.
- El centro se parte: **la lista a la izquierda (320 px) y el visor a la derecha** con el
  documento de la fila elegida. **Pulsar una fila es elegir la plantilla**; ↑/↓ la recorren. Al
  entrar se elige el primer documento. Mover el recuadro en el visor lo mueve para todos.
  Historia: `3 · Revisar`.
- La decisión de la ficha («la lista en el centro, no el visor») se conserva: la lista no se
  esconde nunca. Mientras se firma y en el resultado el visor no aporta nada y la lista ocupa
  todo el centro. Historias: `4 · Firmando`, `5 · Resultado con un fallo`.

### E3. Páginas: los mismos modos, mejor eco

Se quedan «Una página | Varias | Todas», los de toda la aplicación: un juego propio para varios
documentos obligaría a mantener otra lógica. Cambia solo lo que se le dice a la persona.

- **Fuera la ayuda fija.** Desaparecen «-1 es la última» y «en cada documento se cuentan desde
  el final».
- **Un solo eco, el mismo con un documento que con varios** (`pagesEchoOf`): desaparece la
  variante «en la plantilla».
  - **En palabras, lo que se dice igual en todos los idiomas**: números (`2` → «La página 2»,
    `1,3,7` → «Las páginas 1, 3 y 7», `2-5` → «De la página 2 a la 5»), la última (`-1` → «La
    última página»), las N últimas (`-3--1` → «Las 3 últimas páginas») y hasta la última
    (`3--1` → «De la página 3 a la última»), también combinados (`1, -1` → «Las páginas 1 y la
    última»).
  - **Cualquier otra cosa, en números del documento delante**: `-2` → «En este documento, la
    página 3»; `1, -4--2` → «En este documento, las páginas 1 y 3 a 5». Sin ordinales ni
    «penúltima», que no se traducen. Con varios documentos, «este» es el de la fila elegida; si
    ahí no se resuelve, no hay eco y lo dice la fila.
  Historias: `3`, `3f`, `3h`, `3i`, y las de `PlacementBlock` para un documento.
- **El error sigue en línea y nombra la entrada** («"5-3" va al revés»), como hoy. Mientras hay
  error, ninguna fila se marca. Historia: `3g`.
- **«Ponerla aquí» en la última página escribe `-1`**, no su número, en un documento o en
  varios. Con uno da igual; con varios es lo que se quería, y enseña la sintaxis sin explicarla.
- **Con varios documentos, el campo se comprueba contra el más largo**, no contra la plantilla:
  escribir `2` con un anexo de una página delante no es un error.
- **Lo que no cabe se ve en su fila, antes del PIN**: «Solo tiene 1 página», como hoy. El visor
  de ese documento no dibuja el recuadro. Historia: `3e`.

### E4. Carpeta de salida para esta Firma masiva

- El pie lleva **«Cambiar»** junto a «Guardar en». Abre el selector de **carpeta** del sistema
  (en el flatpak, el del portal) y vale **solo para esta Firma masiva**: no toca la preferencia,
  por la misma razón que el «Cambiar» de un documento suelto (ADR-0011).
- Sin cambiar, manda la preferencia, como hoy.
- «Guardar en» enseña el destino con la estructura en marcadores, sin frases:
  - junto a cada original: «Junto a cada original» · `<nombre>-firmado.pdf`;
  - en otra carpeta, entrada por carpeta: `~/Firmados` · `<carpeta>/<nombre>-firmado.pdf`;
  - en otra carpeta, ficheros sueltos: `~/Firmados` · `<nombre>-firmado.pdf`.
  Historia: `3c · Otra carpeta de salida`.
- **La estructura se replica siempre** que el destino no es junto al original: la carpeta que
  entró y sus subcarpetas se recrean dentro del destino (lo que ya hace el backend).
- Si la carpeta elegida está dentro de una que entró, lo que haya en ella se saca de la lista:
  firmar en `Contratos 2026/firmados` no debe meter en la siguiente vuelta los ya firmados.
- No se recuerda para la siguiente Firma masiva. Quien firma siempre en otra carpeta lo pone en
  Preferencias una vez; recordar la última sería un tercer sitio donde vive el destino.

### E5. Subcarpetas y documentos que se desmarcan

- La recursión sigue siendo la de omisión, sin interruptor: soltar una carpeta es pedirla
  entera. Lo que no se quiere **se desmarca**.
- La lista se agrupa por subcarpeta relativa a la que entró (una cabecera por subcarpeta, sin
  árbol). Cada cabecera lleva una casilla de tres estados y cuántos van («4», «0 de 2»); cada
  fila, su casilla.
  Historia: `3b · Una subcarpeta fuera`.
- Ficheros sueltos: sin grupos, una lista plana. Historia: `3d · Ficheros sueltos`.
- Lo que no se puede firmar (contraseña, certificado por su autor, ilegible) queda al final de su
  grupo, atenuado y sin tachar, con la casilla desactivada y el motivo en el estado («Tiene contraseña»).
- **Lo que no es PDF no aparece.** Es una herramienta de firmar PDF: nadie espera que un `.docx`
  se firme, y contarlo es ruido.
- «Ya firmado» sigue como marca de la fila, sin caja de aviso.
- La cabecera de la lista dice «Contratos 2026 · 10», con los marcados, y «Añadir…».

### E6. Nombres en pantalla

- La acción principal dice **«Firmar 10 documentos»**, con los marcados; con cero, se desactiva.
- La pestaña dice **«10 documentos»** y el menú del botón partido, **«Firmar varios
  documentos»**, en lugar de «Firma masiva». El término del glosario no cambia.
- Las páginas: **«En la primera | En la última | En todas»**, que responde a «¿en qué páginas?»
  como se diría.

### E7. Firmando

- Sin cambios de fondo: barra «Firmando K de N» con el documento en curso y «Detener» encima de
  la lista, ya a todo el ancho. Las casillas desaparecen.

### E8. Resultado

- Panel: «X de N firmados», «Y sin firmar» si hay, y las salidas **«Abrir la carpeta»**,
  **«Reintentar el que falta» / «Reintentar los que faltan»** (por plural de i18n, sin número;
  solo si falta alguno) y «Firmar otros documentos».
- Reintentar deja la misma lista con **solo los sin firmar marcados** y vuelve a revisar: la
  configuración, la colocación y el destino se conservan. Esto también vale tras «Detener», así
  que «no se retoma» deja de ser cierto en la ficha.
- Los que fallan van primeros en su grupo, con «Sin firmar» y el motivo bajo el nombre;
  desaparece «Solo con problemas».

## Qué toca

- **Interfaz**: `MassSigningCenter` (vista partida, grupos, casillas), `PlacementBlock` y un
  el eco unificado en `placement/` (hoy `pageWords.ts`, con las cadenas a mano: al
  implementarlo van por i18n, con plural y particularidades de cada idioma, y salen del catálogo
  `lastHint`, `resolved` y `resolvedInTemplate`), `usePlacement` («Ponerla aquí» en la última escribe `-1`), `PanelFooter` (texto del botón), `MassSigningResult` (reintentar),
  `DropZone` y un velo de arrastre nuevo en `documents/`.
- **Puerto `MassSigningBackend`**: `chooseDestination()` para esta Firma masiva; `sign` recibe
  los ids marcados; `addDropped` y los diálogos, sin cambios. El diálogo de abrir, con selección
  múltiple.
- **Backend**: la Firma masiva admite un destino propio y una lista de excluidos, y deja de
  contar los que no son PDF; ya replica la estructura y crea las subcarpetas.
- **Documentos a actualizar al implementar**: la ficha `docs/design/firma-masiva.md`
  (estructura, estados y decisiones), la enmienda del ADR-0011 (el «Cambiar» de la Firma masiva
  abre el selector de carpeta), y en `CONTEXT.md` «Carpeta de destino» (también la elegida para
  una Firma masiva).

## Descartado

- **Interruptor «Incluir subcarpetas»**: añade una decisión previa a ver qué hay; desmarcar el
  grupo hace lo mismo después de verlo.
- **Árbol plegable de carpetas**: con dos niveles basta una cabecera por ruta relativa.
- **Crear por omisión una carpeta hermana «Contratos 2026 (firmados)»**: rompe «la carpeta de
  destino no se crea» y no se puede bajo el portal, que solo concede la carpeta elegida.
- **«En la primera | En la última | En todas» solo para varios documentos**: quita la ayuda,
  pero obliga a mantener un juego de modos aparte del de toda la aplicación.
- **Quitar el sufijo `-firmado` cuando el destino es otra carpeta**: un firmado que luego se
  mueve debe seguir diciéndolo.
