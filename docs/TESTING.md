# Tests

```sh
cargo test --locked
```

No necesitan teclado ni pantalla.

| Dónde | Qué cubre |
| --- | --- |
| `tests/suite/device.rs` | Tramas, respuestas perdidas o tardías, escritura, límites, calibración |
| `tests/suite/model.rs` | Cada tabla, de ida y vuelta, y sus topes |
| `tests/suite/session.rs` | Cambios pendientes, parejas, switches, arreglos |
| `tests/suite/files.rs` | Perfiles propios y del driver web, respaldos |
| `tests/suite/window.rs` | La ventana con clics: cambiar una tecla y escribirla, una pareja, cerrar mientras calibra |
| `tests/suite/fake.rs` | El teclado simulado. Se porta como el firmware 1.55, también en sus rarezas |
| Dentro de `src/` | Lo que es privado: la elección del dispositivo, la fecha de los respaldos, las leyendas |

## Con el teclado conectado

```sh
cargo test --test hardware -- --ignored --nocapture
```

Cambia un poco cada tabla en registros que no usa ninguna tecla, relee, lo deja como estaba y compara byte a byte. Escribe en la flash: no hace falta en cada cambio, sí al tocar `src/device/` o un formato de `src/model/`.

A mano queda lo que nadie puede simular: calibrar, el receptor de 2.4 GHz y que una tecla haga lo que se le asignó.

## Qué merece un test

Lo que Ultra HE hace con el teclado o con los archivos del usuario. No lo que ya prueban serde o egui, ni constantes. Un error corregido lleva un test que fallaba antes. Para comprobar una variante, `assert_matches!`.
