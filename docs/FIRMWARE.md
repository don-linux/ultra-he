# Análisis del firmware

El firmware es de AULA: ni el ejecutable ni la imagen están en este repositorio. Aquí queda lo necesario para repetir el análisis.

## De dónde sale

`https://hec.aulacn.com/update.json` lista los actualizadores. Para el PID 32930 (`80A2`) hay dos, y son el mismo archivo:

- `MINI_60_HE_PRO_YAN_0.01_V1.55.exe` y `MINI_60_HE_PRO_FENG_0.01_V1.55.exe`
- SHA-256 `0aa101156eb18ed9c1b9018ef7c9bffa7710456350b7f24e71db70d9bf6df8b1`

Es la herramienta ISP de SONiX con la imagen dentro, sin cifrar. No hace falta ejecutarla ni conectar el teclado:

- Offset `1BAA4C`, largo `171A8` (94 632 bytes).
- Cortex-M, base 0, pila inicial `20007570`, reset `0205`.

El código de un teclado con firmware 1.55, leído entre `C000` y `171A8`, es idéntico byte a byte a esa imagen (2026-12-29).

## Ghidra

Ghidra 12.2 sin interfaz, procesador `ARM:LE:32:Cortex`, `BinaryLoader` con base 0. Tarda menos de un minuto. Tres ajustes evitan un resultado engañoso:

1. Marcar `TMode` en todo el código y crear funciones desde la tabla de vectores.
2. Marcar la flash como solo lectura y activar `setRespectReadOnly`, para ver direcciones en vez de punteros `DAT_`.
3. Dejar `8000`–`BFFF` como escribible. Ahí están las tablas; si no, Ghidra sustituye los ajustes por los valores de fábrica de la imagen.

## Mapa

| Dirección | Contenido |
| --- | --- |
| `8200` | Estado de la luz y del despertar que cambia Fn |
| `8400`, `8500` | Calibración: reposo y fondo de cada tecla. El bit 15 del fondo marca «calibrada» |
| `9000`–`B9FF` | Tablas de [PROTOCOL.md](PROTOCOL.md) |
| `9400` | Copia de fábrica de los ajustes globales |
| `14A14`, `14ABC` | Posición → índice de registro y → código HID |
| `14E48` | Funciones 1–22 de la capa Fn |
| `14F22`… | Ocho curvas de recorrido, una por eje |

| Función | Qué hace |
| --- | --- |
| `E344` | Atiende los comandos por cable |
| `F524` | Lo mismo por el receptor |
| `4BD0` | Escaneo: recorrido, actuación, Rapid Trigger, SOCD, DKS, Mod-Tap |
| `7500` | Capa Fn |
| `46F8` | Reproduce macros |
| `4968` | Escribe en flash: lee la página, la borra y la graba |
| `FF64`, `0C44` | Aplican los ajustes globales y la luz |
| `2728` | Fin de la calibración |
| `443C` | Tasa de sondeo |

## Repetirlo con otra versión

Comparar primero el SHA-256 y la versión en `update.json`. Si cambia, comprobar en este orden: las direcciones base de `E344`, el tamaño libre tras macros y actuación, y las tasas de `443C`. Ultra HE avisa si el teclado trae un firmware distinto del 1.55.
