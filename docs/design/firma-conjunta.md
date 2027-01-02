# Firma conjunta

Varias personas firman el mismo PDF, cada una desde su rFirma: quien lo organiza,
haya firmado o no, crea un enlace y lo manda; las demás lo pegan y firman. Cada documento
compartido es una pestaña de la ventana principal.

En pantalla se dice «firma conjunta», «enlace» y «compartir». «Ronda» es el
término del glosario y el de los identificadores: no se le enseña a nadie.

Los textos, las medidas y cada estado están en las historias: las de «Iniciar»,
«Te llega un enlace», «Lo compartes tú» y «Encuentras las que tienes en marcha», en «Pantallas / Firma / Firma conjunta»; las que faltan por implementar, en
«Prototipos / Firma conjunta», en la rama `prototype/ronda-de-firmas`.

## Casos de uso que la usan

- Pedir a otras personas que firmen un PDF, lo hayas firmado o no.
- Firmar un PDF que te mandan con un enlace.
- Seguir un documento compartido y guardar el PDF con todas las firmas.

## Estructura

### La pestaña de un documento compartido

- **Izquierda, cómo va**: «N de M firmas», hasta cuándo se puede firmar y las
  personas, cada una con «Firmado, 10:32», «Firmando…» o «Sin firmar». La tuya
  lleva «(tú)». La espera y el turno de otra persona también salen aquí. Mientras
  se espera a los demás, una franja sobre las personas dice de cuándo es lo que se
  ve, con «Actualizar».
- **Centro, el documento**, en el [visor](visor-de-documento.md) de siempre.
- **Derecha, tu firma**: el [panel de firma](panel-de-firma.md) de siempre, sin
  «Guardar en», porque la firma no se guarda en el equipo. Si faltan varias
  personas, encima va «¿Quién eres?», y hasta contestarlo no hay nada más. Al
  firmar pasa a «Firmado a las…» con las firmas del documento.

Solo quien comparte tiene, a la izquierda, «Copiar mensaje con el enlace» y
«Enviar por correo» al pie, y «Dejar de compartir…» en el menú ···.

Quien organiza sin firmar no sale entre las personas y no tiene ni «¿Quién
eres?» ni panel de firma: a la derecha van las firmas del documento o «Sin
firmas».

### Dónde se encuentran

- **El botón «Abrir PDF…» pasa a llamarse «Abrir».** El clic sigue abriendo un
  PDF. Su menú lleva «PDF…», «Carpeta…» y «Enlace…»; después, «Firmas
  conjuntas», y después, los recientes.
- **Sin nada abierto**, la misma lista de firmas conjuntas está en el centro,
  con la bienvenida —encima de los recientes— o sin ella, y la zona de soltar
  añade «Abrir enlace…».
- **Cada fila** lleva el nombre del documento y cómo va. Primero, las que
  esperan tu firma. Un punto marca lo que ha cambiado desde que la abriste.
- **Sin firmas conjuntas, el apartado no existe.** «Vaciar la lista» solo vacía
  los recientes.
- **En Linux**, el botón y su menú son los de la barra de título GTK
  ([cabecera](cabecera.md)): mismas entradas, mismo orden y mismos estados.

### Preferencias

Sección «Firma conjunta», con la marca «Experimental»: la cuenta de Google y,
plegado, «Usar mi propio cliente de Google». Sin llavero, avisa de que la sesión
se cerrará al salir. Poner, cambiar o quitar el cliente pide confirmación si hay
firmas conjuntas propias sin dejar de compartir, porque con otro cliente no se
pueden dejar de compartir, o si hay sesión iniciada, porque la cierra.

## Estados

### Iniciar

Historias: «1 · Iniciar una firma conjunta».

1. **Abres el PDF.** Si también tienes que firmarlo, fírmalo antes, como
   cualquier otro.
2. **«Iniciar firma conjunta…»** es el último botón del panel derecho: debajo de
   «Firmar», tras firmar y al reabrir otro día. No necesita certificado; en un
   PDF que ya trae firmas sale cuando termina la primera búsqueda de
   certificados. No está si el PDF no se puede compartir ni en la
   [Firma en lote](firma-en-lote.md). Se desactiva mientras se firma y si el PDF no
   cabe en una firma conjunta: entonces debajo se lee lo que ocupa, redondeado
   hacia arriba a la décima de MB, y el máximo, como descripción del botón.
3. **«¿Quién más firma?»** ocupa la columna izquierda, con la marca
   «Experimental»: tú, ya firmado, y un campo por persona. Sin haber firmado se
   titula «¿Quién firma?», y en vez de tu fila dice «Tú no firmas. Si también
   tienes que firmar, hazlo antes de crear el enlace.» Siempre queda un campo
   vacío al final; pegar varios nombres los reparte. Los repetidos valen. Caben
   diez personas, contándote si firmas. Basta con una. A la derecha van las
   firmas del documento o «Sin firmas», y el documento no enseña ningún recuadro
   de firma. Al pie, que se guarda cifrado en tu Google Drive y que quien tenga el
   enlace podrá leerlo y firmarlo.
4. **«Crear enlace»** abre Google en el navegador, solo la primera vez, y crea el
   enlace con una barra de progreso.
5. **«Enlace creado»**, en un diálogo: hasta cuándo pueden firmar, «Copiar
   mensaje» y «Enviar por correo». Al cerrarlo, los dos siguen a la izquierda.

Sin conexión se reintenta sin perder los nombres; si la cuenta no deja compartir
enlaces, se ofrece usar otra.

### Recibir y firmar

Historias: «2 · Te llega un enlace».

1. **«Enlace…»** abre un diálogo donde se pega el mensaje entero. En cuanto
   reconoce el enlace, abre el documento, sin botón de aceptar. Si no lo hay,
   está cortado, no funciona, no hay conexión o la firma conjunta se creó con un
   rFirma más nuevo —«Necesitas una versión más nueva de rFirma», sin
   «Reintentar»—, lo dice ahí.
2. **«¿Quién eres?»**, a la derecha, es un desplegable como el del certificado,
   con «Elige tu nombre» y quienes faltan por firmar y no están firmando. Al
   elegir, el certificado, la firma visible y «Firmar» aparecen debajo, el foco
   sigue en el desplegable y ahí mismo se cambia, salvo mientras firmas. Se
   recuerda para la próxima vez. No se pregunta si solo falta una persona ni si
   el certificado elegido ya ha firmado.
3. **«Firmar»** muestra a la izquierda «Preparando la firma…», que se puede cancelar,
   «Firmando…» y «Enviando la firma…». El PIN se pide al tener el turno.
4. **«Firmado a las…»**. Con un certificado que ya ha firmado, el documento se
   abre directamente así.

| Tropiezo | Qué se ve |
| --- | --- |
| Otra persona está firmando | Quién, a la izquierda, y «Firmar» desactivado; al acabar, «Ya puedes firmar» |
| Ya no se sabe quién eres | Otra vez «¿Quién eres?» |
| Tu firma no cuenta | «Tienes que volver a firmar» y por qué, arriba del panel, sobre «¿Quién eres?» |
| Sin conexión antes de firmar | «No se ha firmado», y se vuelve a pulsar «Firmar» |
| Sin conexión al enviar | «No sabemos si tu firma ha llegado», con «Comprobar» |
| Caducado, o han dejado de compartirlo | «Ya no se puede firmar. Pide un enlace nuevo.» |

### Seguir y terminar

Historias: «3 · Lo compartes tú».

- **La franja «Actualizado a las 11:04»**, la misma para quien comparte y para
  quien participa. «Actualizar» consulta en ese momento y, mientras tanto, dice
  «Actualizando…». Si falla, dice por qué y deja la hora anterior. Si la hora no
  es de hoy, lleva la fecha. rFirma también consulta sola cada cierto tiempo y al
  volver a la ventana: entonces solo cambia la hora, sin decir nada más. No sale
  mientras firmas o firma otra persona, ni si no se sabe si tu firma ha llegado
  —ahí está «Comprobar»—, ni cuando ya no queda nada que esperar.
- **«Firmado por todos»**: cualquiera que lo tenga abierto ve «Guardar PDF
  firmado…» en el panel derecho y, al guardarlo, «Abrir el PDF».
- **«Dejar de compartir…»** pide confirmación y dice qué se pierde: las firmas de
  los demás o, si ya han firmado todos, el PDF de quien no lo haya guardado.
- **Caducado**: desaparecen el mensaje y el correo; queda «Dejar de compartir…».
- **Organizando sin firmar** («Sin firmar tú», en las mismas historias): empieza
  en «0 de N firmas» y lo tiene igual al reabrirla, al pegar su propio mensaje o
  si solo falta una persona. Copiar el mensaje es el botón principal mientras
  nadie ha firmado, al caducar no dice «Pide un enlace nuevo» y su fila dice
  «Falta una firma» o «Faltan N firmas».

### Volver a encontrarlas

Historias: «5 · Encuentras las que tienes en marcha».

- **Los estados de la fila**: «Falta tu firma», «Faltan N firmas», «Firmado por
  todos», «Caducado» y «Ya no se comparte». Esta última sale atenuada y no se
  abre, como un reciente que no se encuentra.
- **Una creada con un rFirma más nuevo** sigue en la lista y se puede pulsar: al
  abrirla, el aviso flotante pide actualizar, sin «Reintentar».
- **«Quitar de la lista»**, una × al pasar el ratón o llegar con el teclado, en
  las que comparte otra persona. Cierra su pestaña si está abierta; para
  recuperarla se pega otra vez el mensaje. Las tuyas solo la llevan cuando ya no
  se comparten; hasta entonces, salen con «Dejar de compartir…».
- **Cerrar la pestaña no deja de compartir**: la fila sigue en la lista.
- **Si alguien firma algo que compartes y no lo tienes delante**, sale un aviso
  abajo, «Luis Peña ha firmado Contrato de arrendamiento.pdf», con «Ver».
- **Cuando han firmado todos**, lo recibe quien la tenga en la lista, la comparta
  o no, si no la tiene delante: «Ya han firmado todos Contrato de
  arrendamiento.pdf. Guarda tu copia.», con «Ver». Sustituye a los avisos de
  quién ha firmado esa misma.
- **Los avisos se retiran** al quitarla de la lista o si ya no se comparte.

## Componentes y tokens

`MainWindow`, `DocumentTabs`, `Welcome`, `DropZone`, `DocumentViewer`,
`SigningPanel`, `Combobox`, `SignaturesPanel`, `SignatureCards`, `Dialog`, `Admonition`,
`Menu`, `ProgressBar`, `Badge`, `Button` e `Icon`. La columna izquierda es la de
la [Firma en lote](firma-en-lote.md). Texto con `.rf-title`, `.rf-body`,
`.rf-label` y `.rf-caption`; atenuado con `--rf-text-muted`; el punto, con
`--rf-primary`.

## Decisiones

- **Se puede compartir sin haber firmado**, porque quien reúne las firmas no
  siempre firma. «Firmar» sigue siendo el único botón principal. Quien organiza y
  también firma, firma antes.
- **La izquierda es para el estado y la derecha para firmar**, como en la Firma en
  lote. Se descartaron el asistente por pasos y una sección propia con los
  documentos y las personas a la vez, porque no se sabía qué lista mandaba.
- **Quién eres lo dices tú, no tu certificado**: quien organiza escribe un correo,
  un mote o un nombre a medias. El certificado solo reconoce a quien ya ha
  firmado.
- **«¿Quién eres?», a la derecha y antes que nada**, porque ahí está «Firmar». Se
  descartaron un texto junto a «Firmar», que no aclaraba cómo elegirse; «Soy yo»
  en cada fila, un bloque sobre la lista y las opciones bajo el certificado, que
  seguían apoyándose en él; y el desplegable en la columna izquierda, que obliga
  a mirar a los dos lados.
- **Los nombres repetidos no son un error**: «¿Quién eres?» lo resuelve.
- **«Actualizar», en una franja bajo «N de M firmas»**, junto a la hora. Se
  descartaron un tercer botón al pie, que competía con mandar el mensaje, y una
  entrada en el menú ···, que escondía la hora y obligaba a darle un menú a quien
  participa. No dice «Comprobar» porque ya hay uno así para la firma que no se
  sabe si ha llegado.
- **La espera, en la columna y no en un diálogo**: el documento sigue a la vista.
- **Lista propia, fuera de los recientes.** Olvidar un PDF que ya está en el
  disco no es lo mismo que olvidar uno que espera firmas.
- **«Recordar mi actividad» no las afecta**: apagado, siguen en la lista. Sin ella
  no habría forma de seguirlas ni de dejar de compartirlas.
- **«Abrir» en vez de «Abrir PDF…»**, porque también abre carpetas, enlaces y
  firmas conjuntas.
- **Nada nuevo a la derecha de la cabecera.** Se descartó un botón «Firmas
  conjuntas» junto al ☰ por la guía de GNOME, y una pestaña «Inicio» fija, que
  cambiaba la aplicación a quien no usa la firma conjunta.
- **La ventana al estilo de VS Code** queda aparte, en el
  [#2415](https://github.com/sgomez/rfirma/issues/2415).
