# Prototipo: ronda de firmas sobre Google Drive

Rama desechable: no se fusiona. Contesta a una pregunta: ¿pueden varias personas firmar un mismo PDF, sin servidor
propio y sin que los invitados tengan cuenta de Google, usando el Drive de quien organiza? **Sí**, con un único enlace
para todos. La spec es el [#2413](https://github.com/sgomez/rfirma/issues/2413).

## Cómo funciona

1. Quien organiza inicia sesión en Google (`drive.file`) y escribe nombres. `crear` deja en su Drive una carpeta legible
   con el enlace donde **todo va cifrado** con `age`: la invitación, el original, las reservas y las firmas.
2. Todos reciben el mismo mensaje, con `rfirma://ronda/<id>#<clave>`: dónde está la invitación y la clave que la abre.
   La clave no se sube a Drive. **Quien tenga el enlace puede leer el documento e intentar firmar.**
3. La invitación lleva los nombres, los identificadores de los ficheros y las URL de subida (*resumable upload*), que
   sirven sin cuenta.
4. Quién firma se deduce del titular del certificado; si no encaja un solo nombre pendiente, se pregunta.
5. Para firmar: se escribe la **reserva** (el lock), se esperan 10 s, se vuelve a leer y, si es propia, se firma en
   PAdES sobre la última versión y se sube cifrada.
6. Con todas las firmas, cada cual guarda el PDF final, reconstruido desde la copia cifrada.

La regla que hace que todos lean lo mismo está en `read_state`: cada reserva nombra la versión sobre la que se firma,
así que la reserva siguiente decide si la firma anterior cuenta.

## La interfaz

En esta misma rama, en Storybook: `just storybook` y **Prototipos / Firma conjunta**. Las esperas son simuladas y no toca
Drive. La ficha es [`docs/design/firma-conjunta.md`](../../docs/design/firma-conjunta.md).

## Uso

Necesita Python 3, `age`, `autofirma`, `openssl`, `pdfsig` y el kit de certificados de la FNMT en `~/.local/share/rfirma-test-certs`.

```
python3 comprobar.py                  # contra fake_drive.py, sin red, medio minuto
python3 comprobar.py --real           # contra Google Drive; borra lo que crea
python3 poc.py crear contrato.pdf "Marta Gil" "Ana Ruiz"
python3 poc.py firmar "<el mensaje entero o solo el enlace>" certificado.p12
python3 poc.py guardar "<mensaje>"
```

Para usar Drive hacen falta credenciales OAuth de «aplicación de escritorio» en
`~/.config/rfirma-poc-drive/credentials.json`. No están en la rama. **El enlace lleva la clave: no se
publica.** `procedimientos/` guarda los de las rondas creadas aquí.

## Lo que se ha medido en Drive real

- **La respuesta a una subida no es fiable.** Con varias escrituras a la vez sobre la misma URL, hubo quien recibió un
  503 y sí quedó guardado, y quien recibió un 200 sin ser suyo. Solo vale volver a leer.
- **Una colisión puede no guardar nada** y dejar la URL inservible (8 de 22 con dos escritores). Por eso hay reservas de
  sobra: cuatro por firmante.
- **Usar dos veces una URL ya gastada** contesta 200 y no cambia nada.
- **Tiempos:** de 12 a 20 s hasta poder firmar y de 7 a 15 s para subir y comprobar, también con un PDF de 10 MB.
- **VALIDe** da por válido el PDF resultante y nombra a los tres firmantes (PAdES Baseline-B).
- **Cinco personas a la vez con 10 MB:** la ronda entera, 3 min 27 s y 7 reservas de 20.
- **30 descargas del mismo fichero**, de 10 en 10 y sin cuenta: todas bien.
- **Al cancelar**, la ronda deja de leerse en 1 a 4 s y las URL de subida contestan 404.
- AutoFirma reescribe el PDF en la primera firma salvo con `alwaysCreateRevision=true`; la comprobación de que una
  versión extiende a la anterior byte a byte depende de eso.

## Lo que no se ha probado

- Que las URL de subida aguanten varios días (Google documenta una semana).
- Otra persona, desde otra red y con su DNIe.
- Cuentas de Google Workspace que restringen compartir fuera de la organización.
- Rechazar una firma que cambie lo que se ve en el documento: aquí no se comprueba.
