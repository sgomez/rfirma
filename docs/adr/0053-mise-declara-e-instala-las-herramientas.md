# mise declara e instala las herramientas, en local y en el CI

`mise.toml`, en la raíz, es el único sitio donde se fija una herramienta del proyecto, y
`mise install` la única forma de instalarla, en el equipo de quien desarrolla y en los
runners. Ningún script, receta ni workflow escribe una versión de herramienta, ni da por
hecho un gestor concreto en el equipo: ni la ruta de un JDK ni un `GRAALVM_HOME`.

1. **`mise.lock` va al repositorio**, con la URL y el checksum de cada descarga en las tres
   plataformas del CI (`lockfile_platforms`). El CI instala con `--locked`: una descarga que
   no cuadra con el lockfile no se instala. Subir una versión es cambiarla en `mise.toml` y
   pasar `mise lock`, en la misma PR.
2. **GraalVM CE se nombra por su JDK.** mise llama `graalvm-community-innovation-<JDK>` a las
   versiones *Innovation* de `graalvm-ce-builds`: la `graal-25.3.4.1` es
   `graalvm-community-innovation-25.0.4.1`. `graalvm-community-25.0.x`, sin `innovation`, son
   otras compilaciones. El lockfile guarda la URL de la etiqueta exacta.
3. **El `justfile` no depende de `mise activate`.** Pone delante del `PATH` los shims de mise y
   exporta como `JAVA_HOME` la GraalVM que da `mise where java`, la que usan `just native` y
   Maven. Una shell sin activar compila con las mismas versiones que una activada.
4. **En el CI, `setup-runner` es lo único que instala herramientas** (ADR-0015), con
   `jdx/mise-action` y solo las que declara el job. La caché de mise sigue a `save-cache`.
   `check-workflows.sh` falla si otro paso instala una herramienta o si `mise-action` aparece
   fuera de `setup-runner`.
5. **pnpm lo instala mise, no Corepack.** Node deja de traer Corepack a partir de Node 25, y
   con `packageManager` habría dos versiones de pnpm que mantener a la par; pnpm, además, se
   cambia solo a la de `packageManager` si no coincide con la instalada. Ningún `package.json`
   lleva `packageManager`. La imagen de la landing, que construye Coolify sin mise, instala
   con `npm` el pnpm que lee de `mise.toml`.
6. **Lo que no es una herramienta vive donde se consume.** La etiqueta de AutoFirma es el
   `<autofirma.version>` del pom del puente, de donde la leen el `justfile` y `bootstrap.sh`;
   el pom del banco de referencia lleva la misma. El sha256 del `autoscript.js` va en el
   `justfile`, junto a su URL (ADR-0013).

`scripts/check-versions.sh`, dentro de `check-repo`, falla si una versión de `mise.toml` o la
de AutoFirma aparece escrita en el `justfile`, en `.github/`, en `lefthook.yml`, en la imagen
de la landing o en un guion de `scripts/` o del testbench; si vuelve un fichero de versiones
propio de otro gestor o un `packageManager`, y si los dos pom no llevan la misma AutoFirma.

## Consequences

- mise es un requisito del proyecto: `just tools` falla sin él y nombra las herramientas de
  `mise.toml` que falten.
- `cargo-llvm-cov` y `cargo-mutants` se declaran a `latest`, porque producen informes y no
  veredictos (ADR-0014); el lockfile fija la que resolvió el último `mise lock`.
- `uv` está en `mise.toml` porque mise instala con él las herramientas de Python.
- La clave de caché de la librería nativa lleva la GraalVM que da `mise current java`, y las de
  `~/.m2` y del banco de referencia, el resumen de su pom, que ya incluye la AutoFirma.
