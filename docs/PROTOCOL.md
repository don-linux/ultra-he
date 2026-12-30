# Protocolo HID del MINI 60 HE PRO

Cada dato lleva su fuente:

- **F**: firmware 1.55 descompilado (ver [FIRMWARE.md](FIRMWARE.md)).
- **T**: observado en un teclado real con firmware 1.55, por cable.
- **H**: driver web `hec.aulacn.com` (ver [WEB-DRIVER.md](WEB-DRIVER.md)).

## Enlaces

| | Cable | Receptor 2.4 GHz |
| --- | --- | --- |
| VID:PID | `0C45:80A2` | `0C45:FEFE` |
| Usage page / usage | `FF68` / `61` | `FF60` / `61` |
| Trama | 64 bytes, 56 útiles | 32 bytes, 24 útiles |
| Interfaz USB | `02` (T) | sin verificar |

Otros modelos comparten el PID `80A2` (H: K87, F68 PRO, A80RT…), y `FEFE` es un PID genérico de receptores. Por eso Ultra HE exige que el nombre del producto contenga `MINI 60 HE PRO` en los dos enlaces. El PID `80B2` aparece en hec como otra revisión del mismo teclado; no hay firmware ni captura suya, así que se rechaza.

## Trama

```text
byte  0      1    2      3-4             5   6       7   8…
      magia  cmd  largo  offset LE (u16) 0   último  0   datos
```

La petición empieza por `AA` y la respuesta por `55`. El firmware copia la petición entera en la respuesta antes de atenderla (F), así que la respuesta a una escritura repite comando, offset, largo y datos (T). No hay suma de control por cable. El byte «último» se ignora (F).

**El firmware no comprueba límites (F).** Lee o escribe en `base + offset` aunque caiga fuera de la tabla. Detrás de las tablas hay código:

| Tabla | Leer | Escribir | Dirección | Capacidad | Qué hay después |
| --- | --- | --- | --- | --- | --- |
| Identidad | `10` | — | `9000` | 56 | |
| Globales | `11` | `21` | `9200` | 16 | |
| Teclas | `12` | `22` | `9600` | 512 | luz |
| Luz | `13` | `23` | `9800` | 16 | |
| Color por tecla | `14` | `24` | `9A00` | 512 | macros |
| Macros | `15` | `25` | `9C00` | **4608** | **código** (`AE10`) |
| Capa Fn | `16` | `26` | `B000` | 512 | DKS |
| Actuación | `17` | `27` | `B600` | 1024 | **código** (`BA00`) |
| DKS | `18` | `28` | `B200` | 1024 | actuación |

Una escritura fuera de rango puede inutilizar el teclado. En Ultra HE, `device::frame` es el único sitio que arma tramas y rechaza cualquier rango que no quepa en su tabla.

### Coste de cada lectura

El teclado tarda unos 3.7 ms en contestar cada petición (T). No es el USB, que pregunta cada 0.125 ms. Leerlo entero por cable son 155 peticiones y 620 ms, y 83 son de la tabla de macros. La ventana pide de ella solo lo ocupado (`device::read_used`). Escribir y `--dump` la leen entera: el respaldo y la comparación necesitan todo lo que haya.

### Coste de cada escritura

Por cada trama de escritura, el firmware lee la página de flash de 512 bytes, la borra y la vuelve a grabar (F). Tarda unos 17 ms (T). hec reenvía la tabla entera al cambiar una sola tecla: diez borrados de la misma página. Ultra HE manda solo los bytes que cambian.

### Avisos que nadie pidió

- `55 FB`: recorrido de una tecla, durante la calibración o la prueba de teclas (F).
- `55 FC 04` y `55 FC 05`: el receptor avisa de que el teclado se duerme o vuelve (F, H).

Quien espere una respuesta tiene que descartarlos, junto con las respuestas tardías de una petición anterior.

### Comandos que Ultra HE no envía

| Comando | Efecto (F) |
| --- | --- |
| `0F` y cualquier `xF` | Borra tablas según el byte de largo: 1 teclas, 2 luz, 4 macros, 5 calibración, `FF` todo |
| `29` | Cambia el modelo de eje de fábrica |
| `32`, `35` | Colores en vivo; el ritmo de música de hec |
| `66`, `67` | Prueba de teclas: envía `FB` con el recorrido de cada una |

`64` y `65` (calibración) solo salen desde el asistente de calibración.

## Identidad (`10`)

| Byte | Contenido | Fuente |
| --- | --- | --- |
| 4–7 | VID y PID | T |
| 8–9 | Versión en BCD: `55 01` es 1.55 | T |
| 17 | Batería, **solo por el receptor**. Por cable, los bytes 14–17 son el número de serie del chip | F |
| 20–21 | Modelo de eje de fábrica: 15 → eje 6, 16 → eje 7, cualquier otro → eje 7 | F, H |

hec enseña el eje 6 cuando no reconoce el modelo; el firmware usa el 7. El recorrido máximo de los dos es el mismo.

## Globales (`11`, `21`)

| Byte | Contenido |
| --- | --- |
| 3 | Minutos hasta la suspensión sin cable; 0 la desactiva (F: `minutos * 600` décimas) |
| 5 | Tasa: 2 = 500 Hz, 3 = 1 kHz, 4 = 2 kHz, 5 = 4 kHz, 6 = 8 kHz (F). **El 1 no está implementado: el teclado no enviaría nada.** hec ofrece 3, 5 y 6. Cambiarla no desconecta el USB (T) |
| 8 | Zona muerta superior, en centésimas de mm (0–50) |
| 9 | Zona muerta inferior. Solo actúa por debajo de 3.29 mm: ahí sube la sensibilidad mínima de Rapid Trigger hasta este valor (F) |
| 11 | Estabilidad: una tecla quieta ignora cambios de menos de 0.10 mm (F) |
| 14 | Calibración automática mientras se usa (F) |
| 15 | Despertar con una sola tecla; con 0 despierta cualquiera, a cambio de batería (H). Fn+Esc también lo cambia (F) |

El firmware 1.55 no lee los bytes 4, 6, 7, 10, 12 y 13. La lectura del byte 15 devuelve el valor activo, no el guardado.

## Teclas (`12`, `22`) y capa Fn (`16`, `26`)

128 registros de 4 bytes. El índice de cada tecla está en `model::layout`; sale de las tablas del firmware en `14A14` (posición → índice) y `14ABC` (posición → código HID), y coincide con hec.

| Byte 0 | Bytes 1–3 | Acción | En Fn |
| --- | --- | --- | --- |
| `00` | — | La de fábrica | sí |
| `01` | `01`, máscara | Botón de ratón: 1 izq., 2 der., 4 central, 8 atrás, 16 adelante | sí |
| `01` | `03`, pasos | Rueda: `01` arriba, `FF` abajo | sí |
| `02` | modificadores, HID | Tecla, con modificadores opcionales | sí |
| `03` | uso LE | Multimedia (página Consumer) | sí |
| `06` | ranura, modo, veces | Macro | no |
| `08` | ranura | DKS | no |
| `09` | **mantener**, **tocar**, ms / 10 | Mod-Tap. El firmware limita el tiempo a 850 ms | no |
| `0A` | HID | Alternar. Mantenida más de un segundo, se comporta como tecla normal | no |
| `0B` | modo, HID A, HID B | SOCD, igual en las dos teclas | no |
| `0C` | 0, HID A, HID B | Rappy Snappy: gana la más hundida; a más de 3 mm valen las dos | no |
| `0D` | id de 24 bits | Función del teclado (1–22) | sí |

**Modificadores.** El byte 1 es una máscara: 1 Ctrl, 2 Mayús, 4 Alt, 8 Win, y de `10` a `80` los derechos. Mod-Tap y macros, en cambio, usan el código HID (`E0`–`E7`) (F). hec escribe el código HID (`E0`–`E7`) en ese byte y el firmware 1.55 no lo reconoce: la tecla se queda como estaba. Ultra HE escribe la máscara y, al importar, convierte la forma de hec.

**SOCD**, cuando las dos teclas están pulsadas: 1 gana A, 2 gana B, 3 gana la última, 4 ninguna.

**Funciones del teclado** (`0D`), en `model::action::FUNCTIONS`: 1 restaurar de fábrica, 2–4 Bluetooth, 5 receptor de 2.4 GHz, 6 fila F, 7 batería, 8–10 modo Windows, Mac y Android, 11–17 luz, 18–21 atajos de ventanas, 22 bloquear Win. Ultra HE enseña la 1 donde está (Fn + Esc), pero no deja ponerla en otra tecla. En Fn + Esc hace dos cosas (F, `137C8`): un toque sin cable cambia el byte 15 de los ajustes globales, y mantenerla tres segundos restaura el teclado.

**Capa Fn (F).** La tabla de fábrica tiene 75 registros y es la misma en modo Windows y Mac. F1–F12 (índices 17–28) se pueden cambiar, aunque hec las bloquea; con «Fila F» activa el teclado mira los índices 1–12. La propia tecla Fn (índice 85, HID `AF`) también es un registro: si se le asigna otra cosa, el teclado se queda sin capa Fn, y por eso Ultra HE no lo permite.

**Lectura de Fn.** Por cable, el teclado rellena los registros vacíos con las funciones de fábrica; por el receptor devuelve lo que hay en flash (F). Escribir la tabla leída por cable fijaría esos valores, otra razón para enviar solo lo que cambia.

## Actuación (`17`, `27`)

128 registros de 8 bytes: eje, opciones, y tres `u16` LE en centésimas de mm (actuación, Rapid Trigger al pulsar y al soltar).

- Actuación 0 equivale a **1.50 mm** (F). hec enseña 1.20.
- La actuación se compara en décimas: 1.23 y 1.20 dan lo mismo (F). Nunca dispara antes de 0.20 mm ni dentro de la zona muerta superior.
- Rapid Trigger está activo si «al pulsar» no es 0. Con la tecla en reposo, un valor menor de 0.10 mm cuenta como 0.10; con dos o más teclas hundidas, el mínimo es 0.06 (F).
- Opciones, bit 0: Rapid Trigger también por encima del punto de actuación. El firmware 1.55 ignora los demás bits.
- Eje 0 es el de fábrica. **Cambiar el eje de una tecla borra su calibración** (F).

Recorrido máximo: 3.30 mm en los ejes 1, 2 y 3; 3.40 mm en los demás (F). Los nombres están en [SWITCHES.md](SWITCHES.md).

## DKS (`18`, `28`)

64 ranuras de 16 bytes. Bytes 0–3: los cuatro puntos en décimas de mm (baja, fondo, sube, suelta). Bytes 4–11: cuatro acciones de dos bytes, máscara de modificadores y HID. Bytes 12–15: una máscara por punto; el bit `n` toca la acción `n`, y el bit `n + 4` la mantiene hasta el punto siguiente (F, H).

- Lo mantenido se suelta en el punto siguiente y se vuelve a pulsar si ahí también está mantenido. Las dos cosas pasan en el mismo escaneo, así que el equipo no debería ver el corte (F, sin comprobar en el teclado).
- Si «sube» no es menos profundo que «fondo», cuenta como «fondo» menos 0.10 mm (F).
- Volver a tocar fondo sin haber soltado la tecla suelta lo que estaba mantenido en «sube» (F).

## Macros (`15`, `25`)

Un índice de 100 `u32` LE con el offset de cada macro desde el inicio de la tabla (0 es vacía). Cada macro es `largo u16`, dos bytes sin uso y eventos de 4 bytes; el largo son los eventos por dos. Caben 4208 bytes entre todas.

Evento: pausa previa en ms (`u16` LE), código y tipo. El bit 7 del tipo es «pulsar»; sin él, «soltar». `30` es tecla, `10` botón de ratón (código en máscara) y `20` rueda (F).

Modo en el registro de la tecla: 0 una vez, 1 repetir tantas veces, 2 en bucle hasta volver a pulsar.

## Luz (`13`, `23`)

| Byte | Contenido |
| --- | --- |
| 0 | Efecto: 0 apagado, 1–19 efectos, 20 color por tecla |
| 1–3 | Color |
| 8 | 0 color fijo, 1 multicolor |
| 9, 10 | Brillo y velocidad, 0–5 |
| 11 | Dirección: 0, o 1. El 2 se trata como 1 (F, T) |

El firmware 1.55 no lee los bytes 4–7 ni el 12: el «segundo color» de hec no existe en este teclado.

**La lectura no devuelve lo escrito** (F, T). `13` informa del estado activo, que también cambia con Fn:

- Apagado se escribe 0 y se lee 21.
- Un color fijo propio se lee como `FF FF FF` multicolor. hec lo pierde así al reconectar.
- Con multicolor activo también se lee `FF FF FF`, aunque se guardara otro color.

La copia guardada sí se puede leer: `12` con offset `0200` cae en `9800`. Ultra HE la usa para recuperar el color cuando el efecto activo coincide con el guardado.

Color por tecla (`14`, `24`): 128 registros `índice, R, G, B`.

## Calibración (`64`, `65`)

`64` empieza. Mientras dura, el teclado **no escribe teclas** y envía por cada una:

```text
55 FB  índice  hecha  reposo(u16)  fondo(u16)  lectura(u16)  recorrido(u16)  22
```

`hecha` pasa a 1 cuando el recorrido llega casi al fondo. `65` guarda y termina. Las teclas que no se pulsan conservan su calibración anterior (F). Si el programa muere a media calibración, el teclado sigue mudo hasta recibir `65` o desconectarse. Un `65` sin `64` previo solo guarda la calibración que está en uso (F), así que se puede enviar ante la duda.
