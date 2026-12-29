# Paquetes

Linux x86-64: `.deb`, `.rpm`, AppImage y `.tar.gz`. Se construyen en Ubuntu 24.04, así que necesitan glibc 2.39: Debian 13, Ubuntu 24.04, Fedora 40 o posterior.

| Archivo | Para |
| --- | --- |
| `Cargo.toml`, `[package.metadata.deb]` y `[package.metadata.generate-rpm]` | Contenido y dependencias |
| `packaging/ultra-he.desktop`, `assets/icon.svg` | Entrada del menú. El nombre `ultra-he` tiene que coincidir con el `app_id` de la ventana |
| `packaging/deb/`, `packaging/rpm/` | Recargan udev al instalar y al quitar |
| `udev/70-aula-mini60.rules` | Permiso para abrir el teclado |
| `LICENSE` y las de `assets/` | La letra y los iconos van dentro del binario: sus licencias acompañan a cada paquete |
| `.github/workflows/build.yml` | Los cuatro paquetes, igual en un pull request que en un release |

```sh
cargo install --locked cargo-deb
cargo deb                      # target/debian/ultra-he_*.deb
```

## Dependencias

El binario solo enlaza libc, libm, libgcc y libudev. Las demás bibliotecas las abre al ejecutarse, y ninguna herramienta las detecta: por eso están escritas a mano, las mismas en el `.deb` y en el `.rpm`.

| Biblioteca | Quién la abre |
| --- | --- |
| `libwayland-client`, `libwayland-egl`, `libxkbcommon` | Ventana en Wayland |
| `libX11`, `libX11-xcb`, `libxcb`, `libXcursor`, `libXi`, `libXrender`, `libxkbcommon-x11` | Ventana en X11 |
| `libEGL`, `libGL` | Dibujo |
| `libdbus-1` | Diálogos de abrir y guardar, a través de `xdg-desktop-portal` |

Al actualizar eframe o rfd, comprobar la lista. Con el binario de depuración: al optimizar, algún nombre deja de verse.

```sh
strings -a target/debug/ultra-he | grep -oE 'lib[A-Za-z0-9+-]+\.so\.[0-9]+' | sort -u
```

## Regla udev

Da acceso a quien tiene la sesión abierta (`uaccess`), no a todos los usuarios. Por cable abre solo la interfaz `02`, la de configuración: por las otras pasa lo que se teclea. Del receptor no se ha podido comprobar cuál es, así que las abre todas.

El AppImage y el `.tar.gz` la traen, pero hay que copiarla a mano a `/etc/udev/rules.d/70-ultra-he.rules`.

## Workflows

`ci.yml` corre en cada pull request y `release.yml` con cada tag `v*` ([HOW-TO-CHANGELOG.md](HOW-TO-CHANGELOG.md)). Los dos pasan antes actionlint y zizmor (`--persona auditor`). Las acciones van fijadas por su SHA.
