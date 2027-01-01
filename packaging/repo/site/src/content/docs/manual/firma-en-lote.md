---
title: Firma en lote
description: "Cómo firmar varios PDF de una vez con rFirma: abrir una carpeta, elegir qué documentos se firman, colocar la firma visible, teclear un solo PIN y reintentar los que fallen."
---

Con la **firma en lote** firmas varios PDF de una vez, con la misma configuración y un
solo PIN. En la ventana aparece como **Firmar varios documentos**.

No es lo mismo que el lote que pide una sede electrónica: ese se explica en [Los
lotes](/manual/firmar-en-una-sede/#los-lotes). Para firmar varios PDF desde la terminal,
usa [`masssign`](/manual/linea-de-ordenes/#masssign-firmar-varios-pdf).

## 1. Abrir los documentos

- Arrastra varios ficheros o una carpeta sobre la ventana.
- O despliega la flecha del botón **Abrir** y elige **Carpeta…**. Si no hay nada
  abierto, también tienes el botón **Abrir carpeta…**.
- O pulsa **Abrir** y selecciona varios PDF.

Si abres una carpeta, se incluyen también sus subcarpetas. Lo que no sea PDF no aparece
en la lista.

El lote ocupa una sola pestaña, con el número de documentos que se van a firmar. Para
incluir más, usa **Añadir…** o arrástralos a la ventana.

## 2. Revisar la lista

Al principio están marcados todos los documentos que se pueden firmar. Desmarca los que
no quieras; la casilla de una carpeta marca o desmarca todo lo que contiene.

Algunos documentos llevan un icono de aviso. Pasa el ratón por encima para leerlo:

- **Ya firmado**: trae firmas sin problemas, y la tuya se añade a ellas.
- **Solo tiene 3 páginas**: no tiene las páginas que has elegido para la firma visible, así
  que se firmará sin ella.
- **Tiene contraseña**, **Certificado por su autor** o **No se puede leer**: no se puede
  firmar, y su casilla está desactivada.
- **Tiene firmas con problemas**: alguna de sus firmas está caducada o no es válida, o el
  PDF se modificó tras firmarse. Queda fuera del lote, con la casilla desactivada. Para
  firmarlo, ábrelo por separado, [mira sus firmas](/manual/ver-las-firmas/) y fírmalo:
  rFirma te pregunta **¿Firmar de todos modos?** antes de seguir.

## 3. Configurar la firma

El panel de la derecha es el mismo que al [firmar un PDF](/manual/firmar-un-pdf/), pero lo
que elijas vale para todo el lote.

- **El certificado**: el mismo para todos los documentos.
- **La firma visible**: el visor enseña el documento que elijas en la lista. Coloca ahí
  el recuadro y quedará en el mismo sitio en los demás. Recorre la lista para comprobar
  cómo queda en cada uno.
- **En qué páginas**: **Una página**, **Varias** o **Todas**. Si los documentos no tienen
  el mismo número de páginas, elige **Varias** y cuenta desde el final: `-1` es la última.
- **Guardar en**: por omisión, lo que tengas en [Preferencias](/manual/preferencias/).
  Con **Cambiar** eliges otra carpeta solo para este lote. Si abriste una carpeta, rFirma
  crea dentro de la nueva otra con el mismo nombre y las mismas subcarpetas.

Los documentos firmados llevan el sufijo `-firmado`, y un número si ese nombre ya existe.
rFirma no sobrescribe nada.

## 4. Firmar

El botón dice cuántos documentos se van a firmar, por ejemplo **Firmar 12 documentos**.
Púlsalo y teclea el PIN o la contraseña, si el certificado lo necesita: se pide una sola
vez.

La lista enseña cómo va cada documento. Si uno falla, rFirma sigue con los demás; si
retiras la tarjeta, los que falten se quedan sin firmar.

Con **Detener** interrumpes el lote: rFirma termina el documento en curso y deja los
siguientes sin firmar. Si cierras la pestaña o la ventana a medias, te pregunta antes.

## 5. El resultado

El panel dice cuántos documentos se han firmado, cuántos no y cuántos han quedado sin
firma visible. En la lista, cada documento que ha fallado lleva el motivo.

- **Abrir la carpeta** lleva a los documentos firmados.
- **Reintentar los que faltan** vuelve a la lista con la misma configuración y solo esos
  marcados. También sirve después de **Detener**.
- **Firmar otros documentos** vacía la lista para empezar otro lote.
