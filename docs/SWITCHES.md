# Switches

El teclado guarda un número de eje por tecla. De él dependen la curva con la que convierte la lectura en milímetros y el recorrido máximo.

| Eje | Nombre | Recorrido |
| --- | --- | --- |
| 0 | El de fábrica | 3.40 mm |
| 1 | Madera gris | 3.30 mm |
| 2 | Jade Pro | 3.30 mm |
| 3 | Magneto | 3.30 mm |
| 4 | Emperador negro | 3.40 mm |
| 5 | Nube espiritual | 3.40 mm |
| 6 | Nube de humo | 3.40 mm |
| 7 | Nube de viento | 3.40 mm |
| 8 | Nube de hielo | 3.40 mm |

Los nombres vienen del driver web y los recorridos, del firmware 1.55. Es el recorrido que el teclado mide, no el del switch: un Jade Pro recorre 3.50 mm.

**El de fábrica** lo dice el modelo que devuelve el teclado: 15 es el eje 6 y cualquier otro, el 7. Los dos recorren lo mismo.

**Jade Ultra** no existe para el teclado. Ultra HE lo guarda como Jade Pro, no deja pasar de 3.20 mm y anota qué teclas lo llevan en `~/.config/ultra-he/switch-map.json` y en cada perfil.

**Cambiar el eje borra la calibración de esa tecla.** Hay que calibrarla después.

Al elegir un switch con menos recorrido, `Session::set_switch` baja los valores que ya no caben.
