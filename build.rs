//! Convierte los SVG de `assets/` en lo que dibuja la ventana.
//!
//! - `OUT_DIR/icon.png`: el icono de la aplicación, de `assets/icon.svg`.
//! - `OUT_DIR/icons.rs`: el enum `Icon`, con una variante por cada SVG de `assets/icons/` y
//!   su máscara. Añadir un icono es añadir su archivo. Ver `docs/UI.md`.

#![expect(
    clippy::expect_used,
    reason = "si falta un archivo, la compilación falla; no hay a quién devolver el error"
)]

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs};

use resvg::tiny_skia::{FillRule, Paint, PathBuilder, PathSegment, Pixmap, Point, Transform};
use resvg::usvg;

const APP_ICON: &str = "assets/icon.svg";
const ICONS: &str = "assets/icons";

/// Lado de la máscara que la ventana reduce al tamaño que necesite.
const MASK: u32 = 72;
/// Lado de un icono en una pantalla al 100 %. A ese tamaño se ajusta a los píxeles.
const FIT: u32 = 18;
/// Cuántas veces más grande se dibuja el ajustado antes de promediarlo.
const SAMPLES: u32 = 8;
/// Lado de la cuadrícula en la que dibuja Phosphor.
const GRID: f32 = 256.0;

fn main() {
    println!("cargo::rerun-if-changed={APP_ICON}");
    println!("cargo::rerun-if-changed={ICONS}");
    println!("cargo::rerun-if-changed=build.rs");
    // Las direcciones que se corrigen al cargar el programa, en formato compacto: 200 KB menos.
    // Lo entiende glibc desde la 2.36.
    println!("cargo::rustc-link-arg-bins=-Wl,-z,pack-relative-relocs");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));

    let png = render(&load(Path::new(APP_ICON)), 256)
        .encode_png()
        .expect("codificar el icono");
    fs::write(out.join("icon.png"), png).expect("escribir icon.png");

    let mut files: Vec<PathBuf> = fs::read_dir(ICONS)
        .expect("leer assets/icons")
        .map(|entry| entry.expect("leer assets/icons").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
        .collect();
    files.sort();
    let (mut variants, mut masks) = (String::new(), String::new());
    for file in files {
        let name = file
            .file_stem()
            .and_then(|name| name.to_str())
            .expect("nombre del icono");
        let mask = out.join(format!("{name}.mask"));
        fs::write(&mask, icon(&load(&file))).expect("escribir la máscara");
        let variant = variant(name);
        writeln!(variants, "    {variant},").expect("escribir en memoria");
        writeln!(
            masks,
            "            Self::{variant} => include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}.mask\")),"
        )
        .expect("escribir en memoria");
    }
    let code = format!(
        "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\n\
         pub enum Icon {{\n{variants}}}\n\n\
         const MASK: usize = {MASK};\n\
         const FIT: usize = {FIT};\n\n\
         impl Icon {{\n\
         \x20   /// La máscara grande y, detrás, la ajustada: un byte de opacidad por píxel.\n\
         \x20   const fn mask(self) -> &'static [u8; MASK * MASK + FIT * FIT] {{\n\
         \x20       match self {{\n{masks}        }}\n    }}\n}}\n"
    );
    fs::write(out.join("icons.rs"), code).expect("escribir icons.rs");
}

/// `arrow-fat-up` es `ArrowFatUp`.
fn variant(name: &str) -> String {
    name.split('-')
        .map(|word| {
            let (first, rest) = word.split_at(1);
            first.to_uppercase() + rest
        })
        .collect()
}

fn load(path: &Path) -> usvg::Tree {
    let data = fs::read(path).expect("leer el SVG");
    usvg::Tree::from_data(
        &data,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn render(tree: &usvg::Tree, side: u32) -> Pixmap {
    let mut pixmap = Pixmap::new(side, side).expect("un lado mayor que 0");
    let scale = side as f32 / tree.size().width();
    resvg::render(
        tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap
}

/// De cada icono solo queda la forma: el color lo pone la ventana.
fn icon(tree: &usvg::Tree) -> Vec<u8> {
    let mut paths = Vec::new();
    collect(tree.root(), &mut paths);
    let mut bytes: Vec<u8> = render(tree, MASK)
        .pixels()
        .iter()
        .map(|pixel| pixel.alpha())
        .collect();
    bytes.extend(averaged(&fitted(&paths)));
    bytes
}

fn collect<'a>(group: &'a usvg::Group, paths: &mut Vec<&'a usvg::Path>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => collect(group, paths),
            usvg::Node::Path(path) => paths.push(path),
            _ => {}
        }
    }
}

/// El icono para una pantalla al 100 %, [`SAMPLES`] veces más grande. Las líneas conservan su
/// grosor, píxel y medio, pero lo que va recto se centra en el borde entre dos píxeles y cubre
/// los dos por igual. Solo reducida, una línea llena un píxel y deja otro borroso al lado.
fn fitted(paths: &[&usvg::Path]) -> Pixmap {
    let scale = FIT as f32 / GRID;
    let [columns, rows] = straight(paths);
    let place =
        |point: Point| Point::from_xy(fit(&columns, point.x, scale), fit(&rows, point.y, scale));
    let mut large = Pixmap::new(FIT * SAMPLES, FIT * SAMPLES).expect("un lado mayor que 0");
    let enlarge = scale * SAMPLES as f32;
    let transform = Transform::from_scale(enlarge, enlarge);
    for path in paths {
        let mut moved = PathBuilder::new();
        for segment in path.data().segments() {
            match segment {
                PathSegment::MoveTo(end) => {
                    let end = place(end);
                    moved.move_to(end.x, end.y);
                }
                PathSegment::LineTo(end) => {
                    let end = place(end);
                    moved.line_to(end.x, end.y);
                }
                PathSegment::QuadTo(control, end) => {
                    let (control, end) = (place(control), place(end));
                    moved.quad_to(control.x, control.y, end.x, end.y);
                }
                PathSegment::CubicTo(first, second, end) => {
                    let (first, second, end) = (place(first), place(second), place(end));
                    moved.cubic_to(first.x, first.y, second.x, second.y, end.x, end.y);
                }
                PathSegment::Close => moved.close(),
            }
        }
        let moved = moved.finish().expect("el trazo tenía puntos");
        let paint = Paint::default();
        if let Some(stroke) = path.stroke() {
            large.stroke_path(&moved, &paint, &stroke.to_tiny_skia(), transform, None);
        }
        if path.fill().is_some() {
            large.fill_path(&moved, &paint, FillRule::Winding, transform, None);
        }
    }
    large
}

/// La opacidad media de cada cuadro de [`SAMPLES`] píxeles.
fn averaged(large: &Pixmap) -> Vec<u8> {
    (0..FIT * FIT)
        .map(|at| {
            let (left, top) = (at % FIT * SAMPLES, at / FIT * SAMPLES);
            let sum: u32 = (top..top + SAMPLES)
                .flat_map(|y| (left..left + SAMPLES).filter_map(move |x| large.pixel(x, y)))
                .map(|pixel| u32::from(pixel.alpha()))
                .sum();
            (sum / (SAMPLES * SAMPLES)) as u8
        })
        .collect()
}

/// Dónde van rectas las líneas, en vertical y en horizontal, por orden. Los lados de una curva
/// también cuentan: un círculo se ve nítido cuando sus cuatro lados lo están.
fn straight(paths: &[&usvg::Path]) -> [Vec<f32>; 2] {
    let mut found = [Vec::new(), Vec::new()];
    let mut line = |from: Point, to: Point| {
        let (across, down) = ((from.x - to.x).abs(), (from.y - to.y).abs());
        if across < 0.2 && down > 0.2 {
            found[0].push(from.x);
        } else if down < 0.2 && across > 0.2 {
            found[1].push(from.y);
        }
    };
    for path in paths {
        let (mut start, mut last) = (Point::zero(), Point::zero());
        for segment in path.data().segments() {
            match segment {
                PathSegment::MoveTo(end) => (start, last) = (end, end),
                PathSegment::LineTo(end) => {
                    line(last, end);
                    last = end;
                }
                PathSegment::QuadTo(control, end) => {
                    line(last, control);
                    line(end, control);
                    last = end;
                }
                PathSegment::CubicTo(first, second, end) => {
                    line(last, first);
                    line(end, second);
                    last = end;
                }
                PathSegment::Close => {
                    line(last, start);
                    last = start;
                }
            }
        }
    }
    for places in &mut found {
        places.sort_by(f32::total_cmp);
        places.dedup_by(|next, kept| (*next - *kept).abs() < 1.0);
    }
    found
}

/// Mueve `at` para que cada sitio de `straight` caiga en el borde de un píxel y lo que está
/// entre dos conserve su parte del camino. Cuenta desde el centro: las dos mitades se mueven
/// igual.
fn fit(straight: &[f32], at: f32, scale: f32) -> f32 {
    let middle = GRID / 2.0;
    let whole = |place: f32| middle + ((place - middle) * scale).round() / scale;
    let next = straight.partition_point(|place| *place <= at);
    match (&straight[..next], &straight[next..]) {
        ([.., before], [after, ..]) => {
            let share = (at - before) / (after - before);
            whole(*before) + share * (whole(*after) - whole(*before))
        }
        ([.., only], []) | ([], [only, ..]) => at + whole(*only) - only,
        ([], []) => at,
    }
}
