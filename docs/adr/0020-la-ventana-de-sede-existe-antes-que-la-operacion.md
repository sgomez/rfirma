# La ventana de sede existe antes que la operación, y solo se enseña cuando hay algo que decir

Un trámite de sede termina avisando a su ventana (`LiveErrand::end` llama a
`SiteWindow::errand_ended`), y la ventana se cierra —y con ella el proceso,
ADR-0024— si sigue oculta. Ese aviso solo funciona si la ventana ya está
registrada en el trámite cuando este termina. Y la ventana solo debe verse si
la persona tiene algo que leer o decidir. Dos reglas lo sostienen, sin que
importe en qué orden lleguen las cosas:

1. **La ventana existe, oculta y registrada en el trámite, y el temporizador
   está armado, antes de que el canal entregue ninguna operación ni acepte
   conexiones.** `site::attend_launch` negocia, enlaza el canal y registra el
   trámite, pero **no dispara** ni la entrega inmediata del servidor intermedio
   ni el bucle de aceptación de WebSocket y `service`: ambos quedan diferidos
   en el canal (`OpenChannel::start` / `OpenChannel::take_delivery`). El
   arranque (`startup::attend_site_launch_with_threshold`) guarda la ventana en
   el trámite (`keep_the_window`), la abre oculta, arma el temporizador cuando
   corresponde y solo entonces arranca el canal. Así `site::attend_launch` sigue
   sin conocer el puerto `SiteWindow`, y ninguna operación ni llegada del
   navegador encuentra la ventana o el temporizador sin preparar.
2. **La ventana solo se enseña cuando el trámite tiene algo que decir a la
   persona.** Por servidor intermedio (llegada inmediata) no se enseña nunca
   «Conectando con la sede»: la operación la enseña si su paso deja algo
   delante —un consentimiento, un rechazo enseñado, la falta de certificados…
   (`errand::attend` → `reveal_an_immediate_arrival`)—, y un fallo al subir la
   respuesta la enseña con el rechazo (`the_site_did_not_get_the_answer`). **Un
   rechazo que el original enseña es algo que decir aunque la sede ya lo
   tenga**: todos los del arranque, y de la operación los del análisis de la
   petición (`Refusal::is_shown_before_it_is_answered`), que el original pasa
   por su diálogo de error. Los que nacen al procesar la operación, como un
   `SAF_06` o un `SAF_12`, el original solo los sube, y aquí igual: el trámite
   termina con la ventana oculta y el proceso acaba sin que llegue a verse. Con
   WebSocket y `service` la espera no cambia: la ventana nace oculta, la enseña
   la llegada del navegador, y el temporizador de respaldo (`WAITING_THRESHOLD`)
   la enseña con «La petición no ha llegado» si el navegador no llega.

Los callejones sin salida del arranque —puertos ocupados, rechazo sin canal,
CA local ausente— son algo que decir, y se enseñan en el acto. La CA local solo
es callejón con WebSocket y `service`, donde el navegador llega por el canal
local que ella cifra: el servidor intermedio no pasa por él, y AutoFirma
tampoco mira su certificado local en ese transporte.

**La ventana ya enseñada vuelve delante si la sede llama otra vez mientras
espera a la persona.** La señal es un mensaje que el canal WebSocket admite, eco
u operación, con otra operación en vuelo, llegue por la misma conexión o por
otra; el eco cuenta porque es lo primero que manda un reintento, y por la misma
conexión nada más llega hasta que se contesta. El canal avisa al recibirlo y no
decide; decide el trámite, que la trae (`SiteWindow::raise`) solo con un
consentimiento, una confirmación o un área por contestar: nunca desde que la
persona consiente, para no quitarle el foco al PIN, ni con un diálogo de guardar
o de abrir delante. Como mucho una vez cada treinta segundos desde la última,
porque hay sedes que relanzan solas. Traerla delante no es enseñarla: no vuelve
a publicar el momento, que borraría lo que la persona ya ha elegido. Lo que
recibe la sede no cambia (ADR-0024). `service` queda fuera, porque su cliente
manda varias peticiones por operación.

## Considered Options

- **Callar el rechazo del arranque que la sede ya ha recibido** (la versión
  anterior de este ADR): servido el rechazo, la ventana oculta se cerraba, y
  solo un fallo al subirlo la enseñaba. Se descarta porque se aparta del
  original, que enseña en su diálogo todo error del arranque, y porque deja a
  la persona sin saber si la aplicación ha fallado, se ha colgado o tiene que
  repetir.

- **Una regla de precedencia de momentos** (la versión anterior de este ADR):
  `attend_launch` disparaba la entrega antes de que el arranque abriera la
  ventana, y la apertura no pisaba un momento «posterior» a «esperando»
  (`Moment::is_posterior_to`). Se descarta porque era un remiendo del orden, no
  su arreglo: salvaba el momento, pero el trámite podía terminar durante la
  entrega sin ventana registrada, nadie la cerraba, y el arranque la enseñaba
  después en «Conectando con la sede» para siempre.
- **Cerrar en el arranque si el trámite ya terminó**, como se hace a mano con
  el rechazo por el canal. Se descarta porque repara un caso y deja el
  desorden: cada desenlace que ocurra durante la entrega pediría su propio
  parche, mientras que con la ventana registrada antes el fin del trámite la
  cierra por el camino de siempre.
- **Abrir la ventana antes de atender la invocación.** Se descarta porque el
  contenido de la ventana depende del desenlace de la negociación (trámite,
  rechazo por el canal, rechazo en la ventana, callejón), y porque obligaría a
  la capa de aplicación de `site` a conocer la ventana. Basta con que exista
  antes de la entrega, que es lo único que el fin del trámite necesita.

## Consequences

- Por servidor intermedio, una operación que se contesta sola termina el
  proceso sin enseñar nada; una que pide consentimiento abre la ventana ya en
  ese paso.
- El rechazo por el canal del arranque (parámetro inválido) sigue su camino:
  la ventana oculta lo sostiene hasta servirlo, o hasta que vence el plazo sin
  que llegue el navegador, y entonces lo enseña. Una versión de protocolo que
  el verbo de arranque no habla no va por el canal: se enseña en la ventana
  sin ligar ningún puerto, como hace AutoFirma. El de un trámite ya en curso
  no toca la ventana de ese trámite.
- La misma regla cubre también WebSocket y `service`: el puerto queda enlazado
  al negociar, pero el canal no empieza a aceptar conexiones (ni arranca el
  reloj de inactividad de `service`) hasta que el arranque ha registrado y
  abierto la ventana y armado el temporizador de respaldo o de rechazo.
