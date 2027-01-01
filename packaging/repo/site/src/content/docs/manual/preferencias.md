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

## Firma

- **Recordar la firma visible**: encendida, rFirma guarda cómo configuraste la firma
  visible. Apagada, cada documento arranca con los valores por omisión.
- **Dónde guardar**: el destino del documento firmado.
  - **Junto al original**: en la misma carpeta que el PDF.
  - **En esta carpeta**: la que elijas con **Cambiar carpeta…**.

  Bajo flatpak solo está la carpeta elegida, y un documento que llega por el portal del
  sistema se guarda también ahí.
- **Esperar 3 segundos antes de firmar**: la pausa de la ventana de la sede electrónica
  antes de poder consentir la firma. Solo afecta a las firmas pedidas desde una sede.
- **Si solo sirve un certificado y la sede lo permite, usarlo sin preguntar**: apagada
  por omisión. Encendida, una sede que lo pida firma con el único certificado válido sin
  enseñar la lista.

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
- **Usar mi propio cliente de Google**: para conectar con Google a través de un
  proyecto tuyo de Google Cloud. Con **Elegir fichero…** cargas el JSON de un cliente de «aplicación de
  escritorio». Si lo cambias o lo quitas, se cierra la sesión.

## Apariencia

- **Tema**: **El del sistema**, **Claro** u **Oscuro**. El del sistema no fuerza nada y
  sigue lo que tengas en el escritorio.
- **Idioma**: castellano, catalán, euskera, gallego e inglés. Solo se ofrecen los que
  están completamente traducidos.
