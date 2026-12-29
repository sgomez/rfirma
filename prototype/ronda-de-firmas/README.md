# Prototipo: ronda de firmas sobre Google Drive

Rama desechable: no se fusiona. Contesta a una pregunta: ¿pueden varias personas firmar un mismo PDF, sin servidor
propio y sin que los invitados inicien sesión en rFirma, usando el Drive de quien organiza? **Sí.**

## Cómo funciona

1. Quien organiza inicia sesión en Google (`drive.file`). `crear` deja en su Drive una **carpeta privada** con
   `firmar.rfirma` y, dentro, una **subcarpeta legible con el enlace** donde todo va cifrado con `age`.
2. Cada invitado recibe acceso por su cuenta de Google, sin correo, y un enlace directo a `firmar.rfirma` con
   `authuser=<su cuenta>`.
3. `firmar.rfirma` lleva la clave de la ronda, los identificadores de los ficheros y las URL de subida
   (*resumable upload*), que sirven sin cuenta.
4. Para firmar: se escribe la **reserva** (el lock), se esperan 10 s, se vuelve a leer y, si es propia, se firma en
   PAdES sobre la última versión y se sube.
5. Quien firma en último lugar deja el PDF firmado en la carpeta privada.

La regla que hace que todos lean lo mismo está en `read_state`: cada reserva nombra la versión sobre la que se firma,
así que la reserva siguiente decide si la firma anterior cuenta.

## Uso

Necesita Python 3, `age`, `autofirma`, `pdfsig` y el kit de certificados de la FNMT en `~/.local/share/rfirma-test-certs`.

```
python3 comprobar.py                  # contra fake_drive.py, sin red, medio minuto
python3 comprobar.py --real           # contra Google Drive; borra lo que crea
python3 poc.py crear contrato.pdf "Marta" "Ana=ana@example.com"
python3 poc.py firmar firmar.rfirma
```

Para usar Drive hacen falta credenciales OAuth de «aplicación de escritorio» en
`~/.config/rfirma-poc-drive/credentials.json`. No están en la rama. **Un `firmar.rfirma` lleva la clave: no se publica.**

## Lo que se ha medido en Drive real

- **La respuesta a una subida no es fiable.** Con varias escrituras a la vez sobre la misma URL, hubo quien recibió un
  503 y sí quedó guardado, y quien recibió un 200 sin ser suyo. Solo vale volver a leer.
- **Una colisión puede no guardar nada** y dejar la URL inservible (8 de 22 con dos escritores). Por eso hay reservas de
  sobra: cuatro por firmante.
- **Usar dos veces una URL ya gastada** contesta 200 y no cambia nada.
- **Tiempos:** de 12 a 20 s hasta poder firmar y de 7 a 15 s para subir y comprobar, también con un PDF de 10 MB.
- **VALIDe** da por válido el PDF resultante y nombra a los tres firmantes (PAdES Baseline-B).
- **Sin `authuser`**, el enlace usa la primera cuenta del navegador, que puede no ser la invitada.
- AutoFirma reescribe el PDF en la primera firma salvo con `alwaysCreateRevision=true`; la comprobación de que una
  versión extiende a la anterior byte a byte depende de eso.

## Lo que no se ha probado

- Que las URL de subida aguanten varios días (Google documenta una semana).
- Otra persona, desde otra red y con su DNIe.
- Cuentas de Google Workspace que restringen compartir fuera de la organización.
