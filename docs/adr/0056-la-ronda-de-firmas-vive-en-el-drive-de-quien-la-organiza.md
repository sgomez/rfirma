# La ronda de firmas vive en el Drive de quien la organiza

Varias personas firman el mismo PDF, cada una desde su rFirma. rFirma no tiene servidor y no manda
correos: la ronda vive, cifrada, en el Google Drive de quien la organiza. Su contexto del backend es
`rounds` (ADR-0017), y la clave privada sigue sin salir de donde está (ADR-0001).

## La firma es PAdES en cadena

El resultado es un único PDF con todas las firmas en cadena, y solo se admite PDF: VALIDe nombra así
a cada firmante.

## El PDF ocupa 25 MB como mucho

Y cada versión con sus firmas, el doble. El límite es de rFirma, no de Drive: cada invitado descarga
sin cuenta, y ahí Drive puede interponer una página de aviso ante un fichero grande.

**No es configurable**: lo comprueban el rFirma de quien organiza y el de cada invitado, y quien lo
subiera en su equipo repartiría enlaces que a los demás no se les abren.

## Solo el organizador inicia sesión

OAuth para aplicaciones de escritorio: navegador del sistema, PKCE y vuelta por `127.0.0.1`. El
único permiso es `drive.file`. El *refresh token* se guarda en un fichero cifrado con una clave que
solo está en el llavero de la plataforma (ADR-0010); sin llavero, la sesión dura lo que dura rFirma. «Cerrar sesión», en Preferencias, lo
revoca y lo borra.

## El organizador puede no firmar

Si firma, lo hace antes de crear la ronda y su firma ya va en el original. Si solo organiza, no es un
firmante: la invitación no lo nombra, no cuenta entre las firmas que faltan y basta con un invitado.
Los firmantes son diez como mucho en los dos casos.

Que la ronda es suya lo recuerda el equipo que la creó, y ahí rFirma no le pregunta quién es ni le
deja firmar. La invitación no lo dice, porque la lee cualquiera con el enlace.

## El enlace es la llave

El enlace es `rfirma://ronda/<id>#<clave>`: el identificador de la invitación en Drive y 128 bits
aleatorios en base64url. La clave la genera el rFirma del organizador y **no se sube nunca a
Drive**; de ella se deriva la identidad de `age`. No hay página intermedia en rfirma.com.

Todo el contenido va cifrado con `age` y esa clave: la invitación, el original, las reservas y las
firmas. Los ficheros sin usar solo llevan una marca de vacío. **En Drive nunca hay un PDF legible.**

## El formato de la invitación

La versión solo sube cuando un rFirma anterior no podría firmar bien con esa invitación; un campo
que se puede ignorar no la sube. Un rFirma que encuentra una versión mayor que la suya pide
actualizar y no da la ronda por perdida. Para que pueda dar ese aviso, ningún formato futuro cambia
el enlace, el cifrado, el tamaño máximo de la invitación ni que sea un objeto JSON con la versión en
`version`.

## Se entra pegando

En «Abrir» → «Enlace…» o, sin nada abierto, en «Abrir enlace…». El diálogo admite el enlace o el
mensaje entero, también con el enlace partido en líneas o citado con `>`, y abre el documento en
cuanto lo reconoce, sin botón de aceptar. Dice ahí mismo si no hay enlace, si está cortado, si no
hay conexión o si «ya no funciona»: Drive contesta igual a un enlace equivocado y a una ronda
cancelada. Pegarlo otra vez abre la misma pestaña. No hay fichero `.rfirma` ni se registra el
esquema `rfirma://`, que Gmail y Teams no hacen pulsable; el ADR-0018 no cambia.

## Se escribe sin cuenta

Los invitados escriben por URL de subida reanudable, creadas por el organizador, una por fichero y
de un solo uso. Hay cuatro parejas de reserva y firma por invitado, porque una colisión puede gastar
una sin guardar nada.

## La reserva

- Se toma **antes de pedir el PIN de la firma**. Con una tarjeta que lo exige para enseñar sus
  certificados, ese PIN se pide antes, como en la firma local.
- Se escribe, se esperan 10 s y se vuelve a leer: solo cuenta lo que se lee. **La respuesta HTTP de
  la escritura se ignora**, porque Drive contesta error a quien sí ha guardado y éxito a quien no.
  Si la reserva es de otra persona, se dice quién está firmando; si no hay ninguna, se reintenta con
  la siguiente tras una pausa aleatoria.
- Caduca a los 10 minutos, medidos con la cabecera `Date` de Google y no con el reloj del equipo.
  Los demás esperan un 10 % más antes de darla por caducada. Una fechada más de un minuto en el
  futuro se da por caducada, para que nadie bloquee la ronda con ella. Quien la tiene no empieza a
  subir si ya ha caducado.
- Cancelar el PIN o un fallo al firmar la sueltan en el momento, escribiendo en su fichero de firma
  algo que no es una firma.

## Cada reserva nombra la versión sobre la que se firma

Así todos leen lo mismo:

```
última = original; pendiente = nada
por cada reserva escrita, en orden:
    si no se descifra o no se entiende      -> se salta
    si su base no es `última`:
        si la firma de `pendiente` extiende `última` y es su base -> última = esa firma
        si no                                                     -> se salta
    pendiente = esta reserva
al terminar:
    la firma de `pendiente` extiende `última` -> cuenta, y nadie está firmando
    no hay firma y no ha caducado             -> esa persona está firmando
    en otro caso                              -> la siguiente reserva está libre
```

Una firma que llega cuando otra persona ya ha reservado sobre la versión anterior no cuenta.

## Nadie sube el PDF final

Con todas las firmas, cualquiera que abra la ronda pulsa «Guardar PDF firmado…» y su rFirma lo
reconstruye desde la copia cifrada, tras comprobar la cadena entera. El nombre propuesto sale del
documento original y nunca decide la carpeta.

## Límites aceptados

Quien tenga el enlace puede leer el documento, firmar con su certificado diciendo que es otra
persona, gastar las reservas y así bloquear la ronda; el remedio es cancelarla y crear otra. No
puede firmar con el certificado ajeno, cambiar el original sin que se note ni ver el resto del
Drive. Google ve tamaños, horas y conexiones, pero no la clave, salvo que el mensaje se mande por
Gmail.

Quien organiza sin firmar solo es quien organiza en el equipo que creó la ronda. En otro, o al
reiniciar rFirma si no hay llavero, entra como cualquier invitado.
