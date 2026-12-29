//! Las piezas con las que se hacen todas las páginas.

use eframe::egui::{
    Align, AtomExt, Atoms, Button, Color32, Frame, Label, Layout, Margin, Popup,
    PopupCloseBehavior, Response, RichText, Role, ScrollArea, Sense, Slider, Stroke, StrokeKind,
    TextStyle, Ui, Vec2, WidgetInfo, WidgetText,
};

use eframe::egui::style::StyleModifier;

use super::icons::Icon;
use super::{legend, theme};
use crate::model::Action;

/// Un grupo de ajustes con su título.
pub fn card<R>(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(8)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            // En columnas, egui justifica el texto y estira los botones.
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.label(RichText::new(title).size(15.0).color(theme::TEXT));
                ui.add_space(2.0);
                content(ui)
            })
            .inner
        })
        .inner
}

/// Una aclaración corta bajo un ajuste.
pub fn hint(ui: &mut Ui, text: impl Into<String>) {
    ui.add(Label::new(RichText::new(text).size(12.5).color(theme::MUTED)).wrap());
}

pub fn warning(ui: &mut Ui, text: impl Into<String>) {
    ui.horizontal_wrapped(|ui| {
        ui.add(Icon::Warning.image(ui.ctx(), theme::WARNING));
        ui.label(RichText::new(text).size(12.5).color(theme::WARNING));
    });
}

/// El nombre de un ajuste a la izquierda y su control a la derecha.
pub fn row<R>(ui: &mut Ui, name: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.with_layout(Layout::right_to_left(Align::Center), control)
            .inner
    })
    .inner
}

/// Un botón con icono. Sin texto, `name` sale al pasar por encima.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    let tint = if ui.is_enabled() {
        theme::TEXT
    } else {
        theme::MUTED
    };
    let button = Button::image(icon.image(ui.ctx(), tint)).frame_when_inactive(false);
    let response = ui.add(button).on_hover_text(name);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    response
}

pub fn button(ui: &mut Ui, icon: Icon, text: &str) -> Response {
    ui.add(Button::image_and_text(
        icon.image(ui.ctx(), theme::TEXT),
        text,
    ))
}

/// La acción principal de la ventana o de un diálogo.
pub fn primary(ui: &mut Ui, enabled: bool, icon: Icon, text: &str) -> Response {
    let (fill, color) = if enabled {
        (theme::ACCENT, theme::ON_ACCENT)
    } else {
        (theme::SURFACE, theme::MUTED)
    };
    ui.add_enabled(
        enabled,
        Button::image_and_text(
            icon.image(ui.ctx(), color),
            RichText::new(text).color(color),
        )
        .fill(fill)
        .stroke(Stroke::new(1.0, if enabled { fill } else { theme::BORDER })),
    )
}

/// Un botón que se queda marcado.
pub fn choice(ui: &mut Ui, selected: bool, atoms: Atoms<'_>) -> Response {
    let (fill, border) = if selected {
        (theme::SELECTION, theme::ACCENT)
    } else {
        (theme::SURFACE, theme::BORDER)
    };
    // `fill` fija el color también al pasar por encima; el borde del tema ya lo enseña.
    let button = Button::selectable(selected, atoms).frame_when_inactive(true);
    let button = if selected {
        button.fill(fill).stroke(Stroke::new(1.0, border))
    } else {
        button
    };
    ui.add(button)
}

/// Elegir una de pocas opciones. Dice si cambió.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    options: impl IntoIterator<Item = (T, impl Into<WidgetText>)>,
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        for (value, name) in options {
            let atoms = Atoms::new(name.into());
            if choice(ui, *current == value, atoms).clicked() && *current != value {
                *current = value;
                changed = true;
            }
        }
    });
    changed
}

/// Un interruptor con su nombre. Dice si cambió.
pub fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> bool {
    row(ui, name, |ui| {
        let size = Vec2::new(36.0, 20.0);
        let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
        if response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, name));
        let part = ui.ctx().animate_bool_responsive(response.id, *on);
        let fill = theme::PRESSED.lerp_to_gamma(theme::ACCENT, part);
        let radius = rect.height() / 2.0;
        let border = if response.hovered() || response.has_focus() {
            theme::ACCENT
        } else {
            theme::BORDER
        };
        ui.painter().rect(
            rect,
            radius,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let x = rect.left() + radius + part * (rect.width() - 2.0 * radius);
        let knob = if *on { theme::ON_ACCENT } else { theme::TEXT };
        ui.painter()
            .circle_filled(eframe::egui::pos2(x, rect.center().y), radius - 4.0, knob);
        response.changed()
    })
}

/// Un deslizador de milímetros sobre un valor en centésimas. Dice si cambió.
pub fn millimeters(
    ui: &mut Ui,
    value: &mut u16,
    range: std::ops::RangeInclusive<u16>,
    step: u16,
) -> bool {
    let mut shown = f64::from(*value) / 100.0;
    let limits = f64::from(*range.start()) / 100.0..=f64::from(*range.end()) / 100.0;
    let slider = Slider::new(&mut shown, limits)
        .step_by(f64::from(step) / 100.0)
        .fixed_decimals(2)
        .suffix(" mm");
    if !ui.add(slider).changed() {
        return false;
    }
    let new = (shown * 100.0).round() as u16;
    let changed = new != *value;
    *value = new;
    changed
}

/// Icono y nombre de una acción.
pub fn action_atoms(ui: &Ui, action: Action, color: Color32) -> Atoms<'static> {
    let mut atoms = Atoms::new(());
    for icon in legend::icons(action) {
        atoms.push_right(
            icon.image(ui.ctx(), color)
                .atom_size(Vec2::splat(super::icons::SIZE)),
        );
    }
    atoms.push_right(RichText::new(action.name()).color(color));
    atoms
}

/// Las acciones de un grupo, para elegir una.
pub fn chips(ui: &mut Ui, actions: &[Action], current: Option<Action>) -> Option<Action> {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for action in actions {
            let atoms = action_atoms(ui, *action, theme::TEXT);
            if choice(ui, current == Some(*action), atoms).clicked() {
                chosen = Some(*action);
            }
        }
    });
    chosen
}

/// Qué modificadores acompañan a una tecla. Dice si cambió.
pub fn modifiers(ui: &mut Ui, mods: &mut u8) -> bool {
    let before = *mods;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        ui.label(RichText::new("Junto con").color(theme::MUTED));
        for bit in 0..8 {
            let name = Action::press(0xE0 + bit).name();
            if choice(ui, *mods & (1 << bit) != 0, Atoms::new(name)).clicked() {
                *mods ^= 1 << bit;
            }
        }
    });
    *mods != before
}

/// Un botón que abre una lista de acciones por grupos. Con `combine`, las teclas aceptan
/// modificadores.
pub fn action_picker(
    ui: &mut Ui,
    current: Option<Action>,
    groups: &[(&str, Vec<Action>)],
    combine: bool,
) -> Option<Action> {
    let atoms = match current {
        Some(action) => action_atoms(ui, action, theme::TEXT),
        None => Atoms::new(RichText::new("Elegir…").color(theme::MUTED)),
    };
    let button = ui.add(Button::new(atoms).min_size(Vec2::new(96.0, 0.0)));
    Popup::menu(&button)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(560.0)
        // El estilo de menú quita el marco a los botones, y aquí hay muchos juntos.
        .style(StyleModifier::default())
        .frame(Frame::popup(ui.style()).inner_margin(Margin::same(12)))
        .show(|ui| {
            let (mut mods, key) = match current {
                Some(Action::Key {
                    mods,
                    hid: hid @ 1..,
                }) if combine => (mods, Some(hid)),
                _ => (0, None),
            };
            if let Some(hid) = key
                && modifiers(ui, &mut mods)
            {
                return Some(Action::Key { mods, hid });
            }
            let mut chosen = None;
            ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                for (name, actions) in groups {
                    ui.label(
                        RichText::new(*name)
                            .text_style(TextStyle::Small)
                            .color(theme::MUTED),
                    );
                    chosen = chosen.or(chips(ui, actions, current));
                }
            });
            if chosen.is_some() {
                ui.close();
            }
            match chosen {
                Some(Action::Key { mods: 0, hid }) if hid != 0 => Some(Action::Key { mods, hid }),
                other => other,
            }
        })
        .and_then(|popup| popup.inner)
}
