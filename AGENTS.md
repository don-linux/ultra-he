# Ultra HE

Configurador de escritorio del teclado **AULA MINI 60 HE PRO**. Sustituye en local a `hec.aulacn.com`.

- Solo Linux x86-64, desde Debian 13. Nada de Windows ni macOS, tampoco condicionado.
- Solo este teclado. No se generaliza a otros modelos.
- El nombre es «Ultra HE» en los textos y `ultra-he` en comandos, paquetes y archivos. `hekit` era el nombre anterior: solo aparece para reconocer sus archivos.
- Textos de la ventana, comentarios y documentos en español. Nombres del código y commits, en inglés.

## Documentos

| Si vas a tocar… | Lee |
| --- | --- |
| Lo que se envía o recibe por USB | [docs/PROTOCOL.md](docs/PROTOCOL.md) |
| Un dato del protocolo que no cuadra | [docs/FIRMWARE.md](docs/FIRMWARE.md) y [docs/WEB-DRIVER.md](docs/WEB-DRIVER.md) |
| Switches y recorridos | [docs/SWITCHES.md](docs/SWITCHES.md) |
| Perfiles, respaldos e importación | [docs/PROFILES.md](docs/PROFILES.md) |
| La ventana, los iconos o la letra | [docs/UI.md](docs/UI.md) |
| Tests | [docs/TESTING.md](docs/TESTING.md) |
| `.deb`, `.rpm`, AppImage, regla udev o CI | [docs/PACKAGING.md](docs/PACKAGING.md) |
| Velocidad, memoria o tamaño del binario | [docs/PERFORMANCE.md](docs/PERFORMANCE.md) |
| Un release | [docs/HOW-TO-CHANGELOG.md](docs/HOW-TO-CHANGELOG.md) |

`README.md` es para quien usa el programa: sin detalles técnicos.

## Código

| Carpeta | Qué hace | Depende de |
| --- | --- | --- |
| `src/model/` | Las tablas del teclado y su significado. Sin E/S | — |
| `src/device/` | Tramas, transacciones, hidraw, lectura y escritura | `model` |
| `src/profile.rs`, `src/storage.rs` | Archivos | `model` |
| `src/session.rs` | Lo que se edita frente a lo que tiene el teclado | los anteriores |
| `src/ui/` | La ventana. El teclado se atiende en otro hilo (`worker.rs`) | todo |

## Comandos

```sh
sudo apt install pkg-config libudev-dev   # una vez
cargo run
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Los tres últimos tienen que pasar antes de un commit. `cargo run -- --check` dice si el teclado está accesible y `--dump` escribe su perfil sin cambiar nada.

## Reglas que no se rompen

1. **El firmware no comprueba límites.** Una escritura fuera de una tabla cae sobre código y puede inutilizar el teclado. Solo `device::frame` arma tramas, y rechaza lo que no cabe.
2. **Hay comandos que no se envían nunca**: `0F` y cualquier otro `xF` (borran tablas), `29` (cambia el modelo de fábrica), `32`, `35`, `66` y `67`. `device::frame` no tiene cómo armarlos y así se queda. `64` y `65` salen solo del asistente de calibración, y todo `64` acaba en `65`, también al cerrar la ventana.
3. **Antes de escribir se guarda un respaldo** de lo que tenía el teclado, y después se relee para comprobarlo.
4. **Se escribe solo lo que cambió.** Cada trama borra una página de flash.
5. **Leer acepta lo que haya; escribir valida.** Un registro desconocido se conserva tal cual (`Action::Unknown`).
6. **La tecla Fn no se reasigna**: el teclado se quedaría sin capa Fn.
7. Todo dato nuevo del protocolo lleva su fuente en `PROTOCOL.md`: firmware, teclado real o driver web. Si no se ha comprobado, se dice.
8. El firmware y el driver web son de AULA y no entran en el repositorio.
