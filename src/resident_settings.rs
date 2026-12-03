//! Reorder the same grouped status items used by the capsule, including saved hidden items.
use crate::{
    app::App,
    bar_layout::*,
    paint::{self, Card, H},
    resident_date::ResidentDay,
    theme::{self, W},
};
use eframe::egui::{self, Color32, Rect};
mod components;
mod surface;
use components::Samples;
use surface::{slot_range, Surface};
fn builtin_defaults(side: bool, battery: bool) -> Vec<ResidentItem> {
    let preferred = match (side, battery) {
        (true, _) => [
            CLOCK,
            WEATHER,
            BLUETOOTH,
            BATTERY,
            PERFORMANCE,
            MUSIC,
            FOCUS,
            QUOTA,
            PET,
        ],
        (false, true) => DEFAULT_ORDER,
        (false, false) => [
            QUOTA,
            PET,
            CLOCK,
            WEATHER,
            BATTERY,
            MUSIC,
            FOCUS,
            PERFORMANCE,
            BLUETOOTH,
        ],
    };
    preferred.map(ResidentItem::Builtin).into()
}
fn crossing(from: usize, to: usize, cursor: egui::Pos2, cell: Rect) -> bool {
    cell.contains(cursor)
        && match from.cmp(&to) {
            std::cmp::Ordering::Less => cursor.x >= cell.center().x,
            std::cmp::Ordering::Greater => cursor.x <= cell.center().x,
            std::cmp::Ordering::Equal => false,
        }
}
impl App {
    pub(crate) fn resident_order_settings(&mut self, ui: &mut egui::Ui) {
        let defaults = builtin_defaults(self.side(), self.settings.show_battery);
        let mut order = self.settings.resident_order.clone();
        for item in &defaults {
            if !order.contains(item) {
                order.push(item.clone());
            }
        }
        ui.horizontal(|ui| {
            ui.label(crate::tr!("常驻顺序", "Status item order"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(crate::tr!("恢复默认", "Reset")).clicked() {
                    self.settings.resident_order.clear();
                    order = defaults;
                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                }
            });
        });
        ui.add_space(12.);
        let (samples, mut layout) = Samples::read(self, ui.ctx());
        let mut slots = Vec::with_capacity(order.len());
        let mut indices = Vec::with_capacity(order.len());
        for (idx, key) in order.iter().enumerate() {
            let slot = match key {
                ResidentItem::Builtin(slot) if layout.x.get(*slot).is_some_and(Option::is_some) => {
                    *slot
                }
                _ => continue,
            };
            slots.push(slot);
            indices.push(idx);
        }
        layout.reorder(&slots);
        let list_id = ui.id();
        let available = ui.available_width();
        let surface_width = (layout.width * 0.75 + 28.).max(available);
        let scrolling = surface_width > available + 0.5;
        let mut strip = |ui: &mut egui::Ui| {
            let surface = Surface::new(self, ui, layout.width, surface_width);
            let painter_id = ui.layer_id();
            let shapes_start = crate::skin_paint::shape_count(ui.ctx(), painter_id);
            let mut canvas = Card::new(ui, surface.body.min, surface.stage);
            canvas.s = surface.scale;
            let payload = egui::DragAndDrop::payload::<ResidentItem>(ui.ctx());
            let dragging = payload
                .as_deref()
                .and_then(|item| order.iter().position(|row| row == item));
            let cursor = ui.ctx().pointer_interact_pos();
            let held = ui.input(|i| i.pointer.primary_down());
            if scrolling && dragging.is_some() {
                if let Some(point) = cursor {
                    surface.reveal_edge(ui, point);
                }
            }
            let mut change = None;
            for (&idx, &slot) in indices.iter().zip(&slots) {
                let key = &order[idx];
                let Some((left, right)) = slot_range(&layout, slot) else {
                    continue;
                };
                let cell = canvas.rect(left - 5., 1., right - left + 10., 28.);
                let id = list_id.with(("resident-icon", slot));
                let hit = ui
                    .interact(cell, id, egui::Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::Grab);
                if hit.drag_started() {
                    hit.dnd_set_drag_payload(key.clone());
                }
                if let (Some(from), Some(pointer)) = (dragging, cursor) {
                    if held && surface.view.contains(pointer) && crossing(from, idx, pointer, cell)
                    {
                        change = Some((from, idx));
                    }
                }
                let is_dragged = dragging == Some(idx);
                let mut shift = 0.;
                if is_dragged {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if let Some(p) = cursor {
                        shift = surface.slot_offset(p, left, right, layout.width);
                    }
                } else if hit.hovered() {
                    ui.painter()
                        .rect_filled(cell, 6., Color32::from_white_alpha(18));
                }
                let x = layout.width / 2. + layout.x[slot].unwrap();
                let (active, name) = (samples.active(self, slot), samples.name(slot));
                let visual = canvas
                    .shifted(shift, 0.)
                    .faded(if active || is_dragged { 1. } else { 0.38 })
                    .ghost();
                samples.draw(self, &visual, &layout, slot, x);
                if is_dragged {
                    let anchor = egui::pos2(cell.center().x, surface.body.bottom() + 6.);
                    ui.painter().line_segment(
                        [anchor, anchor + egui::vec2(0., 6.)],
                        egui::Stroke::new(2., theme::BLUE),
                    );
                }
                hit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
                hit.on_hover_text(name);
            }
            if let Some(colors) = self.skin_palette() {
                let end = crate::skin_paint::shape_count(ui.ctx(), painter_id);
                crate::skin_paint::recolor_layer(
                    ui.ctx(),
                    painter_id,
                    &[(shapes_start, end)],
                    &colors,
                );
            }
            if let Some((from, to)) = change {
                let item = order.remove(from);
                order.insert(to, item);
                self.settings.resident_order.clone_from(&order);
                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
            }
            ui.painter().text(
                egui::pos2(surface.view.center().x, surface.stage.bottom() - 22.),
                egui::Align2::CENTER_CENTER,
                crate::tr!("按住组件左右拖动", "Drag items left or right"),
                theme::font(11., W::Regular),
                Color32::from_gray(160),
            );
        };
        if scrolling {
            egui::ScrollArea::horizontal()
                .id_salt("resident-strip")
                .drag_to_scroll(false)
                .show(ui, strip);
        } else {
            strip(ui);
        }
        ui.add_space(8.);
        ui.label(
            egui::RichText::new(crate::tr!(
                "灰色图标为暂未显示的组件；位置会保留。",
                "Hidden items appear gray and retain their position."
            ))
            .size(11.)
            .color(ui.visuals().weak_text_color()),
        );
    }
}
