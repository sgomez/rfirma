# Sacar una clave de un almacén NSS para llevarla a Custodio

Investigación del [#2262](https://github.com/sgomez/rfirma/issues/2262), hija del mapa
[#2258](https://github.com/sgomez/rfirma/issues/2258). Parte de
`docs/research/p12-en-almacen-nss.md` (cómo entra un `.p12` en una base NSS) y de
`docs/research/rutas-de-firefox-y-nss.md` (dónde están los perfiles), y responde a lo
contrario: cómo sale la clave para entregársela a `ImportP12` de Custodio.

**Respuesta corta.** La clave sale por la API de exportación de PKCS#12 de `libsmime3.so`,
la gemela de la que rFirma ya usa para importar: el `.p12` se construye en memoria, cifrado
con una contraseña que genera rFirma, y no toca el disco. El analizador de Custodio 0.9.0
lo acepta tal cual, con RSA 2048 y con P-256. `pk12util -o` hace lo mismo con un fichero y
dos contraseñas de por medio, y `C_WrapKey` a secas no produce nada que Custodio admita.
La contraseña maestra de Firefox hay que pedirla siempre; sin ella no sale nada, y cuando
no la hay la clave del perfil está, a efectos prácticos, en claro. Con el perfil abierto se
puede exportar y borrar, pero el navegador no se entera hasta que se reinicia. El borrado
quita la clave de `key4.db` —con el SQLite de Ubuntu y de Fedora, a ceros—, pero no se
puede prometer que no quede en el disco. El snap de Firefox no cambia nada.

Todo se ha medido con bases NSS de usar y tirar y claves autogeneradas. Ningún perfil real
de Firefox ni el Almacén de rFirma de la máquina intervienen, y a Custodio no se le ha
llamado: su analizador se ha ejecutado suelto, sin servicio ni D-Bus.

---

## El entorno

- Ubuntu 26.04, `libnss3` y `libnss3-tools` 2:3.120-1ubuntu2.2, SQLite 3.46.1 del sistema.
- Firefox 161.0 en `/usr/lib/firefox`, con su propia NSS (3.133) y su propio
  `libmozsqlite3.so`. No se ha arrancado.
- Custodio 0.9.0: `custodiod::import::parse_p12`, llamada desde un binario desechable.
- Claves: una RSA 2048 y una P-256 autofirmadas con `openssl`, metidas con `pk12util -i` en
  tres bases: una con contraseña, otra sin ella (`certutil -N --empty-password`) y otra
  creada con las bibliotecas de Firefox (`LD_LIBRARY_PATH=/usr/lib/firefox`).
- El kit de la FNMT solo se ha mirado para saber qué claves trae: todos sus `.p12` son
  RSA 2048 o P-256, los dos tipos que Custodio admite.

Las fuentes de NSS se citan en el tag `NSS_3_120_RTM`.

---

## 1. Los tres caminos

### 1.1 Lo que tienen en común

Los tres acaban en el mismo sitio: `C_WrapKey` de `libsoftokn3.so`, cargado **en el proceso
que exporta**. Lo que hace con una clave privada (`lib/softoken/pkcs11c.c`, `NSC_WrapKey`,
caso `CKO_PRIVATE_KEY`) es:

1. `sftk_PackagePrivateKey` lee la clave de `key4.db`, la descifra con la clave derivada de
   la contraseña del almacén y monta un PKCS#8 **en claro** en el montón de softoken.
2. `NSC_Encrypt` lo cifra con la clave de envoltura.
3. `SECITEM_ZfreeItem(bpki, PR_TRUE)` pone el PKCS#8 a ceros y lo libera.

La clave en claro existe, por tanto, **solo en la memoria del proceso que exporta y durante
esa llamada**. Es lo leído en el código, no medido: no se ha volcado la memoria. No es una
exposición nueva: softoken descifra la clave igual en cada firma que rFirma hace hoy con el
Almacén de rFirma o con un perfil de Firefox.

Los atributos no estorban ni protegen. Medido sobre claves importadas de un `.p12` y sobre
una generada dentro con `certutil -S`:

| | `CKA_SENSITIVE` | `CKA_EXTRACTABLE` | `CKA_NEVER_EXTRACTABLE` |
|---|---|---|---|
| importada de un `.p12` | 1 | 1 | 0 |
| generada en el almacén | 1 | 1 | 0 |

`CKA_SENSITIVE=1` impide leer el valor directamente (`C_GetAttributeValue` de
`CKA_PRIVATE_EXPONENT` o `CKA_VALUE` falla, y con él `PK11_ExportDERPrivateKeyInfo`), pero
`CKA_EXTRACTABLE=1` deja envolverla con cualquier clave. softoken pone
`CKA_EXTRACTABLE` a cierto por omisión (`lib/softoken/pkcs11.c`, `sftk_defaultAttribute`).

### 1.2 `pk12util -o`

```
$ pk12util -o out/rsa.p12 -n prueba-rsa -d sql:dbpw -k dbpin.txt -w p12pw.txt
pk12util: PKCS12 EXPORT SUCCESSFUL
```

Medido:

- **El `.p12` es un fichero.** Lo crea con modo `0600` y no escribe ningún temporal
  (`strace`: aparte de las dos bases, un solo `openat(..., O_RDWR|O_CREAT|O_TRUNC, 0600)`).
  Vive hasta que alguien lo borre. En `$XDG_RUNTIME_DIR` (tmpfs, `0700`) no llega al disco.
- **Por una tubería no sirve.** Con `-o /dev/stdout` el aviso `PKCS12 EXPORT SUCCESSFUL`
  sale por la misma salida, pegado detrás del `.p12`, y el analizador de Custodio rechaza
  el resultado (`Unreadable`).
- **Dos contraseñas cruzan la frontera del proceso**: la del almacén y la del `.p12`. Con
  `-K` y `-W` quedan en `/proc/<pid>/cmdline` mientras dura; con `-k` y `-w`, en dos
  ficheros más.
- Con el PIN del almacén equivocado no escribe nada (`rc=13`).
- En el `.deb` y el `.rpm` sería una dependencia nueva (`libnss3-tools`, `nss-tools`); lo
  que ya dijo `p12-en-almacen-nss.md` del camino (2) vale igual aquí.

### 1.3 La API de PKCS#12 de `libsmime3.so`

Las mismas llamadas que hace `pk12util` (`cmd/pk12util/pk12util.c`,
`P12U_ExportPKCS12Object`), abriendo el almacén como ya lo abre
`identity/adapters/pkcs11/nss.rs`:

```c
NSS_NoDB_Init(NULL);
slot = SECMOD_OpenUserDB("configDir='sql:<dir>' ... flags=readWrite");
PK11_CheckUserPassword(slot, pin);                  /* si PK11_NeedLogin(slot) */
PORT_SetUCS2_ASCIIConversionFunction(conversion);   /* sin esto, SEC_PKCS12Encode falla */
cx = SEC_PKCS12CreateExportContext(NULL, NULL, slot, NULL);
SEC_PKCS12AddPasswordIntegrity(cx, &pw, SEC_OID_SHA256);
key_safe  = SEC_PKCS12CreateUnencryptedSafe(cx);
cert_safe = SEC_PKCS12CreatePasswordPrivSafe(cx, &pw, SEC_OID_AES_128_CBC);
SEC_PKCS12AddCertOrChainAndKey(cx, cert_safe, NULL, cert, CERT_GetDefaultCertDB(),
                               key_safe, NULL, PR_TRUE, &pw, SEC_OID_AES_256_CBC, PR_FALSE);
SEC_PKCS12Encode(cx, write_to_buffer, buffer);      /* el .p12 sale por un callback */
SEC_PKCS12DestroyExportContext(cx);
```

Medido:

- **El `.p12` no toca el disco.** Sale a trozos por el callback de `SEC_PKCS12Encode`;
  bajo `strace` el proceso no abre para escribir más que las dos bases del almacén.
- **Sale cifrado**, y es el mismo que escribe `pk12util`: bolsa de clave con PBES2, PBKDF2
  y AES-256-CBC; certificado con AES-128-CBC; MAC HMAC-SHA-256; 600 000 iteraciones;
  codificación BER de longitud indefinida. Exportar tarda 0,3 s.
- **La clave que sale es la que entró**: la clave pública del `.p12` exportado coincide con
  la original, en RSA y en P-256.
- **Custodio lo acepta.** `parse_p12` devuelve `Ok` para los `.p12` de `pk12util` y los de
  la API, RSA 2048 y P-256, y también para el exportado desde la base que creó la NSS de
  Firefox. Custodio ya reescribe el BER de NSS (`crates/custodiod/src/import/ber.rs`) y
  tiene un `.p12` de `pk12util -o` entre sus pruebas (`tests/fixtures/gen.sh`).
- **La contraseña es de un solo uso y la pone rFirma**: aleatoria, nunca la ve la persona,
  y el límite de `ImportP12` son 1024 bytes.
- **Coste de empaquetado, cero**: todos los símbolos están en las bibliotecas que rFirma ya
  carga (`SEC_PKCS12*` en `libsmime3.so`; `PORT_*` se resuelve desde `libnss3.so`).

Dos trampas que solo salen midiendo:

- **Sin registrar la función de conversión, `SEC_PKCS12Encode` falla con el error a cero.**
  La contraseña se pasa en UTF-8 sin el cero final —al revés que al importar, que quiere
  `BMPString`— y la biblioteca la convierte con la función que registra quien llama.
  `pk12util` registra la suya; Firefox, una que delega en `PORT_UCS2_UTF8Conversion`, que
  es la que se ha medido, también con una contraseña con «ñ» y «€».
- **`SEC_PKCS12AddCertAndKey` mete la cadena de CA**; la variante `…OrChain…` con el último
  argumento a `PR_FALSE` exporta solo el certificado de firma, que es lo que `ImportP12`
  guarda. No se ha medido qué hace Custodio con un `.p12` con cadena.

Con este camino, la clave existe:

| Dónde | En qué forma | Cuánto |
|---|---|---|
| montón de softoken, proceso de rFirma | PKCS#8 en claro | la llamada a `C_WrapKey` |
| memoria de rFirma | `.p12` cifrado y su contraseña | hasta que `ImportP12` responde |
| bus del sistema y memoria de `custodiod` | `.p12` cifrado y su contraseña; en `custodiod`, la clave en claro una vez | la llamada (`docs/threat-model.md` de Custodio, «Import») |
| disco | nada | — |

### 1.4 PKCS#11 a secas, con `C_WrapKey`

Medido: envolver la clave con una AES cuyo valor conoce quien llama
(`PK11_ImportSymKey` + `PK11_WrapPrivKey`, `CKM_AES_CBC_PAD`) funciona, y al descifrar lo
envuelto sale el PKCS#8 en claro de la misma clave. Es decir, **el softoken entrega la
clave en claro a cualquier proceso que tenga la contraseña del almacén**.

Para rFirma este camino no lleva a ningún sitio:

- Custodio solo admite un `.p12` con contraseña (`ImportP12` en su `docs/api.md`); ni
  PKCS#8 ni una clave envuelta.
- Envolver con una clave PBE da el `EncryptedPrivateKeyInfo`, pero el contenedor PKCS#12
  —las bolsas y el MAC— habría que montarlo en Rust: la criptografía propia que
  `p12-en-almacen-nss.md` ya descartó.
- Envolver con una clave conocida deja la clave privada en claro en memoria de Rust.

La API de `libsmime3.so` hace el mismo `C_WrapKey` por dentro
(`lib/pkcs12/p12e.c`, `SEC_PKCS12AddKeyForCert` → `PK11_ExportEncryptedPrivateKeyInfoV2`
→ `C_WrapKey` en `lib/pk11wrap/pk11akey.c`) y además monta el contenedor.

---

## 2. La contraseña maestra de Firefox

Medido sobre las bases de prueba:

- **Con contraseña**, `PK11_NeedLogin` es 1 y sin ella no sale nada: `pk12util` falla con
  `SEC_ERROR_BAD_PASSWORD` y no escribe el fichero. No hay atajo por ningún camino.
- **La sesión es de cada proceso.** Con otro proceso autenticado sobre la misma base, uno
  nuevo sin contraseña sigue sin poder exportar. Que Firefox esté abierto y desbloqueado no
  le da nada a rFirma: la contraseña hay que pedírsela a la persona.
- **Sin contraseña**, `PK11_NeedLogin` es 0 y la exportación no pide ningún secreto.

Leído (`lib/softoken/sftkpwd.c`, `sftkdb_finishPasswordCheck`): con la contraseña vacía,
softoken deriva la clave que cifra `key4.db` con **una** iteración de PBKDF2; con
contraseña, con 10 000 (confirmado en los metadatos de las bases de prueba). Un perfil sin
contraseña maestra guarda la clave cifrada con un secreto que cualquiera puede calcular:
quien copia el fichero tiene la clave.

No se ha medido un perfil en modo FIPS ni uno con la contraseña maestra en una NSS
anterior a la del sistema.

---

## 3. El perfil abierto por el navegador

Medido con dos procesos de NSS sobre la misma base —uno que la abre, se autentica, firma y
espera, haciendo de navegador; otro que exporta y borra—, **no con Firefox**:

- Exportar con la base abierta por otro funciona.
- Borrar con la base abierta por otro funciona.
- El proceso que la tenía abierta **sigue viendo el certificado** en su listado, y firmar
  le falla: `SEC_ERROR_BAD_DATA` al buscar la clave de nuevo y `SEC_ERROR_INVALID_KEY` con
  el asa que ya tenía.

Las bases `cert9.db` y `key4.db` son SQLite precisamente para que varios procesos las
compartan ([NSS Shared DB](https://wiki.mozilla.org/NSS_Shared_DB)), y softoken reintenta
cuando la encuentra ocupada (`lib/softoken/sdb.c`, `SDB_SQLITE_BUSY_TIMEOUT`). Lo que no
se comparte es la caché de certificados de cada proceso.

Para Firefox eso se traduce en que, tras migrar con el navegador abierto, el certificado
seguirá en su diálogo hasta que se reinicie y elegirlo fallará. Es una inferencia: Firefox
trae su propia NSS y no se ha medido con él. Coincide con lo que Custodio ya pide tras
importar una clave: reiniciar Firefox.

---

## 4. Borrar la clave de NSS

**Borrar, sí.** `PK11_DeleteTokenCertAndKey` —lo que ya hace
`identity/adapters/pkcs11/removal.rs` en el Almacén de rFirma— quita el certificado, la
clave privada y la pública (`lib/pk11wrap/pk11cert.c`). Medido: `certutil -K` deja de
listar la clave y la otra del almacén sigue intacta.

**Que no quede en `key4.db`, depende del SQLite**, no de NSS. NSS borra con un
`DELETE FROM` (`lib/softoken/sdb.c`) y no fija `secure_delete`. Medido, buscando en el
fichero el blob cifrado del exponente privado antes y después:

| Borrado | El blob, en `key4.db` |
|---|---|
| `PK11_DeleteTokenCertAndKey` con el SQLite del sistema (`secure_delete` a 1) | no está |
| el mismo `DELETE` con `secure_delete=off` | **sigue**, con la fila ya borrada |
| lo anterior, tras `VACUUM` | no está |

El SQLite de Ubuntu se compila con `SQLITE_SECURE_DELETE` (medido:
`pragma compile_options`), y el de Fedora también, según su
[`sqlite.spec`](https://src.fedoraproject.org/rpms/sqlite/blob/rawhide/f/sqlite.spec); la
NSS de las dos enlaza el SQLite del sistema. No se ha medido en Fedora ni en el resto de
distribuciones que rFirma soporta. El borrado lo hace el proceso de rFirma con el SQLite
del sistema, también cuando la base es de un perfil de Firefox.

**Que no quede en el disco, no se puede prometer.** Medido con `strace`: cada borrado crea
`key4.db-journal` y lo elimina con `unlink`. Ese diario guarda la página original —la que
lleva el blob— para poder deshacer
([SQLite, «Atomic Commit»](https://www.sqlite.org/atomiccommit.html)), y `unlink` no
sobrescribe nada: los bloques quedan en el sistema de ficheros hasta que se reutilicen. Lo
mismo vale para las instantáneas de un sistema de ficheros con copia en escritura, para un
SSD y para cualquier copia de seguridad anterior.

Lo que queda es siempre el blob **cifrado con la contraseña del almacén**, y eso separa
los dos orígenes:

- **Almacén de rFirma:** el PIN es aleatorio y solo está en el llavero (ADR-0034). Si la
  migración vacía el almacén y borra también el PIN del llavero, los restos no se pueden
  descifrar.
- **Perfil de Firefox sin contraseña maestra:** los restos son tan legibles como lo era la
  clave antes de migrar (§2).

Y nada de esto alcanza a las otras copias: el `.p12` original, otro perfil, otra máquina.

---

## 5. Firefox en snap

No se ha medido aquí: la máquina no tiene el snap. Lo que hay:

- El perfil está en `~/snap/firefox/common/.mozilla/firefox`, con `cert9.db` y `key4.db`
  (medido en `rutas-de-firefox-y-nss.md` §5.1; lo mismo anota Custodio en su
  `docs/findings/F171.md`). rFirma ya lo descubre como un almacén más.
- Son ficheros corrientes de la persona. El confinamiento del snap regula a Firefox, no a
  los demás procesos: un rFirma de `.deb` o `.rpm` los lee y los escribe sin permiso nuevo.
- La base la escribe la NSS que trae el snap y la leería la del sistema. Ese cruce sí se ha
  medido con el Firefox de `.deb`: una base creada con su NSS 3.133 y su SQLite se exporta
  con la 3.120 del sistema, y Custodio acepta el resultado.

Exportar desde el snap es, por tanto, el mismo caso que el de cualquier otro perfil: los
apartados 2, 3 y 4 valen igual.

---

## Lo que no se ha medido

- La memoria: que el PKCS#8 en claro dure solo la llamada sale de leer el código.
- Firefox en marcha sobre el perfil, y el snap.
- Una NSS anterior a la 3.120 en el sistema. Los algoritmos del `.p12` se pasan explícitos,
  así que no dependen de los valores por omisión de cada versión, pero no se ha probado.
- `ImportP12` de verdad: solo el analizador. El paso por D-Bus y polkit queda fuera.
- Un `.p12` exportado con cadena de CA.

## Cómo rehacer la medición

```sh
# bases de usar y tirar
certutil -N -d sql:dbpw -f dbpin.txt
certutil -N -d sql:dbnopw --empty-password
pk12util -i rsa.p12 -d sql:dbpw -k dbpin.txt -W <clave>

# camino 1.2 y lo que escribe
strace -f -e trace=openat,unlink pk12util -o out.p12 -n <apodo> -d sql:dbpw -k dbpin.txt -w p12pw.txt
openssl pkcs12 -in out.p12 -info -noout

# residuo tras borrar: el blob cifrado, antes y después
sqlite3 dbpw/key4.db 'select hex(a123) from nssPrivate'
sqlite3 :memory: 'pragma compile_options' | grep SECURE_DELETE

# una base escrita por la NSS de Firefox
LD_LIBRARY_PATH=/usr/lib/firefox certutil -N -d sql:dbff -f dbpin.txt
```

El camino 1.3, los atributos, `C_WrapKey` y los dos procesos se midieron con un programa
desechable en C enlazado con `pkg-config --libs nss`, con las llamadas del apartado 1.3.

## Fuentes

- NSS, tag `NSS_3_120_RTM` ([`nss-dev/nss`](https://github.com/nss-dev/nss/tree/NSS_3_120_RTM)):
  `cmd/pk12util/pk12util.c`, `lib/pkcs12/p12e.c`, `lib/pk11wrap/pk11akey.c`,
  `lib/pk11wrap/pk11cert.c`, `lib/softoken/pkcs11c.c`, `lib/softoken/pkcs11.c`,
  `lib/softoken/sftkpwd.c`, `lib/softoken/sdb.c`.
- [NSS Shared DB](https://wiki.mozilla.org/NSS_Shared_DB), el diseño de las bases SQLite.
- SQLite: [`PRAGMA secure_delete`](https://www.sqlite.org/pragma.html#pragma_secure_delete)
  y [«Atomic Commit»](https://www.sqlite.org/atomiccommit.html).
- Fedora: [`sqlite.spec`](https://src.fedoraproject.org/rpms/sqlite/blob/rawhide/f/sqlite.spec)
  y [`nss.spec`](https://src.fedoraproject.org/rpms/nss/blob/rawhide/f/nss.spec)
  (`NSS_USE_SYSTEM_SQLITE`).
- Custodio 0.9.0: `docs/api.md` (`ImportP12`), `docs/threat-model.md`,
  `crates/custodiod/src/import.rs` e `import/ber.rs`.
- De este repositorio: `docs/research/p12-en-almacen-nss.md`,
  `docs/research/rutas-de-firefox-y-nss.md`, ADR-0034,
  `rfirma-app/src-tauri/src/identity/adapters/pkcs11/nss.rs` y `removal.rs`.
