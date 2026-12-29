//! El dibujo del teclado. Cada página decide qué enseña en las teclas.

use std::collections::BTreeSet;

use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, Role, Sense, Stroke,
    StrokeKind, TextStyle, Ui, Vec2, WidgetInfo,
};

use super::legend::{self, Legend};
use super::theme;
use crate::model::{COLUMNS, Key, ROWS, keys};

/// Lo que se ve en una tecla.
pub struct Cap {
    pub legend: Legend,
    pub color: Color32,
    /// Texto pequeño arriba a la izquierda.
    pub corner: String,
    /// Texto pequeño abajo.
    pub note: String,
    pub note_color: Color32,
    pub fill: Color32,
    /// Cuánto se llena desde abajo, de 0 a 1.
    pub level: f32,
    /// Tiene algo propio, distinto de lo de fábrica.
    pub marked: bool,
    /// Lo que sale al pasar por encima.
    pub tip: String,
}

impl Default for Cap {
    fn default() -> Self {
        Self {
            legend: Legend::new(),
            color: theme::TEXT,
            corner: String::new(),
            note: String::new(),
            note_color: theme::MUTED,
            fill: theme::SURFACE,
            level: 0.0,
            marked: false,
            tip: String::new(),
        }
    }
}

const GAP: f32 = 4.0;
const MARGIN: f32 = 10.0;

/// Dibuja el teclado y cambia `selection` con el ratón: clic para una tecla, Ctrl o Mayús para
/// sumar, y arrastrar para varias.
pub fn show(ui: &mut Ui, selection: &mut BTreeSet<u8>, cap: impl Fn(&Key) -> Cap) {
    let width = ui.available_width() - 2.0 * MARGIN;
    // El panel de debajo también necesita sitio.
    let height = (ui.available_height() * 0.44).max(180.0);
    let unit = (width / COLUMNS)
        .min(height / f32::from(ROWS))
        .clamp(30.0, 64.0)
        .floor();
    let size = Vec2::new(unit * COLUMNS, unit * f32::from(ROWS)) + Vec2::splat(2.0 * MARGIN);
    ui.vertical_centered(|ui| {
        let (area, back) = ui.allocate_exact_size(size, Sense::click_and_drag());
        ui.painter().rect(
            area,
            10,
            theme::INPUT,
            Stroke::new(1.0, theme::BORDER),
            StrokeKind::Inside,
        );
        let add = ui.input(|input| input.modifiers.command || input.modifiers.shift);
        let place = |key: &Key| {
            let corner =
                area.min + Vec2::splat(MARGIN) + Vec2::new(key.x * unit, f32::from(key.row) * unit);
            Rect::from_min_size(corner, Vec2::new(key.width * unit, unit)).shrink(GAP / 2.0)
        };
        drag(ui, &back, selection, add, place);
        if back.clicked() && !add {
            selection.clear();
        }
        for key in keys() {
            let rect = place(key);
            let cap = cap(key);
            let id = Id::unique(("key", key.index));
            let response = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if response.clicked() {
                if !add {
                    selection.clear();
                    selection.insert(key.index);
                } else if !selection.remove(&key.index) {
                    selection.insert(key.index);
                }
            }
            let selected = selection.contains(&key.index);
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &cap.tip));
            paint(ui, rect, &cap, selected, response.hovered());
            if !cap.tip.is_empty() {
                response.on_hover_text(&cap.tip);
            }
        }
    });
}

/// Seleccionar arrastrando un recuadro.
fn drag(
    ui: &Ui,
    back: &eframe::egui::Response,
    selection: &mut BTreeSet<u8>,
    add: bool,
    place: impl Fn(&Key) -> Rect,
) {
    if back.drag_started() && !add {
        selection.clear();
    }
    let (Some(from), Some(to), true) = (
        ui.input(|input| input.pointer.press_origin()),
        ui.input(|input| input.pointer.latest_pos()),
        back.dragged(),
    ) else {
        return;
    };
    let frame = Rect::from_two_pos(from, to);
    selection.extend(
        keys()
            .iter()
            .filter(|key| place(key).intersects(frame))
            .map(|key| key.index),
    );
    let painter = ui.ctx().layer_painter(eframe::egui::LayerId::new(
        eframe::egui::Order::Foreground,
        back.id,
    ));
    painter.rect(
        frame,
        2,
        theme::ACCENT.gamma_multiply(0.12),
        Stroke::new(1.0, theme::ACCENT),
        StrokeKind::Inside,
    );
}

fn paint(ui: &Ui, rect: Rect, cap: &Cap, selected: bool, hovered: bool) {
    let painter = ui.painter();
    let radius = CornerRadius::same(theme::RADIUS);
    // Con color propio, elegirla no puede taparlo.
    let colored = cap.fill != theme::SURFACE;
    let fill = if selected && !colored {
        theme::SELECTION
    } else if hovered && !colored {
        theme::HOVER
    } else {
        cap.fill
    };
    let border = if selected && colored {
        Stroke::new(2.0, theme::TEXT)
    } else if selected {
        Stroke::new(2.0, theme::ACCENT)
    } else if cap.marked || hovered {
        Stroke::new(1.0, theme::ACCENT)
    } else {
        Stroke::new(1.0, theme::BORDER)
    };
    let gap = if selected && colored { 4.0 } else { 0.0 };
    painter.rect_filled(rect.shrink(gap), radius, fill);
    if cap.level > 0.0 {
        let top = rect.bottom() - rect.height() * cap.level.min(1.0);
        painter
            .with_clip_rect(Rect::from_min_max(Pos2::new(rect.left(), top), rect.max))
            .rect_filled(rect, radius, theme::ACCENT.gamma_multiply(0.35));
    }
    painter.rect_stroke(rect, radius, border, StrokeKind::Inside);

    let inner = rect.shrink2(Vec2::new(4.0, 3.0));
    let small =
        |size: f32| FontId::proportional(size.min(TextStyle::Small.resolve(ui.style()).size));
    if !cap.corner.is_empty() {
        painter.with_clip_rect(rect).text(
            inner.min,
            Align2::LEFT_TOP,
            &cap.corner,
            small(rect.height() * 0.22),
            theme::MUTED,
        );
    }
    let mut center = inner;
    if !cap.note.is_empty() {
        let note = painter.with_clip_rect(rect).text(
            inner.center_bottom(),
            Align2::CENTER_BOTTOM,
            &cap.note,
            small(rect.height() * 0.28),
            cap.note_color,
        );
        center.max.y = note.top();
    } else if !cap.corner.is_empty() {
        center.min.y += rect.height() * 0.16;
    }
    legend::paint(painter, center, &cap.legend, cap.color);
}
