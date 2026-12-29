# Ultra HE

Configura el teclado **AULA MINI 60 HE PRO** en Linux, sin navegador ni internet.

![Página de teclas](docs/images/teclas.png)

- **Teclas:** cambia lo que hace cada una, sola o con Fn.
- **Actuación:** cuánto hay que hundir cada tecla, Rapid Trigger y el switch que lleva.
- **Avanzadas:** SOCD, Rappy Snappy, DKS, Mod-Tap y alternar.
- **Macros:** grábalas pulsando teclas o edítalas paso a paso, también con el ratón.
- **Luz:** los efectos del teclado o un color para cada tecla.
- **Sistema:** velocidad de respuesta, zonas muertas, suspensión y calibración.

Todo queda guardado en el teclado, así que funciona igual en cualquier equipo. Antes de cada cambio se guarda un respaldo, y se pueden abrir los perfiles exportados desde la web de AULA.

| | |
| --- | --- |
| ![Actuación](docs/images/actuacion.png) | ![Luz](docs/images/luz.png) |

## Instalar

Descarga el paquete de la [última versión](https://github.com/don-linux/ultra-he/releases/latest).

**Debian 13, Ubuntu 24.04 o posterior**

```sh
sudo apt install ./ultra-he-*.deb
```

**Fedora 40 o posterior**

```sh
sudo dnf install ./ultra-he-*.rpm
```

Después desconecta el teclado y vuelve a conectarlo una vez.

También hay un AppImage que no se instala. La primera vez hay que darle permiso para usar el teclado:

```sh
chmod +x ultra-he-*.AppImage
./ultra-he-*.AppImage --appimage-extract usr/lib/udev/rules.d/70-ultra-he.rules
sudo cp squashfs-root/usr/lib/udev/rules.d/70-ultra-he.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
```

## Usar

Conecta el teclado por cable o con su receptor de 2.4 GHz y abre **Ultra HE**. Haz los cambios que quieras y pulsa **Escribir**: hasta entonces, el teclado no cambia.

Por Bluetooth no se puede configurar.

## Licencia

[MIT](LICENSE). La letra es Ubuntu Sans y los iconos son de Phosphor, cada uno con su licencia en `assets/`. Este proyecto no es de AULA ni tiene relación con ella.
