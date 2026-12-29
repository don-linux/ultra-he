# Perfiles y respaldos

Un perfil y un respaldo son el mismo archivo. Abrir uno no escribe en el teclado: deja los cambios pendientes hasta pulsar «Escribir».

## Formato

```json
{
  "format": "ultra-he",
  "version": 3,
  "firmware": "1.55",
  "summary": ["Bloq Mayús: normal «Ctrl»", "A: actúa a 0.80 mm, Rapid Trigger"],
  "jade_ultra": [49],
  "tables": { "keys": "00000000…", "light": "0b ff…" }
}
```

- `tables`: cada tabla en hexadecimal, sin los ceros del final. Las claves son `globals`, `keys`, `light`, `colors`, `macros`, `fn`, `actuation` y `dks`. Si falta una, esa parte no se toca.
- `jade_ultra`: índices de las teclas con ese switch ([SWITCHES.md](SWITCHES.md)).
- `summary`: para leerlo una persona. Ultra HE lo escribe y nunca lo lee.

La calibración no está en el archivo: es de cada teclado.

## Qué se comprueba al abrir

- Se rechaza una versión distinta, una tabla más larga de lo que cabe, un efecto de luz que no existe y una tasa con la que el teclado dejaría de escribir.
- Se recortan al máximo permitido la actuación, las zonas muertas, el brillo y la velocidad.
- Los perfiles de `hekit`, como se llamaba antes el programa, no se abren, y el mensaje lo dice.

## Los del driver web

Se reconocen porque no llevan `format`. Es obligatorio `RTlist`; el resto es opcional. Además de lo anterior:

- El nombre y el `productId` tienen que ser de este teclado.
- Los modificadores mal guardados pasan a máscara y el índice de macros se rehace.
- De `zone` solo se toman las zonas muertas.

## Respaldos

Antes de cada escritura se guarda lo que tenía el teclado en `~/.local/share/ultra-he/backups/`, o en `ULTRA_HE_BACKUP_DIR`, con la fecha en UTC como nombre. Si no se puede guardar, no se escribe. Si es igual al último, no se repite.
