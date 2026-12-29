//! Colores, tamaños y letra de la ventana. Las páginas piden un papel (`MUTED`), no un color.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Stroke,
    TextStyle, Vec2, Visuals,
};

/// Fondo de la ventana.
pub const BACKGROUND: Color32 = Color32::from_rgb(0x0E, 0x11, 0x16);
/// Tarjetas y teclas.
pub const SURFACE: Color32 = Color32::from_rgb(0x16, 0x1B, 0x22);
pub const HOVER: Color32 = Color32::from_rgb(0x1F, 0x26, 0x30);
pub const PRESSED: Color32 = Color32::from_rgb(0x28, 0x31, 0x40);
/// Campos donde se escribe un valor, y el hueco de los deslizadores.
pub const INPUT: Color32 = Color32::from_rgb(0x0A, 0x0D, 0x11);
pub const BORDER: Color32 = Color32::from_rgb(0x2A, 0x31, 0x3C);
pub const TEXT: Color32 = Color32::from_rgb(0xD7, 0xDC, 0xE2);
pub const MUTED: Color32 = Color32::from_rgb(0x8B, 0x94, 0x9E);
pub const ACCENT: Color32 = Color32::from_rgb(0x3F, 0xB6, 0xA8);
/// Texto sobre `ACCENT`.
pub const ON_ACCENT: Color32 = INPUT;
pub const SELECTION: Color32 = Color32::from_rgb(0x1F, 0x4E, 0x4A);
pub const WARNING: Color32 = Color32::from_rgb(0xE3, 0xB3, 0x41);
pub const ERROR: Color32 = Color32::from_rgb(0xF4, 0x70, 0x67);
pub const GOOD: Color32 = Color32::from_rgb(0x3F, 0xB9, 0x50);

pub const RADIUS: u8 = 6;

/// En puntos. Los 13 y 9 de egui se leen mal al 100 %.
const TEXT_SIZES: [(TextStyle, f32); 4] = [
    (TextStyle::Small, 11.0),
    (TextStyle::Body, 14.0),
    (TextStyle::Button, 14.0),
    (TextStyle::Heading, 18.0),
];

pub fn apply(ctx: &Context) {
    ctx.set_fonts(fonts());
    // Decide la aplicación, no la preferencia del sistema.
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals());
    ctx.global_style_mut(|style| {
        // egui espera a que el puntero esté del todo quieto, y una mano siempre lo mueve algo.
        style.interaction.show_tooltips_only_when_still = false;
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.window_margin = Margin::same(18);
        style.spacing.slider_width = 180.0;
        style.spacing.slider_rail_height = 6.0;
        for (text, size) in TEXT_SIZES {
            if let Some(font) = style.text_styles.get_mut(&text) {
                font.size = size;
            }
        }
    });
}

/// Ubuntu Sans, y detrás las de egui para lo que le falte.
fn fonts() -> FontDefinitions {
    const UI: &str = "ubuntu-sans";
    let mut fonts = FontDefinitions::default();
    let face = FontData::from_static(include_bytes!(
        "../../assets/fonts/ubuntu-sans/UbuntuSans-Regular.ttf"
    ));
    fonts.font_data.insert(UI.to_owned(), Arc::new(face));
    let faces = fonts.families.entry(FontFamily::Proportional).or_default();
    faces.retain(|face| face != "Ubuntu-Light");
    faces.insert(0, UI.to_owned());
    fonts
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    let widgets = &mut visuals.widgets;
    for (state, fill, border) in [
        (&mut widgets.noninteractive, SURFACE, BORDER),
        (&mut widgets.inactive, SURFACE, BORDER),
        (&mut widgets.hovered, HOVER, ACCENT),
        (&mut widgets.active, PRESSED, ACCENT),
        (&mut widgets.open, PRESSED, BORDER),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.0, TEXT);
        state.corner_radius = CornerRadius::same(RADIUS);
        // Al pasar por encima, un botón no crece ni empuja a los de al lado.
        state.expansion = 0.0;
    }
    // El hueco de un deslizador tiene que verse sobre su tarjeta.
    visuals.widgets.inactive.bg_fill = PRESSED;
    visuals.selection.bg_fill = SELECTION;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = ACCENT;
    visuals.faint_bg_color = SURFACE;
    visuals.extreme_bg_color = INPUT;
    visuals.text_edit_bg_color = Some(INPUT);
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = ERROR;
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = SURFACE;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.slider_trailing_fill = true;
    // egui dibujaría cada letra en una de cuatro fracciones de píxel, con espacios más
    // parejos. Al 100 %, eso deja un palo borroso aquí y nítido allá.
    visuals.text_options.subpixel_binning = false;
    visuals
}
