# Firma en lote

Firma varios PDF de una vez, con una sola configuración y un solo PIN. Es una
pestaña de la ventana principal, con una sola vista: la lista de documentos a
la izquierda y el documento de la fila elegida a la derecha, donde se coloca el
recuadro. El panel de firma es el de siempre.

En pantalla, el gesto y la pestaña dicen «Firmar varios documentos» y «N
documentos»; «Firma en lote» es el término del glosario, el de los avisos y el
de los nombres accesibles. En los identificadores es `mass_signing`.

Las historias están en las del componente de la Firma en lote, no en un
prototipo: son las que cubre la prueba que pinta todas con axe. Las claves de
i18n, en `rfirma-app/src/`.

## Casos de uso que la usan

- Firmar varios documentos desde el escritorio: de arrastrar una carpeta o
  elegir ficheros hasta el resultado por documento, y de ahí a reintentar los
  que faltan.

## Estructura

- **Entrada**:
  - La ventana vacía dice «Arrastra aquí un PDF o una carpeta» y lleva «Abrir
    PDF…», «Abrir carpeta…» y «Abrir enlace…». El visor vacío dice lo mismo.
  - El diálogo de «Abrir PDF…» admite selección múltiple: un PDF abre su
    pestaña; varios abren la Firma en lote, igual que al soltarlos. El menú del
    botón partido ofrece «PDF…» y «Carpeta…».
  - Al arrastrar, un velo dice qué pasará al soltar: «Suelta para firmar varios
    documentos» (varios ficheros o una carpeta) o «Suelta para abrir el
    documento» (un solo PDF). Se quita al salir o al soltar.
  - Soltar con la Firma en lote abierta añade a su lista.
- **Pestaña** «N documentos», con los marcados, junto a las de los documentos
  abiertos. Hay una como mucho.
- **Centro**, sin pestañas internas: la lista, de ancho fijo, y el visor.
  - **Cabecera de la lista**: la carpeta y cuántos van marcados («Contratos
    2026 · 10») y «Añadir…» al lado.
  - **Lista**: un árbol de las subcarpetas de la carpeta que entró, plegables,
    con las subcarpetas antes que los documentos; si entró más de una carpeta,
    cada una es el primer nivel. Cada carpeta lleva una
    casilla de tres estados, que vale para todo lo que tiene dentro, y cuántos
    van («4», «0 de 2»); cada fila, la suya, y la barra espaciadora la marca.
    Con ficheros sueltos, la lista es plana.
  - **Visor**: el documento de la fila elegida, que es la plantilla. Al entrar
    se elige la primera admitida; ↑ y ↓ recorren las filas. Mover el recuadro
    lo mueve para todos, porque la colocación es una sola. Si en ese documento
    no cabe, no se dibuja.
  - Firmando y en el resultado la lista ocupa todo el centro y el visor no se
    monta.
- **Panel**: el [panel de firma](panel-de-firma.md) con el texto del botón
  propio: «Firmar N documentos», con los marcados, desactivado con cero.
  - **Páginas**: los modos de siempre, «Una página | Varias | Todas», y un solo
    eco bajo «Varias», el mismo que con un documento. Sin frases de ayuda
    fijas. «Ponerla aquí» en la última página escribe `-1`.
  - **«Guardar en»** con «Cambiar», que abre el selector de carpeta del sistema
    (el del portal en el flatpak). Enseña el destino con marcadores, sin
    frases: «Junto a cada original» · `<nombre>-firmado.pdf`; la carpeta ·
    `<carpeta>/<nombre>-firmado.pdf` si entró una carpeta; o la carpeta ·
    `<nombre>-firmado.pdf` si entraron ficheros sueltos.

## Estados

### Revisar, antes del PIN

Cada fila lleva su estado en un icono, con la palabra por nombre y en el
tooltip, sin cajas de aviso; la columna es estrecha y el nombre se queda el
ancho:

- Sin marca: lista para firmar.
- «Ya firmado»: trae firmas previas sin problemas; se cofirma.
- «Solo tiene *n* páginas»: las páginas de «Varias» no se resuelven en ese
  documento; se firmará sin firma visible. Solo aparece mientras el campo no
  tiene error, para no confundir una errata con un problema del documento.
- Con contraseña, con certificado por su autor, con firmas previas con problemas
  o ilegible: al final de su grupo, atenuado y sin tachar, con la casilla
  desactivada y el motivo («Tiene contraseña», «Tiene firmas con problemas»).
  Nunca va marcado. Tiene firmas con problemas lo que al firmarlo suelto
  pregunta «¿Firmar de todos modos?».
- Lo que no es PDF no aparece ni se cuenta.

**Qué entra**: la lista del backend guarda qué documentos van marcados, y la
firma firma los marcados. La casilla de una cabecera marca o desmarca su grupo.
Si la carpeta de salida elegida está dentro de una carpeta que entró, lo que
haya en ella sale de la lista.

**Campo de páginas con varios documentos**: se valida contra el documento
admitido más largo, no contra la plantilla. Escribir `2` con un anexo de una
página a la vista no es un error.

**Eco de «Varias»**:

- En palabras, si cada entrada es una de las formas que se dicen igual en todos
  los idiomas: página, rango, la última, las N últimas, de la página N a la
  última. Una entrada sola se dice entera («La última página»); varias, en
  lista («Las páginas 1, 3 a 5 y la última»).
- Si no, en números del documento delante («En este documento, la página 3»).
  Con varios documentos, «este» es el de la fila elegida; si en él no se
  resuelve, no hay eco y lo dice su fila.
- El error sigue en línea y nombra la entrada.

### Firmando

La lista ocupa el centro y avanza fila a fila («Firmando…», «Firmado», «En
espera») bajo una barra de progreso con «Firmando K de N» y el nombre del
documento en curso. Las casillas desaparecen. Sin diálogo ni velo. Bajo la
barra, «Detener»: el documento en curso termina y los demás quedan sin firmar.

Cerrar la pestaña o la ventana pregunta si se detiene la firma en curso; al
aceptar, se detiene y se cierra cuando acaba el documento en curso.

### Resultado

- **Panel**: «X de N firmados», «Y sin firmar» si hay alguno, «Abrir la
  carpeta», «Reintentar el que falta» o «Reintentar los que faltan» (según
  cuántos sean, sin número y solo si falta alguno) y «Firmar otros documentos».
- **Lista**: el estado final de cada fila, con los que fallan primero en su
  grupo, «Sin firmar» y el motivo bajo el nombre (situaciones del ADR-0009).
- **Reintentar**: devuelve la misma lista a revisar con solo los sin firmar
  marcados, y conserva configuración, colocación y carpeta de salida. Vale
  también tras «Detener».
- **Detenida**: lo que no llegó a firmarse sale como «Sin firmar · detenida», y
  se reintenta igual.
- «Firmar otros documentos» vacía la lista y vuelve a revisar en la misma
  pestaña, con la configuración de firma conservada.

## Componentes y tokens

`MainWindow`, `DocumentTabs`, `DocumentViewer`, `SigningPanel`, `ProgressBar`,
`Button` (`ghost` para las acciones de texto de la cabecera; `sm` es el de
icono), `Checkbox` e `Icon`. Texto con `.rf-body` y `.rf-caption`; atenuado con
`--rf-text-muted`; bordes con `--rf-border-subtle`; cabecera sobre
`--rf-surface`.

## Decisiones

- **Una sola vista, no pestañas «Documentos» y «Plantilla».** Para decidir
  dónde cae el recuadro hace falta ver a la vez la lista y el documento. La
  lista no se esconde nunca; el visor desaparece mientras se firma y en el
  resultado, donde no aporta nada.
- **La fila elegida es la plantilla**, sin desplegable que repita la lista.
  Sigue la desviación de AutoFirma: si el primero es un anexo de una página, se
  ve cómo cae el recuadro en los demás.
- **Subcarpetas como ramas que se desmarcan**, sin interruptor de recursión:
  soltar una carpeta es pedirla entera, y lo que no se quiere se desmarca. Se
  descartó una cabecera por ruta: con subcarpetas anidadas, la hija salía como
  grupo suelto, separada de su madre. El árbol es el `Tree` de react-aria, no
  uno propio.
- **Se quitaron las columnas «Carpeta» y «Págs.»**: la primera repite la ruta
  en cada fila y la segunda solo servía para «Solo tiene *n* páginas», que va
  en la fila.
- **Los mismos modos de páginas que el resto de la aplicación.** Se descartó un
  juego propio («Primera | Última | Todas»): obligaría a mantener otra lógica.
- **Un solo eco en lugar de ayuda fija.** Se descartó «-1 es la última» y «se
  cuentan desde el final»: suplían un eco pobre. Se descartaron los ordinales
  y «penúltima», que no se traducen.
- **Se descartó una tira de miniaturas** como eco de las páginas; queda como
  posible complemento.
- **La carpeta de salida se elige donde se firma y vale solo para esa firma.**
  No toca la preferencia ni se recuerda para la siguiente, por la misma razón
  que el «Cambiar» de un documento suelto (ADR-0011): recordarla sería un
  tercer sitio donde vive el destino. Se descartó crear por omisión una carpeta
  hermana «(firmados)» y quitar el sufijo `-firmado` cuando el destino es otra
  carpeta.
- **Se descartó un asistente con velo por pasos**: esconde el visor donde el
  ADR-0006 coloca el recuadro, y la ventana principal no tiene asistentes.
- **«Solo tiene *n* páginas» antes del PIN**, no solo al final: el número de
  páginas se conoce antes de firmar.
- **Las firmas previas con problemas dejan fuera el documento**, sin pregunta al
  pulsar «Firmar» ni aviso para todo el lote: en lote solo se firma lo que no
  necesita que decida una persona. Se abre suelto y se decide ahí.
- **«Detener»**, como desviación de AutoFirma, que no deja parar un lote.
- **Reintentar los que faltan**, también tras «Detener»: empezar de cero obliga
  a volver a elegir la carpeta y separar a mano lo ya firmado.
- **Los que fallan, primero en su grupo**, en lugar de un conmutador «Solo con
  problemas».
- **«Firmar varios documentos» en pantalla**, y no «Firma masiva», el término
  anterior, que se leía como «una firma enorme».
- **Mínimo texto.** El estado va en la fila; nada de cajas de aviso ni frases
  que expliquen la pantalla.
