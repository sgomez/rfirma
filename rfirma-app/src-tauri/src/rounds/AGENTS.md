# Mapa de `rounds`: la ronda de firmas

El contexto de la **ronda de firmas**: varias personas firman el mismo PDF, que
vive cifrado en el Google Drive de quien la organiza. Lo decidido está en el ADR-0056; el
vocabulario, en `CONTEXT.md`. Rutas relativas a `src/rounds/`.

## Dónde vive qué

Cada módulo dice qué es en su cabecera `//!`, y `just outline
rfirma-app/src-tauri/src/rounds/` las junta en un índice.

## Trampas

* **Nada de la ronda va a un registro ni a un `detail`**: ni el enlace, ni un
  nombre, ni una URL. Un error de `reqwest` lleva la URL dentro si no se le quita
  con `without_url()`.
* **`reqwest::blocking` revienta dentro de tokio**, y una orden `async` lo está:
  todo lo que hable con Drive entra por `outside_the_runtime`.
* **Lo que se escribe con la cuenta y lo que se lee sin ella son dos puertos
  distintos**: quien lee por el enlace no tiene por dónde mandar el *token*.
* **Los *tokens* de Google viven en `application/session.rs`** y no salen de
  `rounds`: a la ventana solo cruza `GoogleSessionView`. `GoogleSession`, en
  `mod.rs`, es a la vez el `DriveAccess` de las rondas y el estado de las órdenes.
* **El cliente propio manda sobre el de la compilación** (`application/client.rs`):
  su identificador va a la configuración y su secreto, con los demás secretos.
* **El cliente de Google se inyecta al compilar** con `RFIRMA_GOOGLE_CLIENT_ID` y
  `RFIRMA_GOOGLE_CLIENT_SECRET`; sin ellas, `SessionState::NoClient`.
* **El enlace y la invitación los escribe un desconocido.** Se validan enteros en
  `Invitation::read` antes de usar nada de ellos, y a sus URL de subida solo
  se les habla desde `LinkDrive`. Los errores de `serde` repiten lo que leen, así
  que no van en el `detail`.
* **La hora es la de Google** (`LinkReader::google_time`), nunca la del equipo.
* **Una escritura no dice cómo ha ido** (`LinkWriter::write`): Drive contesta error a
  quien ha guardado y éxito a quien no. Solo cuenta lo que se lee después, y
  «Firmado» solo sale de `Sent::fate_in`.
* **Los secretos van a un fichero cifrado y al llavero solo su clave** (ADR-0010):
  `identity/adapters/sealed_secrets.rs`, detrás de `NamedSecretsFactory`.
* **Lo que se recuerda va a `rounds.json`, y el enlace, solo con los secretos.** Un campo
  nuevo de `RememberedRound` no puede llevar un nombre de otra persona, un
  identificador de Drive ni una URL. Lo que se lea para la persona pasa por
  `RoundsRoot::read`, o la lista se queda atrás.
* **La consulta periódica no baja el documento si nada ha cambiado**
  (`Checkpoint`), ni insiste a quien ha negado el llavero.
* **La negativa al llavero es una sola** (`KeyringRefusal`): lo automático la respeta y lo que pide la persona vuelve a preguntar; quien toque el llavero le cuenta cómo ha ido.

## Cómo se prueba

Los casos de uso, con el adaptador HTTP de verdad contra el Drive falso de
`tests/integration/support/fake_drive.rs`. No se dobla ningún
puerto de Drive. El reloj es la cabecera `Date` del Drive falso y la espera se
inyecta (`DriveService::wait`): esperar adelanta ese reloj y ninguna prueba duerme.
`FakeDrive::collide_on` hace chocar dos escrituras y `cut_on_upload_to` corta la
conexión al enviar.

`tests/integration/support/round_on_drive.rs` monta encima una ronda con sus reservas y sus
firmas. En grada B las versiones del documento son texto y las juzga el
`VersionReader` de `tests/integration/support/versions_by_hand.rs`; en grada C, el puente con firmas del token.
`tests/integration/rounds_stay_out_of_the_logs.rs` lee el código del contexto: ni imprime, ni
registra, ni revienta con un valor dentro.

`tests/integration/support/round_memory.rs` es un equipo: la memoria de verdad en una carpeta
temporal y un llavero en memoria que se puede quitar, negar o vaciar.
`tests/integration/support/round_machine.rs` monta sobre él una ronda recordada.

La sesión, igual, contra el servidor de autorización falso de
`tests/integration/support/fake_google.rs`; solo se doblan el llavero y abrir el navegador.
