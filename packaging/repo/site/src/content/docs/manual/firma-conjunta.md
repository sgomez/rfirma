---
title: Firma conjunta
description: "Cómo firman varias personas el mismo PDF con rFirma: crear el enlace, firmar con uno recibido, seguir las firmas, guardar el PDF final y dejar de compartirlo."
---

:::caution[Experimental]
La firma conjunta está en pruebas y puede fallar o cambiar. No la uses todavía para algo
importante sin comprobar el PDF final.
:::

En una **firma conjunta**, varias personas firman el mismo PDF, cada una desde su equipo.
Una la organiza y reparte un enlace; las demás lo abren en rFirma y firman. El resultado
es un solo PDF con todas las firmas.

## Qué hace falta

- **Quien organiza** necesita una cuenta de Google: el documento se guarda cifrado en su
  Drive. Si lo prefiere, puede conectar con [su propio cliente de
  Google](/manual/preferencias/#usar-tu-propio-cliente-de-google).
- **Quien firma** necesita rFirma, su certificado y el enlace. No le hace falta cuenta de
  Google.

Los límites:

- **10 personas** como mucho, contándote a ti si también firmas.
- **25 MB** como mucho para el PDF.
- **7 días** para firmar desde que se crea el enlace.

:::caution[El enlace da acceso al documento]
Quien tenga el enlace puede leer el documento y firmarlo, y rFirma no comprueba que sea
quien dice ser. Manda el enlace solo a quienes tengan que firmar y pídeles que no lo
reenvíen.
:::

## Iniciar una firma conjunta

1. Abre el PDF. Si tú también tienes que firmar, [fírmalo](/manual/firmar-un-pdf/) antes
   de crear el enlace: después no podrás.
2. Pulsa **Iniciar firma conjunta…**, al final del panel derecho. No aparece si el PDF no
   admite más firmas o si alguna de las que lleva no es válida.
3. Escribe el nombre de cada persona. Puedes pegar varios a la vez, uno por línea.
4. Pulsa **Crear enlace**. Si no has iniciado sesión en Google, se abre el navegador para
   que la inicies.
5. Con **Copiar mensaje** o **Enviar por correo**, manda el mensaje a los firmantes. Lleva
   el enlace y las instrucciones para abrirlo. rFirma no envía nada por su cuenta: el
   mensaje se abre en tu programa de correo y tú pones los destinatarios.

Si firmaste el PDF otro día con una tarjeta, conéctala antes de empezar para que rFirma
reconozca tu firma. Si sobre los nombres pone «Tú no firmas», es que no la ha reconocido.

## Firmar con un enlace

1. Copia el mensaje entero que has recibido.
2. En rFirma, despliega la flecha del botón **Abrir** y elige **Enlace…**. Si no hay
   nada abierto, también tienes el botón **Abrir enlace…**.
3. Pega el mensaje. El documento se abre solo.
4. En **¿Quién eres?**, elige tu nombre. Si solo falta una persona, rFirma no lo pregunta.
5. Elige el certificado y, si quieres, la firma visible, y pulsa **Firmar**.

Se firma por turnos. Si otra persona está firmando, rFirma te dice quién es y te avisa
cuando termine. Cuando te toque, tienes 10 minutos: si tardas más, puede que tengas que
volver a firmar.

Si se corta la conexión al enviar la firma, rFirma te avisa de que no sabe si ha
llegado. Pulsa **Comprobar** antes de volver a firmar.

## Seguir las firmas

A la izquierda del documento ves cuántas firmas lleva, hasta cuándo se puede firmar y
quién falta. rFirma lo consulta cada pocos minutos; con **Actualizar** lo consultas al
momento.

Puedes cerrar la pestaña sin perder nada. Las firmas conjuntas que organizas y las que has
abierto siguen en **Firmas conjuntas**, en el menú del botón **Abrir** y en la ventana
vacía. Si tu sistema no tiene llavero de contraseñas, o no dejas que rFirma lo use, la
aplicación no las recordará la próxima vez que la abras: guarda el mensaje para volver a
ellas.

Pasados los 7 días ya no se puede firmar. Si falta alguien, hay que iniciar otra firma
conjunta.

## Guardar el PDF final

Cuando hayan firmado todos, cualquiera que tenga el documento abierto puede pulsar **Guardar
PDF firmado…**. rFirma no se lo manda a nadie: cada persona tiene que guardar su copia.

## Dejar de compartir

El documento sigue en el Drive de quien organiza hasta que lo borre, incluso pasados los 7
días. Para borrarlo, abre la firma conjunta y elige **Dejar de compartir…** en el menú
**Más acciones** (···).

Al hacerlo, el enlace deja de funcionar y lo que había no se puede recuperar.
**Guarda antes el PDF firmado** y comprueba que los demás tienen el suyo. Si falta alguien
por firmar, se pierden las firmas de los demás.

Si la firma conjunta ya no está en tu lista, borra su carpeta en Drive: se llama «rFirma ·
firma conjunta». Si hay varias, todas se llaman igual: mira la fecha antes de borrar.
Elimínala también de la papelera: mientras siga ahí, el enlace funciona.

## Qué se guarda en Drive

Se guardan el PDF, su nombre, los nombres que has escrito y las firmas. Todo se
cifra en tu equipo antes de subirlo, con una clave que solo va en el enlace: Google guarda
los ficheros, pero no puede leerlos sin él. Si mandas el mensaje por Gmail, el enlace
también pasa por Google.

La cuenta de Google se gestiona en [Preferencias](/manual/preferencias/#firma-conjunta), y
los detalles están en la [política de privacidad](/privacidad/#datos-de-google).
