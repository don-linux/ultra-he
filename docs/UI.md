# La ventana

eframe y egui 0.38 con OpenGL. Seis páginas que comparten el dibujo del teclado (`board.rs`): cada una decide qué enseña en las teclas y qué panel va debajo.

| Archivo | Qué tiene |
| --- | --- |
| `mod.rs` | La aplicación: barras, navegación, diálogos y archivos |
| `worker.rs` | El hilo que habla con el teclado |
| `editor.rs` | La configuración que se edita y las teclas elegidas |
| `board.rs` | El teclado y la selección con el ratón |
| `legend.rs` | Qué se dibuja en una tecla: icono, texto o los dos |
| `listener.rs` | Captura de teclas para asignar y grabar macros |
| `widgets.rs`, `theme.rs`, `icons.rs` | Piezas, colores y letra, iconos |
| `pages/` | Una página por archivo |

## Letra

Ubuntu Sans va incluida (`assets/fonts/`, con su licencia) y es la única: eframe se compila sin `default_fonts`. 14 puntos para todo, 11 para lo secundario. `subpixel_binning` está apagado: egui colocaría cada letra en fracciones de píxel y, al 100 %, unas quedarían borrosas y otras no.

## Iconos

Son de [Phosphor](https://phosphoricons.com), grosor *bold*, licencia MIT. En `assets/icons/` están solo los que se usan. `build.rs` crea una variante de `Icon` por archivo y guarda su forma dos veces: grande, para cualquier escala, y ajustada a 18 píxeles, para que al 100 % las líneas caigan en píxeles enteros.

Para añadir uno: copiar el `.svg` de `raw/bold/` del repositorio de Phosphor. `arrow-fat-up.svg` pasa a ser `Icon::ArrowFatUp`. Si ya no se usa, el compilador avisa.

Toda tecla y toda acción tienen leyenda. Un test falla si alguna usa un carácter que la letra no tiene, que es lo que antes salía como un cuadro vacío.

## Colores

Las páginas piden un papel (`theme::MUTED`), no un color. El verde azulado marca lo elegido y lo cambiado; el ámbar, avisos; el rojo, errores.

## El hilo del teclado

`Worker` recibe `Job` y contesta `Notice`. La ventana nunca espera. Al cerrarla, `Drop` espera a que termine lo que esté en curso y, si había una calibración, la acaba: si no, el teclado se quedaría sin escribir.

`App::new` recibe cómo encontrar y abrir el teclado y dónde guardar los archivos. Así los tests usan la ventana entera con un teclado simulado y sin tocar la carpeta personal.
