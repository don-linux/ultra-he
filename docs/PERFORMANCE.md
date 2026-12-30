# Rendimiento

La velocidad manda sobre el tamaño y la memoria. Medido el 2026-12-29 en un Linux x86-64 de cuatro núcleos; los tiempos son medianas.

## Lo que está puesto

| Qué | Dónde | Efecto |
| --- | --- | --- |
| La ventana lee solo las macros que hay | `device::read_used` | Abrir: 624 → 322 ms sin macros |
| `mimalloc` | `src/main.rs` | Un cuadro de Luz, el más caro: 430 → 343 µs. 8 MB más de RAM |
| Dependencias optimizadas al desarrollar | `[profile.dev.package."*"]` | Un cuadro con `cargo run`: 7 → 1 ms. Recompilar un cambio: 2.7 → 1.4 s |
| LTO completo, una unidad de compilación y sin símbolos | `[profile.release]` | Un binario más pequeño y rápido |
| Sin las fuentes de egui | `eframe` sin `default_fonts` | 0.7 MB menos |
| Reubicaciones compactas | `build.rs` | 0.2 MB menos |

Lo que se nota es esperar al teclado: tarda 3.7 ms en contestar cada petición ([PROTOCOL.md](PROTOCOL.md)). Ahorrar una petición vale más que diez cuadros.

## Lo que se probó y no entró

| Qué | Por qué |
| --- | --- |
| `opt-level = "s"` | 1.9 MB menos, pero un 15 % más lento |
| `opt-level = "z"` | 2.3 MB menos, pero más del doble de lento |
| `--icf=all` en el enlazador | 1 % de tamaño y nada de velocidad |

Sin medir aquí:

- **`mold` o `wild`:** Rust ya enlaza con LLD. En Cthulhu Git, `mold` empató con él, y recompilar un cambio aquí cuesta 1.4 s en total.
- **PGO:** en Cthulhu Git dio entre un 6 y un 16 %. Sobre 0.3 ms no se nota, y obliga a compilar dos veces.
- **`panic = "abort"`:** dejaría el teclado sin escribir si algo falla durante una calibración.
- **Hashes, locks, canales, cadenas, vectores y `rayon`:** el código no tiene `HashMap` ni locks propios, y maneja 61 teclas y 8 KB de tablas.
