# Qué hace hoy rFirma con Custodio instalado

Sondeo del [#2259](https://github.com/sgomez/rfirma/issues/2259), hijo del mapa
[#2258](https://github.com/sgomez/rfirma/issues/2258).

**Respuesta corta.** Una clave de Custodio sale como una **tarjeta** más, con el
titular del certificado en la fila y el identificador de la clave como alias y
como etiqueta del token. rFirma no le pide PIN: la única pregunta es el diálogo
de polkit que abre Custodio en cada firma. Con el código de `main`, RSA 2048 y
P-256 firman por los tres caminos; con la 0.17.0 publicada, P-256 sigue fallando
en la ventana principal. Una aprobación denegada y un polkit sin agente son
indistinguibles para rFirma: las dos acaban en la situación `unknown` («Algo ha
fallado») y, hacia la sede, en `SAF_08`. Una clave importada con rFirma abierto
no aparece al recuperar el foco: hace falta volver a buscar.

## Fuentes y método

Todo sale de leer el código; no se ha firmado ni importado nada.

* rFirma: `main` en `edf810d6`, posterior al tag `v0.17.0`.
* Custodio: tag `v0.9.0`. `crates/custodio-pkcs11` y
  `crates/custodiod/src/polkit.rs` no cambian entre el tag y el checkout leído.
* Máquina: Custodio 0.9.0 y rFirma 0.17.0 instalados desde paquete. `custodio
  list` no devuelve ninguna clave; `custodio doctor` da polkit, lector de huella
  y registro en orden; `p11-kit list-modules` enseña el módulo `custodio` sin
  ranuras.

Cada afirmación lleva una marca: **[leído]** si está en el código citado,
**[inferido]** si se deduce de él sin que una línea lo diga, **[medido por
Custodio]** si viene de sus notas de aceptación (`docs/findings/M01-acceptance.md`
y `F33.md`, hechas con la 0.17.0 de rFirma y el paquete 0.1.0 de Custodio).

## 1. Clase de almacén y nombre

* **Descubrimiento.** rFirma lee `/usr/share/p11-kit/modules/custodio.module`,
  que no lleva `enable-in`, `disable-in` ni `trust-policy: yes`, y carga
  `/usr/lib/custodio/libcustodio_pkcs11.so`
  (`identity/adapters/pkcs11/p11kit.rs`, `stores.rs::from_environment`).
  **[leído]** La lista de almacenes se calcula una vez, al arrancar
  (`lib.rs`, `desktop_stores()`): instalar Custodio con rFirma abierto exige
  reiniciar rFirma. **[leído]**
* **Clase.** `Store::module(ruta)` sin init args es `StoreClass::Card`
  (`identity/domain/store.rs::class`). No hay nada que distinga a Custodio de
  una tarjeta física ni de SoftHSM. **[leído]**
* **Lo que enseña el módulo.** Un token por clave. Etiqueta del token, `CKA_LABEL`
  y `CKA_ID` del certificado y de la clave: el identificador de la clave.
  Modelo `Custodio key`, descripción de la ranura `Custodio key <id>`, banderas
  del token `CKF_TOKEN_INITIALIZED | CKF_WRITE_PROTECTED`
  (`custodio-pkcs11/src/ffi.rs`, `token.rs`). **[leído]**
* **Lo que enseña rFirma.** En la ventana, la fila lleva el titular leído del
  certificado y la marca de almacén «Tarjeta» (`StoreMarkView::Card`,
  `status.storeBrands.card`). En la línea de órdenes, el alias es el
  identificador de la clave (`json_output.rs`) y el selector de terminal lo
  describe como `tarjeta «<id>»` (`certtui.rs`). **[leído]**

Consecuencias de ser «tarjeta», todas **[inferidas]** del código que trata esa
clase:

* Si el mismo certificado está también en Firefox o en el Almacén de rFirma, la
  copia de Custodio es la que firma: `StoreClass::Card` tiene la preferencia más
  alta (`store.rs::preference`, `copies.rs`).
* El diálogo de progreso dice «Firmando en la tarjeta» y «No retires la tarjeta
  hasta que termine» mientras está abierto el diálogo de polkit
  (`SigningProgressDialog.tsx`).
* Al cambiar un lector, cualquier certificado de un almacén de clase tarjeta
  cuenta como tarjeta lista (`readers.rs::ready_card_among`): con una clave en
  Custodio, el panel de lectores puede anunciar una tarjeta que no hay.
* La etiqueta del token son 32 bytes y un identificador de Custodio admite hasta
  59 (`docs/api.md`). `padded` corta sin avisar, y rFirma localiza la ranura por
  esa etiqueta (`session.rs::slot_of`): dos identificadores con los mismos 32
  primeros bytes llevan a la primera ranura, donde la búsqueda por `CKA_ID` no
  encuentra la clave de la segunda (`certificateNotFound`).

En el flatpak, Custodio no se ve: el manifiesto no concede `/usr` del anfitrión
ni el bus del sistema (`packaging/flatpak/me.sgomez.rfirma.yml`). **[inferido]**

## 2. PIN

No se pide, por ninguno de los tres caminos. **[leído]**

* El token no declara `CKF_LOGIN_REQUIRED` ni
  `CKF_PROTECTED_AUTHENTICATION_PATH`, así que `StoreSecret::of_token` da
  `NotNeeded` (`identity/domain/secret.rs`, `pkcs11/mod.rs::store_secret`).
* La ventana principal, el trámite de sede y la línea de órdenes solo abren el
  diálogo del secreto con `TypedOnScreen` (`signing/adapters/prompted_secret.rs`,
  `desktop/adapters/site_window_picker.rs`, `desktop/adapters/terminal.rs`).
* En `main`, `logged_in` abre la sesión sin `C_Login` cuando el token no lo
  exige. La 0.17.0 sí llama a `C_Login` con el secreto vacío, y Custodio 0.9.0
  lo acepta con `CKR_OK` sin leerlo (`ffi/login.rs`).
* La clave declara `CKA_ALWAYS_AUTHENTICATE = false`: rFirma hace un `C_Sign`
  simple, sin login de contexto.
* Al listar tampoco hay login: las claves privadas son visibles sin sesión y se
  emparejan por `CKA_ID` (`listing.rs::signable_certificates`).

La autorización es de Custodio: `Sign` pregunta a polkit en cada llamada y no
guarda nada (`docs/api.md`, «Polkit actions»). Un lote de N firmas son N
diálogos. **[leído; el segundo diálogo, medido por Custodio]**

## 3. RSA 2048 y P-256 por los tres caminos

Custodio 0.9.0 ofrece, para RSA, `CKM_RSA_PKCS`, `CKM_RSA_PKCS_PSS` y los
compuestos `CKM_SHA{256,384,512}_RSA_PKCS`; para P-256, `CKM_ECDSA` y
`CKM_ECDSA_SHA{256,384,512}` (`module/mechanism.rs`). rFirma pide primero el
compuesto del algoritmo y lo encuentra en los dos casos
(`pkcs11/mechanism.rs::the_slot_offers`); la firma P-256 vuelve como `r || s` y
rFirma la reempaqueta en DER. **[leído]**

| | rFirma 0.17.0 (publicada) | rFirma `main` |
| --- | --- | --- |
| RSA 2048, ventana principal | Firma **[medido por Custodio]** | Firma **[inferido]** |
| RSA 2048, sede | Firma **[inferido]** | Firma **[inferido]** |
| RSA 2048, línea de órdenes | Sin medir | Firma **[inferido]** |
| P-256, ventana principal | **Falla**: `mechanismNotOffered` **[medido por Custodio]** | Firma **[inferido]** |
| P-256, sede (PAdES) | Firma **[medido por Custodio]** | Firma **[inferido]** |
| P-256, línea de órdenes | Sin medir | Firma **[inferido]** |

El fallo de F33 tiene causa conocida y ya está corregido en `main`: la 0.17.0
fijaba `SHA256withRSA` en la ventana principal
(`signing/application/cycle.rs::ALGORITHM` en el tag); desde `329c8fae`, la
ventana compone el algoritmo con la clase de clave del certificado
(`signing/application/session.rs::main_window_algorithm`), igual que la sede
(`site/adapters/desk.rs`) y la línea de órdenes (`desktop/adapters/terminal.rs`).
**[leído]** Ese commit no está en ningún tag: quien instale hoy el paquete
publicado sigue viendo el fallo.

Los dos arreglos que M01 pidió a rFirma (`5117853c`) tampoco están en un tag,
pero Custodio 0.9.0 ya no los necesita: ofrece los mecanismos compuestos y
acepta `C_Login`.

## 4. Aprobación denegada y polkit sin agente

La cadena, de abajo arriba: **[leído]**

1. `custodiod` devuelve `PolkitDenied` si polkit contesta «no autorizado» y
   `AuthorizationUnavailable` si no consigue preguntarle
   (`custodiod/src/polkit.rs`, `dbus.rs::authorize_and_sign`).
2. El módulo reduce las dos a `BackendError::Denied` (`backend.rs::error_for_name`)
   y `C_Sign` devuelve **`CKR_FUNCTION_FAILED`** (`module/signing.rs::sign_with`).
3. rFirma no clasifica ese código: `classify` lo deja en `Situation::Unknown`
   (`identity/domain/error.rs`).
4. `Unknown` es la situación `unknown` en la ventana —«No se ha podido firmar» /
   «Algo ha fallado. Vuelve a intentarlo…», con `CKR_FUNCTION_FAILED (C_Sign)`
   en el detalle técnico— y `SAF_08` (`ERROR_CANNOT_ACCESS_KEYSTORE`) hacia la
   sede (`identity/adapters/failures.rs`, `signing/adapters/failures.rs`). En la
   línea de órdenes sale el detalle crudo (`terminal.rs`).

Por tanto: **denegar y no tener agente dan el mismo error en rFirma**, y ninguno
dice «cancelado» ni «no autorizado». El servicio caído o un fallo del TPM dan
`CKR_DEVICE_ERROR`, que cae en la misma situación `unknown`.

Sin agente de polkit, lo más probable es que polkit conteste «no autorizado,
requiere autenticación» y `custodiod` lo cuente como `PolkitDenied`: `interpret`
solo mira `is_authorized`. **[inferido]** `AuthorizationUnavailable` queda para
un `polkitd` inalcanzable.

Dos detalles más, **[leídos]**:

* Dentro de un ciclo o de un lote, el primer `C_Sign` fallido corta el ámbito
  (`pkcs11/one_login.rs::within`): las firmas que quedan fallan con el mismo
  error sin llegar a Custodio, así que no hay más diálogos.
* Mientras el diálogo de polkit está abierto, `C_Sign` bloquea con el turno del
  token cogido (`with_token_turn`): cualquier listado espera a que termine.

**Discrepancia con F33.** Custodio anotó que, en la sede y con la 0.17.0,
cancelar devolvió `AOCancelledOperationException` a la página, que es `CANCEL` y
no `SAF_08`. El código explica las dos cosas: el rechazo `SAF_08` se enseña en
la ventana de sede, y cerrarla sin rechazo pendiente contesta `CANCEL`
(`site/application/errand/closing.rs`). Qué llega a la página en cada caso no se
puede decidir leyendo.

## 5. Clave importada con rFirma abierto

* El módulo vuelve a pedir `ListKeys` en cada `C_GetSlotList`
  (`module.rs::slot_list`), y rFirma llama a `C_GetSlotList` en cada listado y
  antes de cada firma (`session.rs::usable_slots`, `slot_of`). El contexto
  cacheado del módulo no estorba. **[leído]**
* Pero la ventana, al recuperar el foco, solo vuelve a abrir los almacenes que
  **no** son de tarjeta y toma las tarjetas del último listado
  (`useCertificateListing.ts`, `readers.rs::relisted_other_than_cards`,
  ADR-0048). Una clave importada con `custodio import` desde un terminal **no
  aparece al volver a rFirma**. **[leído]**
* Aparece con «volver a buscar» (listado completo), con cualquier cambio de un
  lector de tarjetas (se relistan los almacenes de clase tarjeta) o al reiniciar.
  **[leído]** La línea de órdenes y cada trámite de sede que liste de nuevo la
  ven siempre. **[inferido]**
* Lo mismo al revés: una clave borrada sigue en la lista hasta el siguiente
  listado completo, y firmar con ella da `tokenAbsent` («no hay ningún token
  etiquetado…»). **[inferido]**
* Las ranuras son índices sobre las claves ordenadas por identificador, así que
  se renumeran al importar o borrar. rFirma no guarda el número: busca la ranura
  por etiqueta en cada operación. **[leído]**
* Si el servicio no responde, el módulo devuelve cero ranuras en vez de un error
  (`slot_list`): las claves desaparecen de la lista sin aviso. **[leído]**

## Pendiente de medir por una persona

Cada punto abre un diálogo de polkit o depende del escritorio.

1. P-256 en la ventana principal con una compilación de `main`: que firma y que
   el PDF valida.
2. RSA 2048 y P-256 por la línea de órdenes (`rfirma sign … -alias <id>`).
3. Qué recibe la página de la sede al denegar: `SAF_08` o `CANCEL`, y si depende
   de cerrar la ventana de sede.
4. Polkit sin agente (sesión sin escritorio, SSH): si `custodiod` contesta
   `PolkitDenied` o `AuthorizationUnavailable`, y cuánto tarda.
5. Cuánto espera el diálogo de polkit sin respuesta, y si algún plazo del lado
   de rFirma o de la sede vence antes.
6. El panel de lectores con una clave en Custodio y un lector vacío.
7. La clave importada con rFirma abierto: que no aparece al recuperar el foco y
   sí con «volver a buscar».
8. Un lote de sede con varias firmas: un diálogo por firma, y que denegar una
   corta las demás.
9. El mismo certificado en Custodio y en Firefox: cuál firma.
