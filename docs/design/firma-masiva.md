# Firma masiva

Firma varios PDF de una vez, con una sola configuración y un solo PIN. Es una
pestaña de la ventana principal, de una sola vista: la lista de documentos a la
izquierda y, a la derecha, el documento de la fila elegida, donde se coloca el
recuadro para todos. En pantalla se dice «Firmar varios documentos»; «Firma
masiva» es el término del glosario y de los identificadores.

Prototipo validado: historias «Prototipo/Firma masiva/Propuesta de usabilidad»,
con su estudio al lado, en la rama `prototype/firma-masiva-usabilidad`. Las
historias definitivas son las del componente.

## Casos de uso que la usan

- Firmar varios documentos desde el escritorio: de arrastrar ficheros o una
  carpeta hasta el resultado por documento.

## Estructura

- **Entrada**:
  - La zona de soltar de la ventana vacía y del visor vacío dice «Arrastra aquí
    un PDF o una carpeta» y lleva «Abrir PDF…» y «Abrir carpeta…».
  - El diálogo de «Abrir PDF…» admite selección múltiple: un PDF abre su
    pestaña; varios abren la Firma masiva, con la misma regla que soltar.
  - El menú del botón partido de abrir lleva «Firmar varios documentos» y
    «Abrir carpeta…».
  - **Velo de arrastre**: al arrastrar sobre la ventana, antes de soltar,
    aparece «Suelta para firmar varios documentos» (varios ficheros o una
    carpeta) o «Suelta para abrir el documento» (un solo PDF). Se quita al
    salir o al soltar.
  - Soltar con la Firma masiva abierta añade a su lista.
- **Pestaña** «N documentos», con los marcados, junto a las de los documentos
  abiertos. Hay una como mucho.
- **Centro, revisando**: lista de ancho fijo a la izquierda y visor a la
  derecha, sin pestañas ni desplegable.
  - La fila elegida es la plantilla; al entrar se elige la primera admitida y
    ↑ y ↓ cambian de fila. Mover el recuadro lo mueve para todos.
  - La cabecera de la lista dice la carpeta y cuántos van marcados («Contratos
    2026 · 10»), con «Añadir…» al lado.
  - La lista se agrupa por subcarpeta relativa a la carpeta que entró, una
    cabecera por ruta, sin árbol. Cada cabecera lleva su casilla, a medias si
    solo van algunos, y cuántos van («4», «0 de 2»). Sin carpeta que agrupar,
    la lista es plana.
  - Cada documento lleva su casilla. No hay columnas «Carpeta» ni «Págs.».
- **Centro, firmando y resultado**: la lista ocupa todo el centro y el visor no
  se monta.
- **Panel**: el [panel de firma](panel-de-firma.md) con tres cambios:
  - «Guardar en» lleva «Cambiar», que abre el selector de carpeta (el del
    portal en el flatpak) y vale solo para esta firma (ADR-0011). Sin cambiar,
    manda la preferencia.
  - «Guardar en» enseña el destino con marcadores, sin frases: «Junto a cada
    original» · `<nombre>-firmado.pdf`; o la carpeta · `<carpeta>/<nombre>-firmado.pdf`
    si entró una carpeta, o · `<nombre>-firmado.pdf` si entraron ficheros
    sueltos. Fuera de «junto al original», la estructura de lo que entró se
    reproduce siempre en el destino.
  - La acción principal dice «Firmar N documentos», con los marcados, y se
    desactiva con ninguno.

## Estados

### Revisar, antes del PIN

Cada fila lleva su estado en una palabra, sin cajas de aviso:

- Sin etiqueta: lista para firmar.
- «Ya firmado»: trae firmas previas; se cofirma.
- «Solo tiene *n* páginas»: las páginas de «Varias» no se resuelven en ese
  documento; se firmará sin firma visible. Solo se marca mientras el campo no
  tiene error. El visor no dibuja el recuadro si en el documento a la vista no
  cabe.
- Un PDF con contraseña, o rechazado por otra causa (certificado por su autor,
  ilegible), sigue en la lista, al final de su grupo: atenuado, sin tachar, con
  la casilla desactivada y desmarcada, y el motivo («Tiene contraseña»).
- Lo que no es PDF no aparece ni se cuenta.
- Si la carpeta de salida elegida está dentro de una carpeta que entró, sus
  documentos salen de la lista.

### Páginas de la firma visible

Los modos son «Una página | Varias | Todas», los de toda la aplicación, con uno
o con varios documentos. No hay ayuda fija bajo el campo de «Varias». Hay un
solo eco, el mismo para uno que para varios:

- **En palabras**, si cada entrada es una de estas formas, que se dicen igual
  en todos los idiomas: página, rango, la última, las N últimas, de la página N
  a la última. Una sola se dice entera («La última página»); varias, en lista
  («Las páginas 1, 3 a 5 y la última»).
- **Si no, en números del documento a la vista**, delante: «En este documento,
  la página 3». Con varios documentos, «este» es el de la fila elegida; si en
  él no se resuelve, no hay eco y lo dice su fila.
- Un error del campo se dice en línea, nombrando la entrada.
- Con varios documentos, el campo se valida contra el más largo de los
  admitidos, no contra la plantilla: escribir `2` con un anexo de una página a
  la vista no es un error.
- «Ponerla aquí» en la última página escribe `-1`.

### Firmando

La lista avanza fila a fila («Firmando…», «Firmado», «En espera») bajo
«Firmando K de N» y el nombre del documento en curso. Las casillas desaparecen.
Un solo PIN para toda la lista. Bajo la barra, «Detener»: el documento en curso
termina y los demás quedan sin firmar.

Cerrar la pestaña o la ventana pregunta si se detiene la firma; al aceptar, se
detiene y se cierra cuando acaba el documento en curso.

### Resultado

- **Panel**: «X de N firmados», «Y sin firmar» si hay alguno, «Abrir la
  carpeta» como salida principal, «Reintentar el que falta» o «Reintentar los
  que faltan» (sin número, solo si falta alguno) y «Firmar otros documentos».
- **Lista**: los que fallan van primeros en su grupo, con «Sin firmar» y el
  motivo bajo el nombre (situaciones del ADR-0009). No hay filtro.
- **Reintentar** deja la misma lista a revisar con solo los sin firmar
  marcados, y la configuración, la colocación y la carpeta de salida
  conservadas. Vale también tras «Detener»: lo detenido se retoma.
- «Firmar otros documentos» vacía la lista y vuelve a revisar en la misma
  pestaña, con la configuración conservada.

## Componentes y tokens

`MainWindow`, `DocumentTabs`, `DocumentViewer`, `SigningPanel`, `ProgressBar`,
`Button` (`ghost` para las acciones de texto de la franja; `sm` es el de
icono) e `Icon`. Texto con `.rf-body` y `.rf-caption`; atenuado con
`--rf-text-muted`; bordes con `--rf-border-subtle`; franja sobre
`--rf-surface`.

## Decisiones

- **Una sola vista**: lista y visor a la vez. Con pestañas, para ver dónde cae
  el recuadro había que dejar de ver la lista, y el desplegable de la plantilla
  repetía la lista.
- **La fila elegida es la plantilla**, como desviación de AutoFirma, que usa el
  primer documento: si es un anexo de una página, no se ve cómo cae el recuadro
  en los demás.
- **Las subcarpetas son grupos que se desmarcan.** Qué documentos van marcados
  lo guarda el backend; la interfaz no lleva su propio conjunto.
- **La carpeta de salida se elige al lado del botón de firmar y vale solo para
  esa firma**, por lo mismo que el «Cambiar» de un documento suelto (ADR-0011).
  No se recuerda ni se crea una carpeta hermana por omisión.
- **Se descartó un juego de modos de páginas propio** («Primera | Última |
  Todas»): obligaba a mantener una lógica aparte.
- **Se descartó una tira de miniaturas como eco de las páginas**: posible
  complemento futuro.
- **Se descartó la plantilla como protagonista** (el visor del primer PDF en el
  centro y la lista a demanda): esconde los estados por documento justo
  mientras se firma y al acabar; por eso, firmando y en el resultado, el visor
  no se monta.
- **Se descartó un asistente con velo por pasos**: esconde el visor donde el
  ADR-0006 coloca el recuadro, y la ventana principal no tiene asistentes.
- **«Solo tiene *n* páginas» antes del PIN**, no solo al final: el número de
  páginas se conoce antes de firmar.
- **«Detener» y reintentar**, como desviación de AutoFirma, que no deja parar
  un lote.
- **Mínimo texto.** El estado va en la fila; nada de cajas de aviso ni frases
  que expliquen la pantalla.
- **Páginas desde el final** en «Varias» (`-1` es la última): el recuadro cae
  en la última página de cada documento, sea cual sea su longitud.
