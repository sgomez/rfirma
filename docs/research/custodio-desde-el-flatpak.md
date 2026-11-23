# Custodio desde el flatpak de rFirma

Qué le cuesta al flatpak de rFirma usar un Custodio instalado en el anfitrión, para el
[issue #2263](https://github.com/sgomez/rfirma/issues/2263) del mapa
[#2258](https://github.com/sgomez/rfirma/issues/2258). Contra Custodio 0.9.0
([`sgomez/custodio`](https://github.com/sgomez/custodio), `905584b`); las rutas `docs/…`, `data/…`,
`crates/…` y `packaging/…` sin más prefijo son de ese repositorio.

Cada dato lleva su marca: **medido por Custodio** (sus hallazgos F67, F68 y F102), **medido aquí**
(esta máquina: Custodio 0.9.0 del `.deb`, flatpak 1.16.6, `org.freedesktop.Platform//25.08`, sin
construir ningún flatpak y sin ninguna llamada que abra polkit), **leído** (código o documentación
primaria) o **inferido**. La cuenta de la medición no tiene claves en Custodio, así que ninguna
salida lleva certificados.

## Veredicto

**El coste mínimo es una línea de manifiesto y un cliente D-Bus.** Con
`--system-talk-name=com.rfirma.Custodio1`, detectar, listar, firmar, instalar y borrar funcionan
desde el sandbox igual que en el anfitrión, porque todo son llamadas al bus del sistema con los
datos dentro del mensaje. Custodio ya lo documenta (`docs/api.md`, «From a flatpak») y ya lo ha
aceptado con un flatpak de prueba que detecta y firma (F102).

El módulo PKCS#11 del anfitrión **no entra** en el sandbox. Si rFirma sigue hablando con Custodio por
PKCS#11, el flatpak tiene que compilar el módulo de Custodio en su manifiesto, como hace con OpenSC
(ADR-0049), y aun así necesita el permiso del bus. El módulo solo lista y firma: instalar y borrar
son D-Bus en cualquier canal.

Lo que el sandbox cambia de verdad está fuera de Custodio: qué ficheros ve rFirma (el `.p12` original
y los almacenes NSS), y que no puede instalar el paquete ni ejecutar la orden `custodio`.

## 1. Qué necesita el flatpak

### El permiso del bus

- **Hoy el flatpak de rFirma no tiene bus del sistema.** Su manifiesto
  (`packaging/flatpak/me.sgomez.rfirma.yml`) no lleva `--system-talk-name` ni `--socket=system-bus`.
  **Leído** (`flatpak-metadata(5)`, «[System Bus Policy]»): sin esa política «flatpak does not make
  the system bus available». **Medido aquí** con el runtime 25.08 sin permisos:
  `DBUS_SYSTEM_BUS_ADDRESS` vacía, `/run/dbus` no existe y `gdbus --system` falla con
  `Could not connect: No such file or directory`. Es el paso 1 de la detección de `docs/api.md`: no hay
  bus, no se llega a preguntar por Custodio.
- **Con `--system-talk-name=com.rfirma.Custodio1`** («Allow the application to talk to the well known
  name NAME on the system bus», `flatpak-build-finish(1)`), flatpak arranca un `xdg-dbus-proxy` con
  `--filter --talk=com.rfirma.Custodio1` y monta su socket en `/run/dbus/system_bus_socket`
  (**leído**: `common/flatpak-run-dbus.c` de flatpak 1.16.1; F68 lee lo mismo). **Medido aquí**: la
  variable vale `unix:path=/run/dbus/system_bus_socket`, `NameHasOwner` contesta `(true,)` y
  `ListActivatableNames` devuelve exactamente dos nombres, `org.freedesktop.DBus` y
  `com.rfirma.Custodio1`. El resto del bus del sistema sigue oculto: una llamada a
  `org.freedesktop.PolicyKit1` desde dentro contesta `ServiceUnknown`.
- **Medido por Custodio (F68)**, con dbus-broker 37 y dbus-daemon 1.16.2: con `--talk`, cada paso de
  la detección da lo mismo que en el anfitrión, nombres de error incluidos. Sin él, «instalado»,
  «parado» y «no instalado» colapsan en «no instalado»: `NameHasOwner` es `false`, el nombre falta en
  `ListActivatableNames` y la llamada falla como `ServiceUnknown`, nunca `AccessDenied`.
- **Inferido:** si el permiso va en el manifiesto, la ambigüedad «no instalado o bloqueado» casi
  desaparece para rFirma, porque el permiso lo trae el paquete. Solo vuelve si la persona lo quita
  con `flatpak override`.

### El módulo PKCS#11

rFirma descubre a Custodio hoy por p11-kit: el `.deb` de Custodio instala
`/usr/share/p11-kit/modules/custodio.module`, que apunta a `/usr/lib/custodio/libcustodio_pkcs11.so`
(`data/custodio.module`, `packaging/nfpm.yaml`), y el backend de rFirma lee los `.module` de
`/usr/share/p11-kit/modules`, `/app/share/p11-kit/modules` (solo en el flatpak), `/etc/pkcs11/modules`
y `~/.config/pkcs11/modules` (`identity/adapters/pkcs11/p11kit.rs`, `configuration_directories`).

- **Medido aquí:** dentro del sandbox, `/usr/share/p11-kit/modules` y `/etc/pkcs11/modules` solo
  tienen `p11-kit-trust.module`; `/usr/lib/custodio` y `~/.config/pkcs11/modules` no existen. El
  `/usr` del sandbox es el del runtime, como ya decía el ADR-0049. **El módulo de Custodio del
  anfitrión es invisible para el flatpak**, con o sin permiso del bus.
- **Leído:** el módulo elige transporte por una sola variable. Con `SNAP_INSTANCE_NAME` definida usa
  el socket del snap; sin ella, `Connection::system()` de zbus
  (`crates/custodio-pkcs11/src/backend.rs`, `backend/socket.rs`). No mira nada de flatpak. Dentro del
  sandbox iría por el bus, es decir, por el proxy: **necesita el mismo `--system-talk-name`**.
- **Medido aquí:** el `.so` del anfitrión solo depende de `libc` y `libgcc_s` y no pide símbolos por
  encima de `GLIBC_2.34`; el runtime 25.08 trae glibc 2.42. Expuesto a mano con
  `--filesystem=host-os:ro` (`/run/host/usr/lib/custodio/…`), carga y contesta `CKR_OK` a
  `C_Initialize` y `C_GetSlotList` dentro del sandbox. Da cero slots, igual que en el anfitrión,
  porque la cuenta no tiene claves: **la lista y la firma por el módulo dentro del sandbox quedan sin
  medir**. `host-os` no es una opción de producto: expone todo el `/usr` del anfitrión y el
  descubrimiento de rFirma no mira ahí.
- **Inferido:** llevar el módulo dentro exige compilarlo en el manifiesto hacia `/app` con su
  `.module`, como OpenSC (ADR-0049); el descubrimiento actual lo encontraría sin tocar código.
  Custodio no publica sus crates (`publish = false`, EUPL-1.2), así que sería una fuente más del
  manifiesto con su propio árbol de cargo. Una copia del módulo que no se actualiza con el servicio
  es un caso que Custodio ya contempla: su regla de compatibilidad promete que un cambio
  incompatible deja al módulo viejo sin slots, nunca con una firma errónea (`docs/api.md`,
  «Compatibility rule»).
- La hoja de ruta de Custodio da por hecho este camino: «its flatpak ships the module with
  `--system-talk-name=com.rfirma.Custodio1`» (`docs/milestones.md`).

### Solo D-Bus

- **Leído:** el módulo solo usa `ListKeys` y `Sign`. `ImportP12`, `DeleteKey` y `ReplaceCertificate`
  existen solo como métodos del bus, y la orden `custodio` del anfitrión es su único cliente hoy.
  Todos llevan sus datos dentro del mensaje: `ImportP12` recibe los bytes del `.p12` (`ay`, hasta
  1 MiB) y la contraseña, no una ruta ni un descriptor. El servicio no necesita ver ningún fichero
  del sandbox.
- **Inferido:** con un cliente D-Bus propio, el flatpak no necesita el módulo para nada. Y como
  instalar y borrar son D-Bus también en el `.deb` y el `.rpm`, ese cliente existe de todos modos si
  rFirma es la interfaz gráfica de Custodio.

## 2. Polkit desde el sandbox y a quién identifica Custodio

- **El sandbox no habla con polkit ni le hace falta.** Quien pregunta es `custodiod`, en el anfitrión,
  y el diálogo lo pinta el agente de la sesión del anfitrión. **Medido aquí:** con solo el permiso de
  Custodio, `org.freedesktop.PolicyKit1` está oculto para la aplicación.
- **El sujeto es el proxy.** **Leído** (`crates/custodiod/src/polkit.rs`): en el bus, `custodiod`
  llama a `CheckAuthorization` con un sujeto `system-bus-name` cuyo nombre es el emisor de la llamada
  y con `AllowUserInteraction`. Para una aplicación en flatpak, ese emisor es la conexión de
  `xdg-dbus-proxy`. **Leído** (polkit 127, `src/polkit/polkitsystembusname.c`): polkit resuelve el
  nombre con `GetConnectionCredentials` y construye un `PolkitUnixProcess` con el `ProcessFD`, el uid
  y los grupos de esa conexión. No hay ningún tratamiento de flatpak: polkit no lee `/.flatpak-info`
  ni sabe qué aplicación hay detrás del proxy.
- **La sesión sale del uid.** **Leído** (`flatpak-run-dbus.c`): el proxy corre en el anfitrión, con el
  uid de la persona, dentro de un `bwrap` sin espacio de PID propio y dentro del scope
  `app-flatpak-<id>-<n>.scope` de `user@<uid>.service` (F67). **Leído**
  (`polkitbackendsessionmonitor-systemd.c`): un proceso que no está en un scope de sesión se asigna a
  la sesión gráfica de su uid (`sd_uid_get_display`). Las acciones de Custodio son `auth_self` para
  sesión activa, inactiva y cualquiera (`data/com.rfirma.custodio.policy`), así que el resultado no
  depende de esa asignación.
- **Medido por Custodio (F102)**, Fedora 44, GNOME sobre Wayland, polkit 127, flatpak 1.17.6: `Sign`
  desde el flatpak de prueba enseña el diálogo «Authentication is required to sign with a key held by
  Custodio», uno por llamada, y devuelve la firma.
- **Qué identifica Custodio:**

  | Dato | Valor para una llamada desde un flatpak | Fuente |
  | --- | --- | --- |
  | Dueño de las claves | El uid de la conexión del proxy, que es el de la persona | **Medido** (F102: `CUSTODIO_UID` igual a `id -u`) |
  | `CUSTODIO_PID` | El pid de `xdg-dbus-proxy`, no el de la aplicación | **Medido** (F102) |
  | `CUSTODIO_APP_ID` | El app-id, con `CUSTODIO_APP_ID_STATE=read`, sacado del nombre del scope del proxy | **Medido** (F102); mecanismo en F67 |
  | Autorización | No depende del app-id: es un registro, no una credencial | **Leído** (`docs/audit.md`, `docs/threat-model.md`) |

- **El app-id no autentica nada.** Cualquier proceso de la persona puede crear un scope
  `app-flatpak-*` y elegir el nombre (F67). Un flatpak arrancado sin gestor de usuario de systemd no
  tiene scope y sale como `none`.
- **Lo que el permiso concede.** Cualquier flatpak con ese `--system-talk-name` puede llamar a
  `ListKeys` sin diálogo —ve los certificados de la persona— y pedir firmas con diálogo. Es lo mismo
  que puede cualquier proceso del uid en el anfitrión (`docs/api.md`, «Ownership»): el sandbox no
  añade ni quita nada al modelo de Custodio. Las fugas del sandbox y los fallos de `xdg-dbus-proxy`
  están fuera de su modelo de amenazas.
- **Sin medir:** el diálogo desde un flatpak en KDE y en otros escritorios, y con dos sesiones
  gráficas del mismo uid.

## 3. Qué mide ya `packaging/flatpak/com.rfirma.CustodioTest.json`

Es un flatpak de prueba sobre `org.freedesktop.Platform` 25.08 cuyo único permiso es
`--system-talk-name=com.rfirma.Custodio1` y cuya orden ejecuta con `gdbus` los dos primeros pasos de
la detección (`NameHasOwner` y `ListActivatableNames`). Es la aceptación 15 del M3 de Custodio
(`docs/manual-acceptance.md`, §17), pasada a mano en F102:

| Medido con él | Resultado |
| --- | --- |
| Detección dentro del sandbox | `(true,)` y el nombre en la lista |
| `Sign` desde el sandbox | Diálogo de `com.rfirma.custodio.sign` en cada llamada; 64 bytes de firma |
| Diario | app-id leído, uid de la persona, pid del proxy |
| Permisos efectivos | Solo `com.rfirma.Custodio1=talk` |

Lo que **no** mide: `ListKeys` con claves, `ImportP12`, `DeleteKey` y `ReplaceCertificate` desde el
sandbox (la clave de la prueba se importó con `custodio import` en el anfitrión); el módulo PKCS#11
dentro de un flatpak; una aplicación gráfica; un escritorio que no sea GNOME. El runtime no trae
`busctl`, solo `gdbus` y `dbus-send`.

**Medido aquí**, además: `ListKeys` y `StateStorage` atraviesan el proxy sin diálogo y contestan (una
lista vacía, y la clase de almacenamiento del anfitrión).

## 4. Qué cambia dentro del sandbox

| Operación | Fuera del sandbox | Dentro, con `--system-talk-name` | Estado |
| --- | --- | --- | --- |
| Detectar | Pasos de `docs/api.md` en el bus, o el `.module` de p11-kit | Los mismos pasos por el proxy, con el mismo resultado. Por p11-kit no: el `.module` del anfitrión no se ve | Medido (F68, F102, aquí) |
| Listar | `ListKeys`, sin diálogo | Igual; el dueño es el uid del proxy | Medido aquí con lista vacía; con claves, inferido |
| Firmar | `Sign`, un diálogo por firma | Igual; en el diario, el pid es el del proxy y queda el app-id | Medido (F102) por D-Bus; por el módulo, sin medir |
| Instalar un `.p12` en Custodio | `ImportP12` con los bytes y la contraseña | Igual: nada viaja como ruta | Inferido |
| Borrar de Custodio | `DeleteKey` | Igual | Inferido |
| Borrar el `.p12` original | `unlink` | Solo si el fichero está bajo `--filesystem=xdg-documents`. Uno elegido con el selector fuera de ahí llega por el portal de documentos, que concede lectura y escritura pero no `delete` | Leído (`xdp-documents.c` y `file-chooser.c` de xdg-desktop-portal 1.20.3); sin medir |
| Migrar desde NSS | Lee el almacén, extrae la clave, `ImportP12`, borra la copia | El tramo de Custodio no cambia. Cambia qué almacenes se ven: solo los de las rutas `--filesystem` del manifiesto, y el Almacén de rFirma del flatpak, que es otro distinto del que usa el `.deb` | Inferido |
| Instalar Custodio | Paquete del sistema | Imposible: solo cabe decir cómo instalarlo | Leído |
| Ejecutar `custodio` (`setup browsers`, `doctor`, `setup fingerprint`) | Orden del anfitrión | No está en el sandbox, y lanzarla exigiría hablar con `org.freedesktop.Flatpak`, que es salir del sandbox | Inferido |

Dos matices:

- **Nada deja de ser posible en lo que es de Custodio.** Lo que se pierde es de ficheros: borrar el
  original cuando llega por el portal, y los almacenes NSS fuera de las rutas concedidas.
- **Sin el permiso, el flatpak no ve a Custodio de ninguna forma**: ni bus ni módulo. Quien tenga
  Custodio en el anfitrión ve en el flatpak lo mismo que quien no lo tiene.

## Sin medir

- `ImportP12`, `DeleteKey` y `ReplaceCertificate` desde un sandbox, y `ListKeys` con claves.
- El módulo de Custodio compilado en el manifiesto de rFirma y descubierto por `/app`.
- El diálogo de polkit desde un flatpak fuera de GNOME.
- El borrado de un `.p12` recibido por el portal de documentos.

## Fuentes

- Custodio: `docs/api.md` («Detection», «From a flatpak», «Socket transport», «Polkit actions»,
  «Ownership», «What is journalled», «Compatibility rule»), `docs/audit.md` («Flatpak app-id»),
  `docs/threat-model.md`, `docs/findings/F67.md`, `F68.md`, `F102.md`, `docs/milestones.md`,
  `docs/manual-acceptance.md` §17, `packaging/flatpak/com.rfirma.CustodioTest.json`,
  `crates/custodiod/src/polkit.rs`, `crates/custodio-pkcs11/src/backend.rs`,
  `data/custodio.module`, `data/com.rfirma.custodio.policy`.
- flatpak: [`flatpak-build-finish(1)` y `flatpak-metadata(5)`](https://docs.flatpak.org/en/latest/flatpak-command-reference.html);
  [`common/flatpak-run-dbus.c`](https://github.com/flatpak/flatpak/blob/1.16.1/common/flatpak-run-dbus.c).
- polkit: [interfaz `org.freedesktop.PolicyKit1.Authority`](https://www.freedesktop.org/software/polkit/docs/latest/eggdbus-interface-org.freedesktop.PolicyKit1.Authority.html)
  (sujeto `system-bus-name`, `AllowUserInteraction`);
  [`polkitsystembusname.c`](https://github.com/polkit-org/polkit/blob/127/src/polkit/polkitsystembusname.c);
  [`polkitbackendsessionmonitor-systemd.c`](https://github.com/polkit-org/polkit/blob/127/src/polkitbackend/polkitbackendsessionmonitor-systemd.c).
- xdg-desktop-portal 1.20.3: [`src/xdp-documents.c`](https://github.com/flatpak/xdg-desktop-portal/blob/1.20.3/src/xdp-documents.c),
  [`src/file-chooser.c`](https://github.com/flatpak/xdg-desktop-portal/blob/1.20.3/src/file-chooser.c).
- rFirma: `packaging/flatpak/me.sgomez.rfirma.yml`, ADR-0004, ADR-0034, ADR-0049,
  `rfirma-app/src-tauri/src/identity/adapters/pkcs11/p11kit.rs` y `stores.rs`,
  [`arrastre-bajo-el-sandbox.md`](arrastre-bajo-el-sandbox.md), [`dnie-en-flatpak.md`](dnie-en-flatpak.md).
