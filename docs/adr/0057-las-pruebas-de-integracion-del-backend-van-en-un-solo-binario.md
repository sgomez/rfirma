# Las pruebas de integración del backend van en un solo binario

Cada binario de pruebas que usa la crate se lleva una copia entera de Tauri y de sus dependencias, y
cargo los vuelve a enlazar todos cuando cambia una línea de la crate. En `just mutants` eso se paga
en cada mutante: con un binario por fichero eran unos 30 s de compilación por unos 45 s de pruebas,
con la CPU saturada por varios `rust-lld` a la vez, de más de 1 GB cada uno, y la máquina en swap.
Una tanda incremental tardaba unas quince horas. El mismo coste lo pagan `just test-one-rust`, la
cobertura y el CI.

## Un destino que enlaza la crate

Las pruebas de integración son módulos de `tests/integration/main.rs`, y la crate se enlaza una vez.
Cada prueba se llama `<fichero>::<prueba>`, así que filtrar por el fichero sigue aislando su zona.
Comparten proceso con `cargo test`: ninguna cambia el estado global, y lo que hay que repartir, como
el token de SoftHSM, lo reparte `support/`.

## Las guardas estructurales, aparte

Solo leen el árbol y solo usan `std`, para que `scripts/structural-guards.sh` las compile con `rustc`
sin la crate ([ADR-0014](0014-gradas-de-prueba-y-puerta-de-calidad.md)). Como no la enlazan, su
binario no cuesta casi nada.

## Cargo no descubre las pruebas

`autotests = false`: cada destino es un `[[test]]` de `Cargo.toml`. Con el descubrimiento de cargo,
un fichero suelto en `tests/` añadía otro enlazado sin que nadie lo decidiera.

Sin él, un fichero sin dar de alta no se compila ni se ejecuta, y nada lo diría. Lo dice la guarda
`integration_tests_are_registered`: cada `.rs` de `tests/` cuelga de un destino declarado, y el único
destino que no es una guarda de `structural-guards.sh` es `integration`.
