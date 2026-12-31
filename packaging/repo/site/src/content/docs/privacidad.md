---
title: Política de privacidad
description: "Qué datos trata rFirma, cuáles guarda en tu Google Drive al organizar una firma conjunta y cómo borrarlos."
---

rFirma es una aplicación de escritorio de código abierto para firmar documentos con
certificado digital. No tiene servidor propio para tus documentos, ni cuentas de
usuario, ni publicidad, ni analítica. **Tus documentos, tus certificados y tus claves no
llegan a quien desarrolla rFirma.**

La mantiene [sgomez en GitHub](https://github.com/sgomez).

## Datos de Google

Solo inicia sesión en Google quien **organiza una firma conjunta**, en la que varias
personas firman el mismo PDF. Para lo demás, incluido firmar en una firma conjunta ajena,
no hace falta cuenta de Google.

Tampoco es obligatorio usar el cliente de Google de rFirma: en las Preferencias puedes
cargar **el JSON de credenciales de tu propio cliente**, de tipo «aplicación de
escritorio». rFirma guarda su identificador en la configuración y su secreto en un fichero
cifrado de tu equipo, y entonces hablas con Google a través de tu proyecto, no del nuestro.

### A qué accede rFirma

- **Los ficheros de Google Drive que crea la propia rFirma** (permiso `drive.file`). No
  puede ver el resto de tu Drive.
- **La dirección de correo de la cuenta**, solo para enseñártela en las Preferencias.

### Para qué los usa

Al iniciar una firma conjunta, rFirma crea una carpeta en tu Drive y guarda en ella el
PDF, el nombre del documento, los nombres de los firmantes que has escrito y las firmas
que se van añadiendo. No usa los datos de Google para nada más.

### Cómo los protege

- Todo ese contenido se cifra en tu equipo antes de subirlo. La clave va en el enlace que
  repartes y rFirma no la sube a Drive.
- La sesión de Google, el secreto de tu propio cliente y los enlaces de tus firmas
  conjuntas se guardan en un fichero cifrado de tu equipo. La clave que lo abre está solo
  en el llavero de tu sistema. Si no hay llavero, no se guardan: la sesión dura hasta que
  cierras rFirma.
- La comunicación con Google va cifrada y es directa desde tu equipo.

### Con quién se comparten

Con quien tenga el enlace, que puede leer el documento, los nombres y las firmas:
repártelo solo a los firmantes. Google aloja los ficheros cifrados y ve su tamaño, las
horas y las conexiones, según su
[política de privacidad](https://policies.google.com/privacy).

rFirma no vende los datos de Google, no los cede a nadie más ni los usa para publicidad o
para entrenar modelos de inteligencia artificial.

### Cuánto duran y cómo borrarlos

- Una firma conjunta admite firmas durante 7 días, pero **sus ficheros siguen en tu Drive
  hasta que los borras**: con **Dejar de compartir…** en rFirma o borrando la carpeta en
  Drive.
- **Cerrar sesión**, en las Preferencias, borra la sesión de tu equipo y retira el permiso
  en Google. Sin conexión solo la borra de tu equipo.
- También puedes retirar el permiso en
  [tu cuenta de Google](https://myaccount.google.com/connections).

El uso que hace rFirma de la información recibida de las API de Google cumple la
[Política de Datos del Usuario de los Servicios de API de Google](https://developers.google.com/terms/api-services-user-data-policy),
incluidos los requisitos de uso limitado.

## Datos que se quedan en tu equipo

rFirma guarda en tu equipo tus preferencias, los documentos recientes, el último
certificado usado, los certificados que instalas en ella y las firmas conjuntas en las que
participas. Los recientes y el último certificado se apagan y se borran en las
[Preferencias](/manual/preferencias/).

## Otras conexiones

- **Versiones nuevas**: rFirma pregunta a GitHub o a rfirma.com si hay una versión nueva,
  sin enviar ningún identificador tuyo. Se apaga en las Preferencias.
- **Firmas conjuntas**: rFirma consulta en Google Drive cómo van las que recuerda, también
  si participas sin cuenta de Google.
- **Sedes electrónicas**: cuando firmas a petición de una sede, rFirma le envía a ella, o al
  servidor que indique, la firma y el certificado. Los trata esa sede según su propia
  política.

Como en cualquier conexión, el servidor de destino ve tu dirección IP.

## Esta web

rfirma.com no usa *cookies* ni analítica. Su servidor registra las peticiones que recibe,
con la hora, la página pedida, la de procedencia, el navegador y la dirección IP
**recortada, sin su última parte**, para detectar fallos y abusos. No guardamos tu
dirección completa.

## Contacto y cambios

Para cualquier duda, abre un [issue en GitHub](https://github.com/sgomez/rfirma/issues) sin
incluir datos personales: es público. Los cambios de esta política se publican en esta
página, y su historial está en el
[repositorio](https://github.com/sgomez/rfirma/commits/main/packaging/repo/site/src/content/docs/privacidad.md).
