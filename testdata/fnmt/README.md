# Kit FNMT de pruebas

Material de clave **público por diseño**: lo publica la propia FNMT, con la
contraseña incluida, en
<https://www.sede.fnmt.gob.es/documents/10445900/10649507/Certificados_pruebas_todas_CAs.rar>.
Versionarlo aquí es lo que decidió el [ADR-0014](../../docs/adr/0014-gradas-de-prueba-y-puerta-de-calidad.md):
son casos que **no podríamos fabricar** —revocado de verdad contra un OCSP en
vivo, caducado de verdad— porque exigen una CA real.

**El certificado FNMT personal del titular no se usa en ningún punto del
proyecto.** No se importa, no se exporta y no aparece en ningún fixture.

El kit completo (versión publicada el 17/12/2026) sigue viviendo fuera del repositorio, en
`~/.local/share/rfirma-test-certs`. Aquí solo están los que las pruebas
necesitan. Detalle del entorno en
[`docs/research/token-pkcs11-pruebas.md`](../../docs/research/token-pkcs11-pruebas.md).

## Los ficheros de persona física y de empleado público

| Fichero | Contraseña | Papel | `notAfter` |
| --- | --- | --- | --- |
| `active-rsa.p12` | `1234` | Camino feliz. RSA 2048, OCSP `good`. Es el que está en el token SoftHSM `rfirma-test`. | **2028-10-30 10:06:59 GMT** |
| `active-ecc.p12` | `1234` | Camino feliz de curva elíptica. P-256, de la rama `Claves ECC` del kit. Es el único que está en el token SoftHSM `rfirma-test-ecc`. | **2029-09-04 07:58:54 GMT** |
| `revoked-rsa.p12` | `1234` | Revocado de verdad, no caducado: la firma se construye pero la validación debe rechazarla. OCSP `revoked`, motivo `superseded`, desde 2024-10-30. | 2028-10-30 09:58:12 GMT |
| `expired-rsa.p12` | `G5cp,fYC9gje` | Caducado: el rechazo debe ocurrir **antes** de pedir el PIN. | 2020-11-08 12:48:35 GMT |
| `pseudonym-rsa.p12` | `1234` | Empleado público con seudónimo (`TEST-0000`). RSA 2048, para medir el veredicto de `pseudonym:`. | 2027-02-05 18:21:53 GMT |

Los tres de persona física de RSA son `C=ES, CN=EIDAS CERTIFICADO PRUEBAS - 99999999R`,
emitidos por `C=ES, O=FNMT-RCM, OU=Ceres, CN=AC FNMT Usuarios`. El de empleado público
con seudónimo es `TEST-0000`, emitido por `C=ES, O=FNMT-RCM, OU=Ceres, CN=AC Sector Público`.
El de curva elíptica es un espécimen distinto, `99949991H`, emitido por `C=ES, O=FNMT-RCM,
CN=AC USUARIOS G2`.

## Los ficheros de 2027: NIE y sello ECC

Casos de la versión del kit del 17/12/2026, para los certificados que se
emitirán en 2027. Están en el token SoftHSM `rfirma-test-2027`, aparte para no
alterar los listados de los demás.

| Fichero | Contraseña | Papel | `notAfter` |
| --- | --- | --- | --- |
| `nie-rsa.p12` | `1234` | Ciudadano con NIE, RSA 2048, de `AC FNMT Usuarios`. | **2028-12-31 22:59:59 GMT** |
| `nie-ecc.p12` | `1234` | Ciudadano con NIE, P-256, de `AC USUARIOS G2`. | **2030-12-11 10:54:11 GMT** |
| `seal-ecc.p12` | `1234` | Sello de entidad activo, P-256, de `AC ENTIDADES G2`. | **2027-09-29 07:27:19 GMT** |

Los dos NIE llevan `serialNumber` `IDCES-X0000000T` y una `Ñ` en el apellido. El
sello lleva `organizationIdentifier` `VATES-Q0000000J` y ningún titular persona
física. Los revocados de estos casos no entran: ninguna prueba los pide.

Frente al kit local de agosto de 2026 solo cambian los dos directorios `NIE`:
los `.p12` que ya estaban versionados son idénticos en origen, así que se
mantienen sin sustituir.

## Los ficheros de representante (ID-13)

Los tres perfiles de representación del kit, cada uno con su revocado, en el
token SoftHSM `rfirma-test-representative`. El activo de persona jurídica se
repite además, con el mismo `CKA_ID` y la misma etiqueta, en
`rfirma-test-representative-2`: el mismo certificado en dos almacenes
distintos, para probar la agrupación «una fila por certificado» contra datos
reales.

| Fichero | Contraseña | Papel | `notAfter` |
| --- | --- | --- | --- |
| `representative-legal-entity-rsa.p12` | `1234` | Persona jurídica, activo. | **2028-05-13 10:35:29 GMT** |
| `representative-legal-entity-revoked-rsa.p12` | `1234` | Persona jurídica, revocado (y caducado en 2022, tal y como lo trae el kit). | 2022-04-15 09:23:34 GMT |
| `representative-unincorporated-entity-rsa.p12` | `1234` | Entidad sin personalidad jurídica, activo. | **2028-05-25 06:38:46 GMT** |
| `representative-unincorporated-entity-revoked-rsa.p12` | `1234` | Entidad sin personalidad jurídica, revocado (y caducado en 2024). | 2024-04-25 07:55:46 GMT |
| `representative-sole-administrator-rsa.p12` | `1234` | Administrador único, activo. | **2028-05-25 06:39:29 GMT** |
| `representative-sole-administrator-revoked-rsa.p12` | `1234` | Administrador único, revocado (y caducado en 2024). | 2024-04-25 07:56:39 GMT |

Los seis llevan `organizationIdentifier` (2.5.4.97) en el subject —`VATES-Q0000000J`
en los activos—, emitidos por la rama `AC Representación` del kit, con el
titular sintético `IDCES-00000000T` que usa todo el kit, nunca el del titular
real.

> `Caducados/password.txt` del kit original nombra un `PF_ACTIVO_EIDAS.p12` que
> no existe, y la contraseña que anuncia para él es en realidad la de
> `PF_CADUCADO_EIDAS.p12` (de donde sale `expired-rsa.p12`).

## Huellas

SHA-256 del fichero `.p12` tal cual está aquí:

```
6e0cad97b78be2918ed54a64a0dd4f3f6e4c16e01b405ef0836fb91b77a3ffb4  active-rsa.p12
a8ff78c1a7b13bcdc12347f683dd5395b6e0ac1d9c3cad23e3668823ae2b1425  revoked-rsa.p12
901df49ac10cceb0524c8cb50833d1407d0974f42f9d45a5b4b71c0eefa4e91f  expired-rsa.p12
d4d2638c332b314675ce4f541ff1ca6e0ce0802463430db69033e955645e9f71  active-ecc.p12
ed38e08e8df77160eb4c0b03fa5e78243fefdd35116af23aa6bcb56cbc2d56b1  pseudonym-rsa.p12
75c89ba84b493fd22aba43b6b30f3fe7fd8b80f77bd09fed74bb8958dbfc57b6  nie-rsa.p12
7d46ea4a293acc2bcc61274b3243004e8bc31c102b669bfe6f61e5908f0d2d96  nie-ecc.p12
22bde3f6fcf2f8a39abbdc43245060640f17c1b10a305e50f07097bc5a4c1070  seal-ecc.p12
8ec428e40122888ddccb621358f94aedf393577617a851b2ceabfe66c6570f13  representative-legal-entity-rsa.p12
50590da24cfaa62527cfa3a0de243de87b6ac816e03bd8069774724de7a9029d  representative-legal-entity-revoked-rsa.p12
0a179ee34f3690e98c2c8b34676d98d6008afa5f1ce478bca1c7c99d31a48b3a  representative-unincorporated-entity-rsa.p12
2e5731e89f64f0d5a9a944e03081f97d91df0244c9f87e46f59591dbb76a0624  representative-unincorporated-entity-revoked-rsa.p12
11fa5142e4b118a4a82832e5417ee36c45e9fdfbecdfc5b6664bb816ef476973  representative-sole-administrator-rsa.p12
505f322550f68f6f4ff760aedecbc22c4a14bb65cfd5d04a5564b510231ae461  representative-sole-administrator-revoked-rsa.p12
```

SHA-256 del certificado de titular (DER), para contrastar contra `openssl`:

```
activo-rsa     27:82:59:D1:09:89:98:C4:45:E1:5F:C0:11:A5:21:1C:3F:41:10:96:FB:57:FE:41:B9:48:95:7C:F9:16:A8:ED
revocado-rsa   26:FA:9C:9C:C4:2B:06:E5:A5:A6:AB:B1:F6:69:6A:E4:16:1C:51:E6:16:DC:94:33:76:CF:EE:FD:10:4A:34:69
caducado-rsa   71:BD:C8:89:E9:F4:68:90:99:9B:47:66:52:59:E1:0B:97:CF:65:4E:03:A9:47:4B:6A:24:AB:03:F4:55:14:2E
activo-ecc     83:F7:96:19:F5:2A:B8:F3:67:55:DE:28:68:06:85:CF:A4:CE:FA:5C:44:DA:D2:23:97:B0:4E:70:D5:06:EC:10
pseudonimo-rsa A8:6C:F3:8B:A1:E9:31:60:12:80:AB:A3:91:E5:37:0D:DE:DF:44:FF:1A:8B:74:DC:98:29:06:31:B4:4D:A6:A9
nie-rsa        81:6E:28:97:58:01:BC:FC:02:25:70:44:1C:CC:97:3F:EB:5C:B4:C7:97:D3:3A:11:07:3E:D1:B0:04:73:DD:83
nie-ecc        E1:E3:C7:18:F5:5C:F9:84:98:D0:D4:29:E9:4E:63:09:E9:DF:8F:56:0B:88:19:E3:06:94:13:61:91:C3:12:3D
seal-ecc       3A:9C:6F:AE:4B:7D:CF:C8:34:EE:08:A3:0F:52:E1:B8:8B:2C:23:DA:73:00:34:F2:67:71:BE:1D:6C:C1:1F:EB
```

Los `.p12` de la FNMT usan cifrado antiguo, así que OpenSSL 3 exige `-legacy`:

```bash
openssl pkcs12 -in active-rsa.p12 -passin pass:1234 -clcerts -nokeys -legacy -nodes \
  | openssl x509 -noout -dates -fingerprint -sha256
```

## La bomba de relojería

`active-rsa.p12` **caduca el 2028-10-30** y `active-ecc.p12` el 2029-09-04.
`seal-ecc.p12` caduca antes, el 2027-09-29, pero queda fuera de la guardia:
ninguna prueba firma con él, solo lo listan. La guardia va partida a propósito
(ADR-0014):

- la **prueba dura** vive en `rfirma-app/src-tauri/tests/integration/fnmt_kit.rs`, es de
  **grada A** y corre en el **carril rápido**: el día que el certificado caduque
  falla nombrando el fichero, la fecha y el enlace a STCERES;
- el **aviso a 90 días** vive en el **cron semanal** de
  `.github/workflows/ci.yml`, que abre una issue.

Avisar en el carril rápido rompería todos los PRs a la vez, un día cualquiera de
2028. **Sin congelar el reloj**: escondería fallos reales de cadena.

Cuando llegue el día, el kit nuevo se descarga del enlace de arriba —el mismo
que imprime la prueba al fallar—, se sustituyen los ficheros, y las huellas y
las fechas de este README y de `fnmt_kit.rs` se actualizan a la vez. La huella
está justamente para que no se pueda hacer una cosa sin la otra.

## Escáner de secretos

`.github/secret_scanning.yml` excluye este directorio. Son claves privadas de
verdad, pero de una CA de pruebas y con la contraseña publicada por su emisor:
alertar sobre ellas es ruido que enseña a ignorar las alertas de verdad.

## Criterio `dnie:` y ausencia de material en el kit FNMT

El kit FNMT no contiene certificados para medir el criterio `dnie:` debido a que el DNI electrónico pertenece a la jerarquía de certificación de la **Dirección General de la Policía (DGP)** (`AC RAIZ DNIE` y sub-CAs `AC DNIE 00X`), totalmente independiente de la FNMT. Para respetar la política de materiales del kit oficial de pruebas, no se generan certificados sintéticos en el árbol del repositorio. La justificación técnica completa y las fuentes oficiales del Set de Certificados de Prueba de la DGP están documentadas en [`docs/research/filtros-sede-unmeasured.md`](../../docs/research/filtros-sede-unmeasured.md).
