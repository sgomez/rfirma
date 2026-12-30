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
* **El enlace y la invitación los escribe un desconocido.** Se validan enteros en
  `Invitation::read` antes de usar nada de ellos, y a sus URL de subida solo
  se les habla desde `LinkDrive`. Los errores de `serde` repiten lo que leen, así
  que no van en el `detail`.
* **La hora es la de Google** (`LinkReader::google_time`), nunca la del equipo.

* **Lo que se recuerda va a `rounds.json`, y el enlace, solo al llavero.** Un campo
  nuevo de `RememberedRound` no puede llevar un nombre de otra persona, un
  identificador de Drive ni una URL. Quien lea la ronda por su cuenta tiene que
  pasar por `Remembered::opened`, o la lista se queda atrás.
* **La consulta periódica no baja el documento si nada ha cambiado**
  (`Checkpoint`), ni insiste a quien ha negado el llavero.

## Cómo se prueba

Los casos de uso, con el adaptador HTTP de verdad contra el Drive falso de
`tests/support/fake_drive.rs`, que se carga con `#[path]`. No se dobla ningún
puerto de Drive. El reloj es la cabecera `Date` del Drive falso y la espera
entre reintentos se inyecta, así que ninguna prueba duerme.

`tests/support/round_on_drive.rs` monta encima una ronda con sus reservas y sus
firmas. En grada B las versiones del documento son texto y las juzga un
`VersionReader` escrito a mano; en grada C, el puente con firmas del token.
`tests/rounds_stay_out_of_the_logs.rs` lee el código del contexto: ni imprime, ni
registra, ni revienta con un valor dentro.

`tests/support/round_memory.rs` es un equipo: la memoria de verdad en una carpeta
temporal y un llavero en memoria que se puede quitar, negar o vaciar.
