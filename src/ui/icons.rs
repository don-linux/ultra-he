//! Iconos de Phosphor. `build.rs` guarda la forma de cada uno; aquí se reduce a los píxeles
//! exactos que va a ocupar y se tiñe.

use eframe::egui::epaint::{FontColorTransferFunction, RectShape};
use eframe::egui::{
    Color32, ColorImage, Context, Id, Image, Painter, Pos2, Rect, TextureHandle, TextureOptions,
    Vec2,
};

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// Lado con el que se dibujan, en puntos.
pub const SIZE: f32 = FIT as f32;

impl Icon {
    /// El icono en blanco, `side` píxeles de lado. `edges` dice cuán opaco es un píxel que una
    /// línea cubre en parte.
    fn pixels(self, side: usize, edges: FontColorTransferFunction) -> ColorImage {
        let (mask, fitted) = self.mask().split_at(MASK * MASK);
        if side != FIT {
            return shrink(mask, side, edges);
        }
        let pixels = fitted
            .iter()
            .map(|alpha| edges.color_from_coverage(f32::from(*alpha) / 255.0))
            .collect();
        ColorImage::new([side, side], pixels)
    }

    /// Un téxel por píxel de `size` puntos. Cada tamaño se sube una vez y se conserva.
    fn texture(self, ctx: &Context, size: f32) -> TextureHandle {
        let pixels = ((size * ctx.pixels_per_point()).round() as usize).clamp(1, MASK);
        let id = Id::unique(("ultra-he-icon", self, pixels));
        if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
            return texture;
        }
        // La misma corrección que la letra de al lado: sobre fondo oscuro, el borde de una
        // línea clara parece más fino de lo que es.
        let edges = ctx
            .global_style()
            .visuals
            .text_options
            .color_transfer_function;
        let texture = ctx.load_texture(
            format!("{self:?}-{pixels}"),
            self.pixels(pixels, edges),
            TextureOptions::LINEAR,
        );
        ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
        texture
    }

    /// Para ponerlo dentro de un botón o junto a un texto.
    pub fn image(self, ctx: &Context, tint: Color32) -> Image<'static> {
        let size = whole_pixels(ctx, SIZE);
        Image::new(&self.texture(ctx, size))
            .fit_to_exact_size(Vec2::splat(size))
            .tint(tint)
    }

    pub fn paint(self, painter: &Painter, center: Pos2, size: f32, tint: Color32) {
        let ctx = painter.ctx();
        let size = whole_pixels(ctx, size);
        let place = Rect::from_center_size(center, Vec2::splat(size));
        let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        // No es `Painter::image`: egui lleva un rectángulo a píxeles enteros, y una malla no.
        painter.add(
            RectShape::filled(place, 0.0, tint).with_texture(self.texture(ctx, size).id(), whole),
        );
    }
}

/// El tamaño más cercano que ocupa píxeles enteros: a 22.5, el icono se estiraría.
fn whole_pixels(ctx: &Context, size: f32) -> f32 {
    let scale = ctx.pixels_per_point();
    (size * scale).round() / scale
}

/// Cada píxel es la media de lo que cubre. egui no hace mipmaps, así que la GPU leería cuatro
/// téxeles de los muchos que tocan y las líneas saldrían dentadas.
fn shrink(mask: &[u8], side: usize, edges: FontColorTransferFunction) -> ColorImage {
    let step = MASK as f32 / side as f32;
    // Qué cubre de la máscara cada píxel de una fila o de una columna, y en qué parte.
    let covered: Vec<Vec<(usize, f32)>> = (0..side)
        .map(|pixel| {
            let (start, end) = (pixel as f32 * step, (pixel + 1) as f32 * step);
            (start as usize..(end.ceil() as usize).min(MASK))
                .map(|at| (at, (end.min((at + 1) as f32) - start.max(at as f32)) / step))
                .collect()
        })
        .collect();
    let average = |rows: &[(usize, f32)], columns: &[(usize, f32)]| {
        let mut coverage = 0.0;
        for &(y, height) in rows {
            for &(x, width) in columns {
                coverage += f32::from(mask[y * MASK + x]) / 255.0 * width * height;
            }
        }
        edges.color_from_coverage(coverage)
    };
    let pixels = covered
        .iter()
        .flat_map(|rows| covered.iter().map(|columns| average(rows, columns)))
        .collect();
    ColorImage::new([side, side], pixels)
}
