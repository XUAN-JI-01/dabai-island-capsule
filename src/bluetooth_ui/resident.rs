use super::*;
use super::{
    meter::{lightning, Meter},
    state::{battery_label, charge, eligible, low},
};
use crate::bar_layout;
impl App {
    pub(super) fn wireless_slots(&self) -> [Option<usize>; 2] {
        let mut best = [None, None];
        if !self.settings.show_bluetooth || !self.module_on(BLUETOOTH_PAGE) {
            return best;
        }
        let now = Instant::now();
        let priority = |d: &Device| (d.stale_at(now), d.battery.unwrap_or(101));
        for (i, d) in self.wireless_devices.iter().enumerate() {
            if !d.connected || !eligible(d, now) {
                continue;
            }
            let include = if self.settings.bluetooth_resident_custom {
                self.settings.bluetooth_pinned.contains(&d.id)
            } else {
                d.battery.is_some()
            };
            if !include {
                continue;
            }
            let key = priority(d);
            if best[0].is_none_or(|j| key < priority(&self.wireless_devices[j])) {
                best = [Some(i), best[0]];
            } else if best[1].is_none_or(|j| key < priority(&self.wireless_devices[j])) {
                best[1] = Some(i);
            }
        }
        best
    }
    pub(crate) fn has_wireless_resident(&self) -> bool {
        self.wireless_slots()[0].is_some()
    }
    #[cfg(test)]
    pub(crate) fn wireless_resident(&self) -> Vec<Device> {
        self.wireless_slots()
            .into_iter()
            .flatten()
            .map(|i| self.wireless_devices[i].clone())
            .collect()
    }
    fn shows_reading(&self, d: &Device) -> bool {
        let fx = self.wireless_fx.get(&d.id);
        d.battery.is_some()
            && (self.settings.bluetooth_resident_style == 0
                || charge(d, fx) == Some(true)
                || low(d, fx))
    }
    fn slot_width(&self, ctx: &egui::Context, d: &Device) -> f32 {
        let size = paint::RESIDENT_RING_SIZE;
        if !self.shows_reading(d) {
            return size;
        }
        let sample = if d.reading.as_ref().is_some_and(|r| r.approximate) {
            "≈100%"
        } else {
            "100%"
        };
        let plug = if charge(d, self.wireless_fx.get(&d.id)) == Some(true) {
            theme::size::RESIDENT_VALUE * 0.62 + 2.
        } else {
            0.
        };
        size + 3. + plug + paint::resident_width(ctx, sample)
    }
    fn slot_geometry(&self, ctx: &egui::Context) -> ([Option<(usize, f32)>; 2], f32) {
        let widths = self
            .wireless_slots()
            .map(|idx| idx.map(|i| (i, self.slot_width(ctx, &self.wireless_devices[i]))));
        let total = widths.iter().flatten().map(|(_, w)| *w).sum::<f32>()
            + if widths[1].is_some() {
                bar_layout::GROUP_GAP
            } else {
                0.
            };
        (widths, total)
    }
    pub(crate) fn wireless_bar_width(&self, ctx: &egui::Context) -> f32 {
        self.slot_geometry(ctx).1
    }
    fn paint_resident_meter(
        &self,
        c: &Card,
        d: &Device,
        center: (f32, f32),
        value: Option<(f32, f32, H)>,
    ) {
        Meter::new(self, d, None).ring(
            c,
            center.0,
            center.1,
            paint::RESIDENT_RING_SIZE / 2.,
            paint::RESIDENT_RING_STROKE,
            11.5,
            false,
        );
        let Some((x, y, align)) = value else { return };
        let label = battery_label(d);
        let size = theme::size::RESIDENT_VALUE;
        let fx = self.wireless_fx.get(&d.id);
        let bolt = if charge(d, fx) == Some(true) {
            size * 0.62 + 2.
        } else {
            0.
        };
        let width = paint::resident_width(c.ui.ctx(), &label) + bolt;
        let start = x - match align {
            H::Left => 0.,
            H::Center => width / 2.,
            H::Right => width,
        };
        let tint = color(d, fx);
        if bolt > 0. {
            lightning(c, start + size * 0.31, y, size * 0.84, tint);
        }
        c.resident_value(start + bolt, y, &label, tint, H::Left);
    }
    pub(crate) fn draw_wireless_bar(&mut self, c: &Card, cx: f32, layout: &bar_layout::Layout) {
        let Some(mid) = layout.x[bar_layout::BLUETOOTH] else {
            return;
        };
        let (slots, requested) = self.slot_geometry(c.ui.ctx());
        let width = requested.min(layout.widths[bar_layout::BLUETOOTH] + 0.5);
        let end = cx + mid + width / 2.;
        let mut start = end - width;
        let mut clicked = None;
        for (index, w) in slots.into_iter().flatten() {
            if start + w > end + 0.5 {
                break;
            }
            let d = &self.wireless_devices[index];
            let y = paint::RESIDENT_CENTER_Y;
            self.paint_resident_meter(
                c,
                d,
                (start + paint::RESIDENT_RING_SIZE / 2., y),
                self.shows_reading(d).then_some((start + w, y, H::Right)),
            );
            if c.live {
                let response = c.hit(start - 2., 2., w + 4., 26., ("wireless-resident", &d.id));
                if response.clicked() {
                    clicked = Some(d.id.clone());
                }
                if response.hovered() {
                    crate::quota_ui::bar_tooltip(
                        response,
                        format!("{} · {}", d.name, battery_label(d)),
                    );
                }
            }
            start += w + bar_layout::GROUP_GAP;
        }
        if let Some(id) = clicked {
            self.wireless_focus = Some(id);
            self.show_page(BLUETOOTH_PAGE);
        }
    }
    pub(crate) fn draw_wireless_side(&mut self, c: &Card, x: f32, y: f32) {
        let Some(index) = self.wireless_slots()[0] else {
            return;
        };
        let d = &self.wireless_devices[index];
        let value = self.shows_reading(d);
        self.paint_resident_meter(
            c,
            d,
            (x, if value { y - 6. } else { y }),
            value.then_some((x, y + 14., H::Center)),
        );
        let hit = c.hit(x - 17., y - 18., 34., 37., "wireless-side");
        let open = hit.clicked();
        if hit.hovered() {
            let msg = if d
                .reading
                .as_ref()
                .is_some_and(|r| r.source == BatterySource::AirPods)
            {
                format!("{} · {}", d.name, battery_label(d))
            } else {
                d.name.clone()
            };
            crate::quota_ui::bar_tooltip(hit, msg);
        }
        if open {
            self.wireless_focus = Some(d.id.clone());
            self.show_page(BLUETOOTH_PAGE);
        }
    }
    pub(super) fn wireless_pin(&mut self, index: usize) {
        let id = self.wireless_devices[index].id.clone();
        let automatic = !self.settings.bluetooth_resident_custom;
        let slots = self.wireless_slots();
        let on = self.settings.show_bluetooth
            && if automatic {
                slots.contains(&Some(index))
            } else {
                self.settings.bluetooth_pinned.contains(&id)
            };
        if automatic {
            self.settings.bluetooth_resident_custom = true;
            self.settings.bluetooth_pinned = if on {
                slots
                    .into_iter()
                    .flatten()
                    .map(|i| self.wireless_devices[i].id.clone())
                    .collect()
            } else {
                Vec::new()
            };
        }
        if on {
            self.settings.bluetooth_pinned.retain(|saved| saved != &id);
        } else {
            self.settings.show_bluetooth = true;
            if !self.settings.bluetooth_pinned.contains(&id) {
                self.settings.bluetooth_pinned.push(id);
            }
        }
        self.settings.save();
    }
}
