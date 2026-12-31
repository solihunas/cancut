//! Keyframe yang mudah dijangkau: tombol pasang/hapus, lompat ke tetangganya, dan kurva gerak yang ditarik.
use super::App;
use super::theme::{finger, icon_btn, pal};
use crate::commands::{ClipPatch, Command};
use crate::model::*;
use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use egui_phosphor::regular as ic;

/// Properti yang direkam tombol keyframe utama, menurut jenis klipnya.
fn direkam(p: &Project, c: &Clip) -> &'static [Prop] {
    match p.find(c.id) {
        Some((t, _)) if t.kind == TrackKind::Audio => &[Prop::Volume],
        _ if c.content == Content::Adjust => &Prop::COLOR,
        _ => &Prop::PLACE,
    }
}
/// `ClipPatch` yang mengganti nilai dasar beberapa properti sekaligus.
pub(super) fn dasar(c: &Clip, v: &[(Prop, f32)]) -> ClipPatch {
    let mut s = ClipPatch::default();
    for (p, v) in v {
        match p {
            Prop::X => s.x = Some(*v),
            Prop::Y => s.y = Some(*v),
            Prop::Scale => s.scale = Some(*v),
            Prop::Rotation => s.rotation = Some(*v),
            Prop::Opacity => s.opacity = Some(*v),
            Prop::Volume => s.volume = Some(*v),
            _ => s.color.get_or_insert(c.color).set(*p, *v),
        }
    }
    s
}

impl App {
    /// Klip terpilih yang bisa diberi keyframe.
    fn klip_kunci(&self) -> Option<&Clip> {
        self.selection.first().and_then(|id| self.p.find(*id)).filter(|(t, _)| !t.locked).map(|(_, c)| c)
    }
    /// Keyframe apa pun milik `c` di garis putar.
    fn kunci_di_sini(&self, c: &Clip) -> Vec<Prop> {
        let (t, dekat) = (self.playhead - c.start, self.p.frame_ticks() / 2);
        c.keys.iter().filter(|(_, k)| k.iter().any(|k| (k.t - t).abs() < dekat)).map(|(p, _)| *p).collect()
    }
    /// Keyframe tetangga garis putar di klip terpilih.
    fn kunci_tetangga(&self, maju: bool) -> Option<Ticks> {
        let (t, dekat) = (self.playhead, self.p.frame_ticks() / 2);
        let v = self.klip_kunci()?.key_times();
        if maju { v.into_iter().find(|k| *k >= t + dekat) } else { v.into_iter().rev().find(|k| *k <= t - dekat) }
    }
    pub(super) fn lompat_kunci(&mut self, maju: bool) {
        if let Some(t) = self.kunci_tetangga(maju) {
            self.seek(t);
        }
    }
    /// Pasang keyframe di garis putar, atau hapus yang sudah ada di sana.
    pub(super) fn ubah_kunci(&mut self) {
        let Some(c) = self.klip_kunci().cloned() else {
            self.fail("Pilih dulu klip di timeline yang ingin diberi keyframe.");
            return;
        };
        let at = self.playhead;
        if !(c.start..=c.end()).contains(&at) {
            self.fail("Letakkan garis putar di atas klip yang dipilih, lalu pasang keyframe.");
            return;
        }
        let ada = self.kunci_di_sini(&c);
        let c1 = if ada.is_empty() {
            let commands = direkam(&self.p, &c).iter().map(|p| {
                let (ease, bezier) = super::gerak_di(&c, *p, at);
                Command::SetKeyframe { clip: c.id, prop: *p, at: secs(at), value: c.value(*p, at), ease, bezier }
            });
            Command::Batch { label: "Pasang keyframe".into(), commands: commands.collect(), atomic: true }
        } else {
            let mut commands: Vec<Command> = ada.iter().map(|p| Command::RemoveKeyframe { clip: c.id, prop: *p, at: Some(secs(at)) }).collect();
            // Keyframe terakhir dihapus: nilainya dipertahankan supaya gambarnya tidak melompat.
            let sisa: Vec<(Prop, f32)> = ada.iter().filter(|p| c.keys[p].len() == 1).map(|p| (*p, c.value(*p, at))).collect();
            if !sisa.is_empty() {
                commands.push(Command::SetClip { clip: c.id, set: dasar(&c, &sisa) });
            }
            Command::Batch { label: "Hapus keyframe".into(), commands, atomic: true }
        };
        self.run(c1);
    }
    /// Tiga tombol berderet: keyframe sebelumnya, pasang/hapus, berikutnya.
    pub(super) fn tombol_kunci(&mut self, ui: &mut egui::Ui, lebar_panah: Option<f32>) {
        let c = pal(ui.ctx());
        let klip = self.klip_kunci().filter(|k| (k.start..=k.end()).contains(&self.playhead)).cloned();
        let ada = klip.as_ref().is_some_and(|k| !self.kunci_di_sini(k).is_empty());
        let panah = |ui: &mut egui::Ui, on: bool, ikon: &str, nama: &str| match lebar_panah {
            None => icon_btn(ui, on, ikon, nama, ""),
            Some(w) => {
                let r = ui.add_enabled(on, egui::Button::new(egui::RichText::new(ikon).size(17.0)).fill(Color32::TRANSPARENT).min_size(vec2(w, finger(ui).y)));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, nama));
                r.clicked()
            }
        };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if lebar_panah.is_some() {
                ui.spacing_mut().button_padding.x = 0.0;
            }
            if panah(ui, self.kunci_tetangga(false).is_some(), ic::CARET_LEFT, "Keyframe sebelumnya") {
                self.lompat_kunci(false);
            }
            let (r, resp) = ui.allocate_exact_size(finger(ui), Sense::click());
            let nama = if ada { "Hapus keyframe" } else { "Pasang keyframe" };
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ada, nama));
            if resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r, 6, c.hover);
            }
            let warna = if ada { c.accent } else if klip.is_some() { c.text } else { c.dim };
            let (o, s) = (r.center(), 8.0);
            let kotak = vec![o + vec2(0.0, -s), o + vec2(s, 0.0), o + vec2(0.0, s), o + vec2(-s, 0.0)];
            ui.painter().add(egui::Shape::convex_polygon(kotak, if ada { c.accent } else { Color32::TRANSPARENT }, Stroke::new(1.5, warna)));
            let tanda = Stroke::new(1.5, if ada { c.on_accent } else { warna });
            ui.painter().line_segment([o - vec2(3.0, 0.0), o + vec2(3.0, 0.0)], tanda);
            if !ada {
                ui.painter().line_segment([o - vec2(0.0, 3.0), o + vec2(0.0, 3.0)], tanda);
            }
            if resp.on_hover_text(if ada { "Hapus keyframe di garis putar" } else { "Pasang keyframe di garis putar untuk klip terpilih. Geser garis putar, ubah letak atau ukurannya, dan geraknya jadi sendiri." }).clicked() {
                self.ubah_kunci();
            }
            if panah(ui, self.kunci_tetangga(true).is_some(), ic::CARET_RIGHT, "Keyframe berikutnya") {
                self.lompat_kunci(true);
            }
        });
    }
}

/// Kotak kurva gerak dengan dua pegangan. Mengembalikan (kurva baru, tarikan selesai).
pub(super) fn kurva_bebas(ui: &mut egui::Ui, b: Bezier) -> (Option<Bezier>, bool) {
    let c = pal(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 170.0), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Kurva gerak bebas"));
    let paint = ui.painter_at(r);
    paint.rect_filled(r, 6, c.bg);
    // Ruang di atas dan bawah untuk gerak yang melewati tujuan.
    let g = Rect::from_center_size(r.center(), vec2((r.width() - 48.0).min(300.0), 92.0));
    let ke = |x: f32, y: f32| pos2(g.left() + x * g.width(), g.bottom() - y * g.height());
    paint.rect_stroke(g, 0, Stroke::new(1.0, c.line), StrokeKind::Middle);
    // Di layar pegangan ditahan di dalam kotak supaya selalu bisa diraih.
    let lihat = |x: f32, y: f32| {
        let q = ke(x, y);
        pos2(q.x, q.y.clamp(r.top() + 9.0, r.bottom() - 9.0))
    };
    let [x1, y1, x2, y2] = b.0;
    let (awal, akhir, p1, p2) = (ke(0.0, 0.0), ke(1.0, 1.0), lihat(x1, y1), lihat(x2, y2));
    let id = resp.id.with("pegangan");
    if resp.drag_started()
        && let Some(q) = ui.input(|i| i.pointer.press_origin())
    {
        ui.data_mut(|d| d.insert_temp(id, p2.distance(q) < p1.distance(q)));
    }
    let kedua = ui.data(|d| d.get_temp::<bool>(id)).filter(|_| resp.dragged());
    paint.add(egui::Shape::line((0..=60).map(|k| ke(k as f32 / 60.0, b.curve(k as f32 / 60.0))).collect(), Stroke::new(2.0, c.accent)));
    for (dari, q, dua) in [(awal, p1, false), (akhir, p2, true)] {
        paint.line_segment([dari, q], Stroke::new(1.0, c.dim));
        paint.circle_filled(dari, 3.5, c.text);
        paint.circle(q, if kedua == Some(dua) { 9.0 } else { 7.0 }, c.accent, Stroke::new(1.5, c.panel));
    }
    let mut baru = None;
    if let (Some(dua), Some(q)) = (kedua, resp.interact_pointer_pos()) {
        let bulat = |v: f32| (v * 100.0).round() / 100.0;
        let (x, y) = (bulat((q.x - g.left()) / g.width()), bulat((g.bottom() - q.y) / g.height()));
        let mut v = b.0;
        (v[dua as usize * 2], v[dua as usize * 2 + 1]) = (x, y);
        baru = Some(Bezier(v).sanitized()).filter(|n| *n != b);
    }
    (baru, resp.drag_stopped())
}
