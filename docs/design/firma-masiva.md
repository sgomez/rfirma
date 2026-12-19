# Firma masiva

Firma varios PDF de una vez, con una sola configuración y un solo PIN. Es una
pestaña de la ventana principal: la lista de documentos ocupa el sitio del
visor y el panel de firma es el de siempre.

Prototipo validado: `rfirma-app/src/prototype/FirmaMasiva.prototype.stories.tsx`,
en «Prototipo/Firma masiva», variante B, en la rama `prototype/firma-masiva`.
Las historias y las claves de i18n definitivas se escriben al implementarla.

## Casos de uso que la usan

- Firmar varios documentos desde el escritorio: de elegir ficheros o una
  carpeta hasta el resultado por documento.

## Estructura

- **Entrada**: «Firma masiva» en la flecha del botón partido de abrir, con
  «Ficheros…» y «Carpeta…», los dos gestos del portal. Soltar varios ficheros
  o una carpeta en la ventana también la abre; soltar un solo PDF abre su
  pestaña, como siempre.
- **Pestaña** «Firma masiva · N» en la tira de pestañas, junto a las de los
  documentos abiertos. Hay una como mucho: entrar otra vez, o soltar, añade a
  su lista mientras se revisa.
- **Centro**, con dos pestañas subrayadas (`Tabs`, variante `underline`):
  - **Documentos (N)**: una tabla con documento, carpeta relativa, páginas y
    estado. «Añadir…» a la derecha de la franja.
  - **Plantilla**: el visor con un documento del lote para colocar el recuadro.
    Un desplegable (`Select`) elige cuál se ve; por omisión, el primero. El
    recuadro es el mismo para todos: cambiar de documento solo cambia lo que se
    ve.
- **Panel**: el [panel de firma](panel-de-firma.md) sin cambios: certificado,
  firma visible, modelo y «Guardar en», que dice «Junto a cada original ·
  `<nombre>`-firmado.pdf» o la carpeta elegida. La acción principal es
  «Firmar».

## Estados

### Revisar, antes del PIN

Cada fila lleva su estado en una palabra, sin cajas de aviso:

- «Lista».
- «Ya firmado»: trae firmas previas; se firma igual.
- «Solo tiene *n* páginas»: las páginas de «Varias» no se resuelven en este
  documento; se firmará sin firma visible. Con «Plantilla» en ese documento, la
  misma etiqueta junto al desplegable.
- Al final de la tabla, tachado y atenuado, lo que queda fuera con su motivo
  («Fuera: con contraseña»), y una línea: «N ficheros saltados: no son PDF».

### Firmando

La tabla avanza fila a fila («Firmando…», «Firmado», «En espera») bajo una
barra de progreso con «Firmando K de N» y el nombre del documento en curso. Sin
diálogo ni velo. Bajo la barra, «Detener»: el documento en curso termina y los
demás quedan sin firmar.

Cerrar la pestaña o la ventana pregunta «Hay una firma masiva en curso.
¿Detenerla y cerrar?»; al aceptar, se detiene y se cierra cuando acaba el
documento en curso. Historia: `B5CerrarFirmando`.

### Resultado

- **Panel**: tres líneas, «X de N firmados», «Y sin firmar» y «Z sin firma
  visible», y las salidas «Abrir la carpeta» y «Firmar otros documentos».
- **Tabla**: el estado final de cada fila, con el motivo bajo el nombre del que
  falla (situaciones del ADR-0009) o se queda sin firma visible. «Solo con
  problemas» filtra la tabla.
- **Detenida**: lo que no llegó a firmarse sale como «Sin firmar · detenida».
  No se retoma. Historia: `B4ListaDetenida`.
- «Firmar otros documentos» vacía la lista y vuelve a revisar en la misma
  pestaña, con la configuración de firma conservada.

## Componentes y tokens

`MainWindow`, `DocumentTabs`, `Tabs` (`underline`), `Select`, `DocumentViewer`,
`SigningPanel`, `ProgressBar`, `Button` (`ghost` para las acciones de texto de
la franja; `sm` es el de icono) e `Icon`. Texto con `.rf-body` y `.rf-caption`;
atenuado con `--rf-text-muted`; bordes con `--rf-border-subtle`; franja sobre
`--rf-surface`.

## Decisiones

- **La lista en el centro, no el visor.** Con decenas de documentos y un
  resultado por fila, la lista es lo que informa; el visor solo hace falta
  para colocar el recuadro, y vive en su pestaña.
- **Se descartó la plantilla como protagonista** (el visor del primer PDF en el
  centro y la lista a demanda): esconde los estados por documento justo
  mientras se firma y al acabar.
- **Se descartó un asistente con velo por pasos**: esconde el visor donde el
  ADR-0006 coloca el recuadro, y la ventana principal no tiene asistentes.
- **Desplegable de la plantilla en lugar de «el primero»**, como desviación de
  AutoFirma: si el primero es un anexo de una página, no se ve cómo cae el
  recuadro en los demás.
- **«Solo tiene *n* páginas» antes del PIN**, no solo al final: el número de
  páginas se conoce antes de firmar.
- **«Detener»**, como desviación de AutoFirma, que no deja parar un lote.
- **Mínimo texto.** El estado va en la fila; nada de cajas de aviso ni frases
  que expliquen la pantalla.
- **Páginas desde el final** en «Varias» («-1 es la última»): el recuadro cae
  en la última página de cada documento, sea cual sea su longitud.
