# El driver web (hec)

AULA no publica un programa de escritorio: la descarga oficial lleva a `https://hec.aulacn.com/`, una página que habla con el teclado por WebHID. Es la referencia de lo que Ultra HE tiene que poder hacer. Su código es de AULA y no está en el repositorio.

Lo de aquí sale de `app.c35ca532.js`, leído el 2026-12-29. El nombre lleva un hash: si cambia, el archivo es otro.

- `update.json`: actualizadores de firmware por PID. El del MINI 60 HE PRO es 32930 (`80A2`).
- `axial.json`: nombre de cada modelo de eje.
- El mapa del teclado y sus nombres están dentro del propio `app.js`.

## En qué se diferencia Ultra HE

| hec | Ultra HE | Por qué |
| --- | --- | --- |
| Manda la tabla entera al cambiar una tecla | Solo los bytes que cambian | Cada trama borra una página de flash |
| Modificadores como código HID (`E0`–`E7`) en el mapa de teclas | Como máscara | El firmware 1.55 no reconoce el código: la tecla no cambia |
| Actuación 0 se ve como 1.20 mm | 1.50 mm | Es lo que aplica el firmware |
| Un color fijo se pierde al reconectar | Se recupera de la copia guardada | La lectura normal devuelve blanco |
| Tasas de 1, 4 y 8 kHz | También 500 Hz y 2 kHz | El firmware las implementa |
| F1–F12 bloqueadas en la capa Fn | Editables | El firmware las atiende |
| Modelo de eje desconocido: eje 6 | Eje 7 | Es el que usa el firmware |
| Optimización de fondo, Rampage y segundo color | No se ofrecen | El firmware 1.55 los ignora |
| Ritmo de música y prueba de teclas | No están | Necesitan enviar datos en vivo sin guardar nada |

## Luz

Efectos sin velocidad: 1 y 20. Sin color: 6 y 8. Con dirección: 10, 11, 12, 16 y 18. La tabla es `model::light::EFFECTS`.

## El archivo que exporta

Un JSON con las tablas tal como hec las tenía en memoria:

| Clave | Tabla |
| --- | --- |
| `RTlist` | Actuación |
| `allKeyPack` | Teclas |
| `allFnPack` | Capa Fn |
| `allDksPack` | DKS |
| `allledPack` | Luz (52 bytes; solo cuentan los 12 primeros) |
| `allColorPack` | Color por tecla |
| `allMarcoPack` | Macros. La errata es de hec |
| `zone` | Zonas muertas: `topValue` y `bottomValue` |
| `productId`, `deviceName` | De qué teclado es. Por el receptor, 65278 (`FEFE`) |

Los bytes van como lista o como objeto `{"0": 1}`, y lo que no llegó a leer es `null`. Cómo lo importa Ultra HE está en [PROFILES.md](PROFILES.md).
