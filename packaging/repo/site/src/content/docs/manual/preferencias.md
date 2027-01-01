---
title: Preferencias
description: "Qué cambia cada opción de las Preferencias de rFirma: privacidad, firma, certificados, firma conjunta, tema e idioma."
---

Las **Preferencias** se abren desde el menú de la cabecera y ocupan la ventana bajo
ella. Tienen cinco secciones: **General**, **Firma**, **Certificados**, **Firma
conjunta** y **Apariencia**. Se cierran con **Cerrar** o con `Escape`.

**Los cambios se aplican al hacerlos**: no hay botón de guardar. Si un ajuste no se
puede guardar, el aviso sale en la sección donde lo cambiaste y el control vuelve al
valor anterior.

## General

El grupo **Privacidad**:

- **Recordar mi actividad**: guarda los documentos recientes y el último certificado
  usado. Apágalo si compartes el ordenador. Al apagarlo, rFirma pide confirmación y
  **borra** lo guardado.
- **Vaciar la lista**, junto al interruptor, borra los recientes sin apagar el recuerdo.
- **Avisar de versiones nuevas**: rFirma pregunta por la última versión al arrancar.
  Apagada, no se hace. Las demás conexiones están en la
  [política de privacidad](/privacidad/).

Aparte, **Mostrar la bienvenida al abrir** decide qué ves al arrancar rFirma sin ningún
documento: la bienvenida, con los accesos para empezar y los recientes, o solo la zona
donde soltar un PDF. Viene encendida, y también se cambia en la propia bienvenida.

## Firma

- **Recordar la firma visible**: encendida, rFirma guarda cómo configuraste la firma
  visible. Apagada, cada documento arranca con los valores por omisión.
- **Dónde guardar**: el destino del documento firmado.
  - **Junto al original**: en la misma carpeta que el PDF.
  - **En esta carpeta**: la que elijas con **Cambiar carpeta…**.

  Bajo flatpak solo está la carpeta elegida, y un documento que llega por el portal del
  sistema se guarda también ahí.
- **Certificado por defecto en las sedes**: el que aparece ya elegido cuando una sede te
  pide firmar; puedes cambiarlo en cada firma. Con **Ninguno**, lo eliges tú cada vez. Si
  pone **Certificado no disponible**, rFirma no encuentra el que guardaste: conecta la
  tarjeta o elige otro.
- **Esperar 3 segundos antes de firmar**: la pausa de la ventana de la sede electrónica
  antes de poder consentir la firma. Solo afecta a las firmas pedidas desde una sede.
- **Si solo sirve un certificado y la sede lo permite, usarlo sin preguntar**: apagada
  por omisión. Encendida, una sede que lo pida firma con el único certificado válido sin
  enseñar la lista.
- **Permitir SHA-1**: apagada por omisión. SHA-1 es un método antiguo y menos seguro que
  aún piden algunas sedes. Apagada, la ventana de la sede te avisa y decides en cada firma,
  con **Firmar igualmente**. Encendida, rFirma firma con SHA-1 en cualquier sede que lo
  pida: actívala solo si confías en ellas. También permite `--algorithm sha1` en la [línea
  de órdenes](/manual/linea-de-ordenes/), que sin ella lo rechaza.

## Certificados

La lista de los ficheros `.p12` que has instalado en rFirma. Tiene dos acciones:

- **Añadir…** instala un certificado. rFirma guarda lo necesario y no recuerda de dónde
  vino. Se rechaza al instalar una clave que no sea RSA ni de curva elíptica.
- **Quitar** en cada fila lo elimina.

Cada fila muestra el titular, el NIF, el almacén y la caducidad. Un certificado
caducado se queda en la lista, con el motivo por el que no puede firmar. Los
certificados de otros almacenes (el sistema, los navegadores, los tokens) no aparecen
aquí: rFirma los encuentra sin que los gestiones.

## Firma conjunta

Esta sección solo te hace falta para organizar una [firma
conjunta](/manual/firma-conjunta/), que es experimental:

- **Cuenta de Google**: **Iniciar sesión…** abre el navegador para que entres en tu
  cuenta. **Cerrar sesión** borra la sesión de tu equipo y retira el permiso que diste en
  Google. Si rFirma no puede guardar la sesión en el llavero del sistema, te avisa de que
  se cerrará al salir.
- **Usar mi propio cliente de Google**: para conectar con Google a través de un proyecto
  tuyo de Google Cloud. Con **Elegir fichero…** cargas su JSON. Si lo cambias o lo quitas,
  se cierra la sesión.

### Usar tu propio cliente de Google

**Casi nadie lo necesita**: los paquetes de rFirma ya traen el suyo. Te sirve si prefieres
que la conexión pase por un proyecto tuyo y no por el de rFirma, o si has compilado la
aplicación por tu cuenta. Quien firma con tu enlace no tiene que hacer nada.

En la [consola de Google Cloud](https://console.cloud.google.com/), cuyos nombres pueden
salir en tu idioma:

1. Crea un proyecto.
2. En **APIs & Services → Library**, busca **Google Drive API** y pulsa **Enable**.
3. En **Google Auth Platform**, pulsa **Get started** y rellena los datos de la aplicación.
   En **Audience**, elige **External** si tu cuenta es personal.
4. En **Data Access**, añade el permiso `drive.file`, que solo da acceso a los ficheros que
   crea rFirma.
5. En **Audience**, pulsa **Publish app**. Si la dejas en pruebas (**Testing**), tendrás que
   añadir tu cuenta en **Test users** y volver a iniciar sesión cada 7 días.
6. En **Clients**, pulsa **Create client**, elige **Desktop app** y descarga el JSON en ese
   momento: Google solo enseña el secreto completo al crear el cliente.

Después, en rFirma, abre **Preferencias → Firma conjunta**, carga el JSON con **Elegir
fichero…** y pulsa **Iniciar sesión…**. No compartas ese fichero: lleva el secreto de tu
cliente.

:::caution[Cambia de cliente sin firmas conjuntas en marcha]
Google solo deja a cada cliente gestionar los ficheros que creó. Si pones, cambias o quitas
el tuyo, **Dejar de compartir…** no funcionará con las firmas conjuntas anteriores: déjalas
de compartir antes, o borra sus carpetas a mano en Drive, también de la papelera.
:::

## Apariencia

- **Tema**: **El del sistema**, **Claro** u **Oscuro**. El del sistema no fuerza nada y
  sigue lo que tengas en el escritorio.
- **Idioma**: castellano, catalán, euskera, gallego e inglés. Solo se ofrecen los que
  están completamente traducidos.
