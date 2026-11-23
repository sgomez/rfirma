# La API de Custodio vista desde rFirma

Investigación del [#2260](https://github.com/sgomez/rfirma/issues/2260), hija del
mapa [#2258](https://github.com/sgomez/rfirma/issues/2258).

## Veredicto

* Un cliente Rust necesita **una conexión al bus del sistema y cinco llamadas**
  (`ListKeys`, `ImportP12`, `DeleteKey`, `ReplaceCertificate` y las del propio
  bus para detectar). No hace falta el módulo PKCS#11 ni el CLI.
* **La contraseña del `.p12` viaja en claro** como argumento `s` del mensaje
  D-Bus y **descifra el servicio**, solo después de que polkit apruebe.
* **`custodio-client` no es un cliente**: son constantes y un `enum`, sin
  dependencias y sin publicar. No compensa depender de él. rFirma ya trae
  `zbus` 5 por `oo7`; basta hacerlo dependencia directa.
* `ReplaceCertificate` **no sustituye un `.p12` por otro**: solo cambia el
  certificado de la misma clave. Cambiar de clave es borrar e importar, con dos
  diálogos y sin atomicidad.
* El diálogo de polkit es **genérico y en inglés**: no nombra ni el certificado
  ni la aplicación. Lo que haya que explicar lo explica rFirma antes de llamar.

## Fuentes y entorno

Custodio en el tag `v0.9.0` de `github.com/sgomez/custodio`; las rutas de este
documento son de ese repositorio salvo que digan `rfirma-app/` o `packaging/`.
`docs/api.md` no cambia entre el tag y el HEAD leído (`git diff v0.9.0 HEAD --
docs/api.md crates` solo toca un banco de pruebas).

Comprobado además contra un Custodio 0.9.0 instalado, solo con llamadas de
lectura por `busctl --system`: `NameHasOwner` da `true`, el nombre sale en
`ListActivatableNames`, y la introspección devuelve las firmas que documenta
`docs/api.md`:

```
.DeleteKey          method s         -
.ImportP12          method says      (ss)
.ListKeys           method -         a(sssay)
.ReplaceCertificate method say       -
.Sign               method suuuay    ay
.StateStorage       method -         s
.StateStorageReason method -         s
```

**No medido:** importar, borrar, sustituir y firmar no se han ejecutado (abren
un diálogo de polkit). Lo que se dice de ellos sale de la documentación —cuyos
ejemplos ejecuta `scripts/test-docs-api.sh` en el propio Custodio— y del código
del servicio. Tampoco se ha compilado ningún cliente con el `zbus` de rFirma.

## 1. Detectar el servicio

Servicio, objeto e interfaz: `com.rfirma.Custodio1`, `/com/rfirma/Custodio1`,
`com.rfirma.Custodio1` (`docs/api.md:3`). No hay propiedades (`docs/api.md:90`)
ni método de versión.

Pasos, en orden (`docs/api.md:18-27`):

1. Conectar al bus del sistema. Si falla, no es un problema de Custodio.
2. `NameHasOwner` → `true`: instalado y en marcha.
3. `false`: mirar `ListActivatableNames`. Si el nombre no está, no está
   instalado o el sandbox lo oculta.
4. Si está, `StartServiceByName` con flags 0 (o hacer la llamada sin más: el
   bus lo arranca). `1` o `2` es que arrancó; **cualquier error es «no
   activable»**.

Las tres situaciones (`docs/api.md:49-53`):

| Situación | `NameHasOwner` | `ListActivatableNames` | `StartServiceByName` |
| --- | --- | --- | --- |
| En marcha | `true` | lo lista | `2` |
| Instalado, no activable | `false` | lo lista | un error |
| No instalado, o bloqueado por el sandbox | `false` | no lo lista | `ServiceUnknown` |

Trampas:

* El nombre del error de «no activable» depende del bus (dbus-broker,
  dbus-daemon con systemd, sin systemd), y con dbus-daemon una unidad que no
  arranca **no contesta: la llamada expira a los 25 s**. Se ramifica por el
  fallo, no por el nombre (`docs/api.md:55-59`).
* **Dentro del flatpak, ausente y bloqueado son indistinguibles**: sin permiso
  la llamada falla como `ServiceUnknown`, nunca como `AccessDenied`
  (`docs/api.md:70-74`). El permiso es
  `--system-talk-name=com.rfirma.Custodio1` (`docs/api.md:63-64`), y el
  manifiesto de rFirma **no lo declara** hoy
  (`packaging/flatpak/me.sgomez.rfirma.yml`, `finish-args`).
* La política del bus deja enviar a cualquier usuario
  (`data/com.rfirma.Custodio1.conf`): el control es polkit, no el bus.
* El CLI propio no hace esta detección: llama y traduce `ServiceUnknown` y
  `NameHasNoOwner` a «el servicio no está» (`crates/custodio-cli/src/bus.rs:115-126`).
  Para una interfaz gráfica que quiera distinguir «instálalo» de «no arranca»
  hacen falta los pasos de arriba.
* Custodio pide systemd 257, polkit 124 y un bus con `ProcessFD`, y solo se
  empaqueta para x86_64 (`docs/release-notes-v0.9.0.md`, «Supported systems»).

## 2. Las cuatro operaciones

El identificador de clave lo **elige el cliente**: de 1 a 59 bytes de
`[A-Za-z0-9_-]`, sin terminar en `-cert` (`docs/api.md:9`,
`crates/custodiod/src/dbus.rs:104-112`). Es además lo que ve la persona en el
navegador, porque el módulo lo publica como `CKA_LABEL` y `CKA_ID`
(`crates/custodio-pkcs11/src/token.rs:113-121`). El CLI usa el nombre del
fichero si ya es válido y, si no, exige `--id`
(`crates/custodio-cli/src/parse.rs:300-310`).

| Método | Entrada | Salida | Límites | Acción de polkit |
| --- | --- | --- | --- | --- |
| `ListKeys` | — | `a(sssay)`: id, tipo de clave, clase de custodia, certificado DER | ninguno | ninguna |
| `ImportP12` | `id` `s`, `p12` `ay`, `password` `s` | `(ss)`: tipo de clave, clase de custodia | `.p12` ≤ 1 048 576 bytes; contraseña ≤ 1024 bytes; RSA 2048 o ECDSA P-256, una sola clave privada con su certificado | `com.rfirma.custodio.import-certificate` |
| `DeleteKey` | `id` `s` | — | el del id | `com.rfirma.custodio.delete-certificate` |
| `ReplaceCertificate` | `id` `s`, `certificate` `ay` | — | un único certificado X.509 en DER, ≤ 16 384 bytes | `com.rfirma.custodio.replace-certificate` |

Fuente: `docs/api.md:96-235` y la tabla de `docs/api.md:324-330`.

### El orden fijo y lo que implica

Los tres métodos que modifican siguen el mismo orden: argumentos → identidad del
llamante → búsqueda entre las claves propias → polkit → trabajo
(`docs/api.md:150-156`, `175-185`, `209-219`). De ahí:

* **Sin diálogo:** `InvalidArgs` (id, tamaños, certificado que no es un DER
  único), `KeyIdTaken` en la importación y `NoSuchKey` en borrado y
  sustitución.
* **Solo después del diálogo:** todo lo que depende del contenido del `.p12`
  —contraseña incluida— y la comparación de clave pública de
  `ReplaceCertificate`.
* **Nada se cachea:** cada llamada pregunta otra vez, y cada reintento es un
  diálogo nuevo (`docs/api.md:337-338`).

Consecuencia para rFirma: **una contraseña equivocada cuesta una
autenticación**. El servicio no la prueba antes de polkit a propósito, para no
ser un oráculo (`docs/threat-model.md:24-25`). Si rFirma quiere ahorrar el
diálogo, tiene que validar el `.p12` por su cuenta antes de llamar; eso es una
propuesta, no algo que Custodio ofrezca.

### Errores

Todos son `com.rfirma.Custodio1.Error.<Nombre>`, con mensaje fijo; se ramifica
por el nombre, nunca por el mensaje (`docs/api.md:293-315`). Por método:

| Método | Errores propios | Comunes |
| --- | --- | --- |
| `ListKeys` | — | `AuthorizationUnavailable` (llamante no identificable; nunca lista vacía), `Internal` (un certificado ilegible tumba la llamada entera) |
| `ImportP12` | `KeyIdTaken`, `WrongPassword` (con MAC que no verifica: volver a pedirla), `UnreadableP12` (no es PKCS#12, o no trae exactamente una clave con certificado), `WrongPasswordOrBadP12` (sin MAC: no se distingue), `UnsupportedKeyType`, `CertificateMismatch`, `TpmFailed`, `CredentialsUnavailable` | `InvalidArgs`, `PolkitDenied`, `AuthorizationUnavailable`, `AuditUnavailable`, `Internal` |
| `DeleteKey` | `NoSuchKey` | los mismos |
| `ReplaceCertificate` | `NoSuchKey`, `CertificateMismatch` | los mismos |

Matices que cambian la interfaz:

* `PolkitDenied` es cancelar o fallar el diálogo; `AuthorizationUnavailable`,
  que polkit no se pudo consultar (por ejemplo, sin agente). Ninguno se
  reintenta en bucle.
* `AuditUnavailable`: no se pudo escribir en el journal y **no se hizo nada**;
  la importación se deshace (`docs/api.md:158-160`).
* `TpmFailed` y `CredentialsUnavailable` nunca degradan a una custodia más
  débil (`docs/api.md:416-419`). En Debian 13 con TPM la importación puede
  acabar en `CredentialsUnavailable` por diseño (`docs/api.md:421-425`).
* `DeleteKey` con `Internal` puede dejar un certificado huérfano que mantiene
  el id ocupado; otro `DeleteKey` tras reiniciar el servicio lo limpia
  (`docs/api.md:187-194`).
* `KeyLost` y `TemporarilyUnavailable` son solo de `Sign`. Una clave perdida
  **sigue saliendo en `ListKeys`** y se puede borrar (`docs/api.md:313`).
* Un `.p12` con RSA de 3072 o 4096 bits no entra: `UnsupportedKeyType`.
* De la cadena del `.p12` solo se guarda el certificado hoja, el que casa con
  la clave (`docs/decisions.md:48-52`); `ListKeys` devuelve un único DER.

### «Sustituir» son dos cosas

`ReplaceCertificate` cambia el certificado de una clave **por otro de la misma
clave pública**; la clave no se toca (`docs/api.md:206-219`). No comprueba
cadena, fechas, revocación ni titular: acepta uno caducado o autofirmado.
Sirve para una renovación que conserva la clave.

Una renovación habitual trae un `.p12` con clave nueva. Para eso no hay método:
es `ImportP12` con otro id y `DeleteKey` del viejo —o al revés si se quiere
conservar el id—, **dos diálogos y ninguna atomicidad**. El CLI no tiene
comando de sustitución: `ReplaceCertificate` solo existe en la API
(`crates/custodio-cli/src/bus.rs`, sin llamada a ese método).

## 3. La contraseña del `.p12`

* **Viaja en claro**, como el tercer argumento (`s`) de `ImportP12`, junto a
  los bytes del fichero (`docs/api.md:162-164`). El CLI hace exactamente eso:
  `&(id, p12, password.expose_secret())` (`crates/custodio-cli/src/bus.rs:44`).
  No hay cifrado de sesión ni paso de descriptor.
* **Descifra el servicio**, con `p12-keystore`, y solo tras la aprobación de
  polkit (`crates/custodiod/src/dbus/import.rs:213-226`). El cliente no abre el
  fichero.
* En el servicio la contraseña pasa a un `SecretString` y se suelta en cuanto
  el descodificador termina (`crates/custodiod/src/dbus.rs:183-186`,
  `crates/custodiod/src/dbus/import.rs:225-226`). Los bytes del `.p12` siguen
  en el mensaje del bus, que el servicio no puede liberar antes
  (`crates/custodiod/src/dbus/import.rs:202-204`).
* El modelo de amenazas lo declara como límite: el `.p12` y su contraseña pasan
  por la sesión de la persona y, una vez, por la memoria del servicio; si el
  `.p12` original se queda en el disco, Custodio no protege nada
  (`docs/threat-model.md:110-111`).
* En el lado cliente, el CLI lee la contraseña solo de `/dev/tty` y guarda
  fichero y contraseña en memoria que se borra (`docs/decisions.md:72-76`,
  `crates/custodio-cli/src/lib.rs:93-100`). El journal nunca lleva contraseña,
  `.p12` ni certificado (`docs/audit.md:125-127`).

Inferencia, no medida: dentro del flatpak el mensaje cruza además
`xdg-dbus-proxy`, y quien pueda monitorizar el bus del sistema (root) ve la
contraseña. El modelo de amenazas deja fuera a root.

## 4. El diálogo de polkit

* Las cuatro acciones son `auth_self` en `allow_any`, `allow_inactive` y
  `allow_active`: la persona prueba que es ella, sin administrador y sin
  `_keep` (`data/com.rfirma.custodio.policy`).
* El servicio llama a `CheckAuthorization` con `AllowUserInteraction`, sujeto
  `system-bus-name` y **el mapa de detalles vacío**
  (`crates/custodiod/src/polkit.rs:87-98`). El diálogo enseña el mensaje fijo de
  la acción —por ejemplo, «Authentication is required to import a certificate
  and key into Custodio»— y nada del id, del certificado ni de quién llama.
* El fichero de política no trae traducciones: el texto sale en inglés.
* La llamada D-Bus **queda bloqueada mientras el diálogo está abierto**. `zbus`
  no pone plazo a las llamadas salvo que se le pida
  (`zbus-5.19.0/src/connection/builder.rs`, `method_timeout: None` por
  defecto), así que la interfaz necesita un estado de «esperando tu
  autenticación» y no un spinner con caducidad.
* Con la huella activada (`custodio setup fingerprint enable`) el mismo diálogo
  se contesta con el dedo (`docs/release-notes-v0.9.0.md`).

## 5. `ListKeys` frente al módulo PKCS#11

El módulo no sabe nada que `ListKeys` no le dé: es su única fuente
(`docs/api.md:106-107`). Lo que publica por objeto es id (como etiqueta y como
`CKA_ID`), certificado, titular, emisor y número de serie
(`crates/custodio-pkcs11/src/token.rs:113-126`). Diferencias:

| Dato | `ListKeys` | Módulo PKCS#11 |
| --- | --- | --- |
| Id, certificado DER | sí | sí |
| Tipo de clave (`rsa2048`, `ecdsa-p256`) | sí, como cadena | deducible de los atributos |
| **Clase de custodia** (`tpm`, `encrypted-tpm`, `encrypted-host`) | **sí** | **no** |
| Dueño | no: implícito | no: implícito |

* **La clase de custodia es lo único que solo da `ListKeys`**. Se lee del
  registro, sin abrir el TPM ni el servicio de credenciales
  (`docs/api.md:100-102`). Un valor desconocido se enseña tal cual, sin fallar
  (`docs/api.md:379-381`).
* **Ninguno de los dos da el dueño.** El dueño es el uid que el bus atribuye a
  la conexión; ningún método acepta ni devuelve un uid, y las claves de otro
  usuario ni se listan ni se distinguen de las inexistentes
  (`docs/api.md:340-351`). Tampoco se sabe qué programa importó una clave: dos
  programas del mismo usuario comparten las suyas.
* Aparte de `ListKeys`, `StateStorage` y `StateStorageReason` dicen si el
  directorio de estado está en un dispositivo cifrado, sin polkit
  (`docs/api.md:112-143`); un servicio anterior contesta `UnknownMethod` y el
  cliente no enseña nada.
* Firefox lee la lista del módulo al arrancar: tras importar o borrar hay que
  reiniciarlo (`docs/release-notes-v0.9.0.md`, «Firefox needs a restart»).

## 6. `custodio-client` o `zbus`

`custodio-client` (`crates/custodio-client/`) contiene el nombre del bus, la
ruta del objeto, `MAX_P12_LEN`, `MAX_CERT_LEN`, los nombres de error y el
`enum Kind` de la clase de custodia. **No tiene dependencias ni una sola
llamada D-Bus** (`crates/custodio-client/Cargo.toml`, `[dependencies]` vacío).
Le faltan los nombres de los métodos, las acciones de polkit, el límite de la
contraseña y la gramática del id. Las llamadas las escribe cada cliente: el CLI
con `Connection::call_method` de `zbus` (`crates/custodio-cli/src/bus.rs:39-99`).

En contra de depender de él:

* `publish = false` en el workspace (`Cargo.toml`, `[workspace.package]`): no
  está en crates.io. Sería una dependencia `git`, la primera de `Cargo.lock`, y
  arrastra `just flatpak-sources`.
* Ata rFirma a un tag de Custodio para ahorrarse copiar unas cadenas que la
  regla de compatibilidad promete no cambiar.

Lo que rFirma ya trae: `zbus` 5.19.0 en `rfirma-app/src-tauri/Cargo.lock`, por
`oo7` 0.5, `ashpd` y dos plugins de Tauri; `oo7` lo activa con la
característica `tokio`. No es dependencia directa: habría que declararla, sin
añadir ningún crate al árbol. El CLI de Custodio usa `zbus` 6, pero solo
`Connection::system`, `call_method` y `zbus::Error::MethodError`, que existen
en la 5. `rfirma-app/src-tauri/src/identity/adapters/keyring.rs:18-30` ya
resuelve cómo bloquear sobre el runtime de Tauri para una conexión D-Bus.

**Recomendación:** hablar D-Bus con el `zbus` del árbol, copiar las constantes
y tratar `docs/api.md` como el contrato. Las llamadas de detección van contra
`org.freedesktop.DBus` con el mismo `call_method`.

## 7. Qué promete la regla de compatibilidad

`docs/api.md:461-472` y `docs/audit.md:12-16`:

* Los nombres de método, argumento, error y acción documentados **conservan
  nombre y significado; pueden aparecer otros nuevos**.
* El cliente debe tratar **un error desconocido como fallo de la llamada** y
  **una clase de custodia desconocida como texto**.
* El texto de los mensajes no es contrato.
* Un método nuevo se detecta por `UnknownMethod` en un servicio anterior.

Lo que **no** promete:

* No habla de versiones: ni «0.9», ni «0.10», ni semver. No hay método ni
  propiedad para preguntar la versión; el único número es el `1` del nombre del
  bus.
* No excluye un cambio incompatible. Dice que, si llega, una copia vieja del
  módulo debe quedarse sin ranuras y dejar constancia en el journal, nunca dar
  una firma errónea (`docs/api.md:468-472`). El cliente tiene que deserializar
  estrictamente y dar por fallida una respuesta con otra firma.
* Solo cubre «lo que este documento promete», y `just api-contract` comprueba
  que documento, servicio y constantes coinciden hoy, no que no cambien
  (`docs/api.md:4-7`).

Precedentes: `WrongPassword` y `UnreadableP12` se añadieron después bajo la
regla, y un cliente que no los conozca los trata como `WrongPasswordOrBadP12`
(`docs/api.md:307`). Antes de la primera versión pública sí cambiaron firmas:
`ImportP12` pasó de `s` a `(ss)` y `ListKeys` de `a(ssay)` a `a(sssay)`
(`docs/decisions.md:214-220`). La 1.0 espera a una revisión externa
(`docs/decisions.md`, «First public release: v0.8.0»).

En resumen, entre la 0.9 y la 0.10 un cliente puede contar con que lo que usa
hoy sigue igual y con que habrá nombres nuevos; no con una garantía formal.

## Fuera de alcance

`Sign`, el transporte por socket de los snaps y las clases de custodia en
detalle: `docs/api.md`, secciones «Method `Sign`», «Socket transport» y
«Storage kinds».
