//! Layar Warna ("Mode lanjutan"): pratinjau besar, node, pustaka, deretan klip, roda, kurva, dan scopes sekaligus.
//! Koreksinya tersimpan di `Grade` klip yang sama dengan panel Penyesuaian, jadi hasilnya ikut tampil di mode biasa.
use super::cards::{Card, clip_name};
use super::theme::{self, NETRAL, bold};
use super::{App, timecode};
use crate::commands::{ClipPatch, Command};
use crate::look::FILTERS;
use crate::model::*;
use crate::simpul::{self, KELUAR, MASUK, POKOK};
use crate::skop::Jenis;
use crate::style::{Grade, SoftClip, Utama};
use eframe::egui::{self, Align2, Color32, FontId, Key, Modifiers, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use egui_phosphor::regular as ic;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const MERAH: Color32 = Color32::from_rgb(226, 58, 58);
const HIJAU: Color32 = Color32::from_rgb(58, 178, 72);
const BIRU: Color32 = Color32::from_rgb(66, 98, 236);
const RODA: [(&str, &str); 4] = [("Lift", "bagian gelap"), ("Gamma", "bagian tengah"), ("Gain", "bagian terang"), ("Offset", "seluruh gambar")];
const SALURAN: [(&str, &str, Color32); 4] = [("Y", "terang", Color32::from_rgb(214, 214, 218)), ("R", "merah", MERAH), ("G", "hijau", HIJAU), ("B", "biru", BIRU)];
/// Merah ada di kiri atas roda, seperti di vectorscope.
const PUTAR: f32 = 103.0;
/// Jarak antar-kolom dan antar-baris node, serta ukuran kotaknya.
const PETAK: Vec2 = vec2(94.0, 74.0);
const KOTAK: Vec2 = vec2(66.0, 54.0);

#[derive(Clone, Copy, PartialEq)]
enum Kiri {
    Roda,
    RodaLama,
    Dasar,
}
#[derive(Clone, Copy, PartialEq)]
enum Tengah {
    Kurva,
    Hsl,
}
#[derive(Clone, Copy)]
enum Tarik {
    /// Node, dan letaknya saat mulai ditarik.
    Node(u32, Pos2),
    /// Sambungan baru dari sebuah node; isi kedua = sambungan lama yang sedang dicabut.
    Kabel(u32, Option<u32>),
}
struct Gambar {
    proyek: Arc<Project>,
    /// Isi yang digambar: klipnya, medianya, dan bentuk kanvasnya.
    kunci: (Clip, Option<Media>, Ratio),
    tex: egui::TextureId,
    /// Medianya belum siap saat digambar.
    belum: bool,
}

pub(crate) struct State {
    /// Tema gelap netral sedang terpasang.
    netral: bool,
    /// Node terpilih di tiap klip.
    node: HashMap<u64, u32>,
    kiri: Kiri,
    tengah: Tengah,
    skop: Jenis,
    media: bool,
    simpul: bool,
    pustaka: bool,
    klip: bool,
    /// Tampilkan gambar sebelum koreksi.
    sebelum: bool,
    zoom: Option<f32>,
    geser: Vec2,
    folder: usize,
    pub(crate) pengaturan: bool,
    cari: String,
    kodek: Arc<Mutex<HashMap<String, String>>>,
    salinan: Option<ClipPatch>,
    saluran: usize,
    lunak: [bool; 3],
    bantuan: bool,
    polos: Option<(Arc<Project>, u64, Arc<Project>)>,
    tampak: (Vec2, f32),
    tarik: Option<Tarik>,
    namai: Option<(u64, u32, String)>,
    gambar: HashMap<(u64, u32), Gambar>,
    terlihat: Option<u64>,
    /// Putar mundur: jam dan letak garis putar saat dimulai.
    mundur: Option<(f64, Ticks)>,
    /// Klip yang diputar berulang.
    ulang: Option<u64>,
    /// Sedang diputar pada gambar layar sebelumnya.
    main: bool,
    /// Tab dan roda yang terbuka di HP.
    tab_hp: usize,
    roda_hp: usize,
}
impl Default for State {
    fn default() -> State {
        State {
            netral: false,
            node: HashMap::new(),
            kiri: Kiri::Roda,
            tengah: Tengah::Kurva,
            skop: Jenis::Parade,
            media: true,
            simpul: true,
            pustaka: true,
            klip: true,
            sebelum: false,
            zoom: None,
            geser: Vec2::ZERO,
            folder: 0,
            pengaturan: false,
            cari: String::new(),
            kodek: Default::default(),
            salinan: None,
            saluran: 0,
            lunak: [true; 3],
            bantuan: false,
            polos: None,
            tampak: (Vec2::ZERO, 1.0),
            tarik: None,
            namai: None,
            gambar: HashMap::new(),
            terlihat: None,
            mundur: None,
            ulang: None,
            main: false,
            tab_hp: 0,
            roda_hp: 0,
        }
    }
}

impl State {
    /// Nomor klip proyek lain bisa sama, jadi pilihan dan gambar kecilnya tidak boleh terbawa.
    pub(crate) fn proyek_baru(&mut self) {
        *self = State { netral: self.netral, kodek: self.kodek.clone(), ..Default::default() };
    }
}

/// Klip memakai pengatur yang hanya ada di mode lanjutan.
fn lanjutan(cl: &Clip) -> bool {
    cl.grade.as_ref().is_some_and(|g| g.graph.is_some() || g.primaries != Utama::default() || g.soft_clip != <[SoftClip; 3]>::default() || g.curve_mix != [1.0; 4])
}
/// Letak di roda (sumbu merah ke kanan) menjadi selisih merah, hijau, biru; dan sebaliknya.
fn ke_rgb(v: Vec2) -> [f32; 3] {
    let s = 1.0 / 3f32.sqrt();
    [v.x * 2.0 / 3.0, -v.x / 3.0 + v.y * s, -v.x / 3.0 - v.y * s]
}
fn dari_rgb([r, g, b]: [f32; 3]) -> Vec2 {
    vec2((2.0 * r - g - b) / 2.0, (g - b) * 3f32.sqrt() / 2.0)
}
/// Warna cincin pada sebuah sudut, pekat penuh.
fn rona(sudut: f32) -> Color32 {
    let h = sudut.to_degrees().rem_euclid(360.0) / 60.0;
    let k = |n: f32| ((((n + h) % 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0) * 238.0) as u8;
    Color32::from_rgb(k(0.0), k(4.0), k(2.0))
}
/// Putar arah roda ke arah layar (y ke bawah), dan sebaliknya.
fn ke_layar(v: Vec2) -> Vec2 {
    let (s, c) = PUTAR.to_radians().sin_cos();
    vec2(v.x * c - v.y * s, -(v.x * s + v.y * c))
}
fn dari_layar(v: Vec2) -> Vec2 {
    let (s, c) = PUTAR.to_radians().sin_cos();
    let y = -v.y;
    vec2(v.x * c + y * s, -v.x * s + y * c)
}

/// Tombol harus seukuran jari (HP).
fn jari(ui: &egui::Ui) -> bool {
    ui.spacing().interact_size.y > 30.0
}
fn petak(ui: &mut egui::Ui, nama: &str, r: Rect, isi: impl FnOnce(&mut egui::Ui)) {
    if r.width() < 4.0 || r.height() < 4.0 {
        return;
    }
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt(nama).max_rect(r));
    u.set_clip_rect(r.intersect(ui.clip_rect()));
    isi(&mut u);
}
/// Bilah judul panel. Hasilnya sisa ruang di bawahnya.
fn kepala(ui: &mut egui::Ui, r: Rect, judul: &str) -> (Rect, Rect) {
    let t = if jari(ui) { 40.0 } else { 23.0 };
    let (a, b) = (Rect::from_min_size(r.min, vec2(r.width(), t)), Rect::from_min_max(r.min + vec2(0.0, t), r.max));
    ui.painter().rect_filled(a, 0, NETRAL.raised);
    ui.painter().hline(a.x_range(), a.bottom(), Stroke::new(1.0, NETRAL.line));
    if !judul.is_empty() {
        ui.painter().text(a.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, judul, FontId::new(11.5, egui::FontFamily::Name("bold".into())), NETRAL.text);
    }
    (a, b)
}
/// Tombol ikon kecil tanpa latar; menyala = berwarna aksen.
fn ikon(ui: &mut egui::Ui, on: bool, i: &str, nama: &str, tip: &str) -> bool {
    let (besar, min) = if jari(ui) { (19.0, vec2(40.0, 36.0)) } else { (15.0, vec2(24.0, 20.0)) };
    let t = RichText::new(i).size(besar).color(if on { NETRAL.accent } else { NETRAL.dim });
    let r = ui.add(egui::Button::new(t).fill(Color32::TRANSPARENT).min_size(min));
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, nama));
    r.on_hover_text(if tip.is_empty() { nama } else { tip }).clicked()
}
fn saklar(ui: &mut egui::Ui, on: &mut bool, i: &str, nama: &str) {
    let c = if *on { NETRAL.text } else { NETRAL.dim };
    let r = ui.add(egui::Button::new(RichText::new(format!("{i} {nama}")).size(11.5).color(c)).fill(if *on { NETRAL.hover } else { Color32::TRANSPARENT }).corner_radius(3));
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *on, format!("Panel {nama}")));
    if r.on_hover_text(format!("Tampilkan atau sembunyikan panel {nama}")).clicked() {
        *on = !*on;
    }
}
/// Kotak angka yang bisa ditarik atau diketik. `(skala, geser)` = angka yang ditampilkan dari nilai aslinya.
#[allow(clippy::too_many_arguments)]
fn angka(ui: &mut egui::Ui, r: Rect, nama: &str, tip: &str, v: &mut f32, (skala, geser): (f32, f32), laju: f64, desimal: usize) -> (bool, bool) {
    let mut n = *v * skala + geser;
    let resp = ui
        .scope_builder(egui::UiBuilder::new().id_salt(nama).max_rect(r), |ui| {
            ui.spacing_mut().button_padding = vec2(1.0, 0.0);
            ui.spacing_mut().interact_size = r.size();
            ui.visuals_mut().widgets.inactive.weak_bg_fill = NETRAL.raised;
            ui.style_mut().drag_value_text_style = egui::TextStyle::Small;
            ui.add_sized(r.size(), egui::DragValue::new(&mut n).speed(laju).fixed_decimals(desimal).update_while_editing(false))
        })
        .inner;
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, nama));
    let o = (resp.changed(), resp.drag_stopped() || resp.lost_focus());
    if !tip.is_empty() {
        resp.on_hover_text(tip);
    }
    if o.0 {
        *v = (n - geser) / skala;
    }
    o
}
/// Slider tipis dengan titik bulat.
fn rel(ui: &mut egui::Ui, r: Rect, nama: &str, v: &mut f32, a: f32, b: f32, bawaan: f32, warna: Color32) -> (bool, bool) {
    let resp = ui.interact(r, ui.scope_id().with(("rel", nama)), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, *v as f64, nama));
    let g = r.x_range().shrink(6.0);
    let mut o = (false, resp.drag_stopped() || resp.clicked());
    if resp.double_clicked() {
        *v = bawaan;
        o = (true, true);
    } else if (resp.dragged() || resp.clicked())
        && let Some(q) = resp.interact_pointer_pos()
    {
        *v = a + ((q.x - g.min) / g.span()).clamp(0.0, 1.0) * (b - a);
        o.0 = true;
    }
    let p = ui.painter();
    p.hline(g, r.center().y, Stroke::new(1.5, Color32::from_gray(20)));
    let x = g.min + (*v - a) / (b - a) * g.span();
    p.circle(pos2(x, r.center().y), 4.0, warna, Stroke::new(1.0, if resp.hovered() || resp.has_focus() { Color32::WHITE } else { NETRAL.line }));
    resp.on_hover_text(format!("{nama}. Klik dua kali untuk mengembalikan."));
    o
}

impl App {
    /// Layar Warna sedang dipakai.
    pub(crate) fn layar_warna(&self) -> bool {
        self.in_project && self.settings.warna_lanjutan && !self.small
    }
    /// Pengatur warna lanjutan sedang dipakai: layar penuh di laptop, atau panel Penyesuaian di HP.
    pub(crate) fn mode_warna(&self) -> bool {
        self.layar_warna() || self.in_project && self.settings.warna_lanjutan && self.small && self.sheet == Some(super::Sheet::Clip) && self.side == super::Side::Color && self.visual_selection().is_some()
    }
    pub fn buka_warna(&mut self, on: bool) {
        self.settings.warna_lanjutan = on;
        self.warna.sebelum = false;
        self.save_settings();
    }
    /// Pasang atau lepas tema netral sesuai layar yang tampil.
    pub(super) fn tema_warna(&mut self, ctx: &egui::Context) {
        let mau = self.mode_warna();
        if mau != self.warna.netral {
            self.warna.netral = mau;
            if mau { theme::pasang_netral(ctx) } else { theme::lepas_netral(ctx, &self.settings.theme, &self.settings.aksen) }
        }
    }
    pub(super) fn tema_berubah(&mut self) {
        self.warna.netral = false;
    }
    /// Keterangan di panel Penyesuaian mode biasa. Tombolnya hanya di HP; di laptop letaknya di atas pratinjau.
    pub(super) fn catatan_lanjutan(&mut self, ui: &mut egui::Ui, cl: &Clip) {
        if lanjutan(cl) {
            super::inspector::note(ui, "Klip ini memakai node atau roda warna dari mode lanjutan. Hasilnya tetap tampil dan ikut diekspor.");
        }
        if self.small {
            self.tombol_lanjutan(ui, false);
        }
    }
    /// `ringkas` = ikon saja, untuk tempat yang sempit.
    pub(super) fn tombol_lanjutan(&mut self, ui: &mut egui::Ui, ringkas: bool) {
        let r = ui.button(if ringkas { ic::PALETTE.to_string() } else { format!("{} Mode lanjutan", ic::PALETTE) });
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Mode lanjutan"));
        let isi = "Buka layar Warna: roda, kurva besar, node, dan scopes sekaligus";
        if r.on_hover_text(if ringkas { format!("Mode lanjutan. {isi}") } else { isi.into() }).clicked() {
            self.buka_warna(true);
        }
    }

    fn node_terpilih(&self, cl: &Clip) -> u32 {
        let n = self.warna.node.get(&cl.id).copied().unwrap_or(POKOK);
        if cl.grade.as_ref().is_some_and(|g| simpul::isi(g, n).is_some()) { n } else { POKOK }
    }
    /// Isi node terpilih menggantikan koreksi klip, supaya panel lama bisa dipakai apa adanya.
    fn klip_node(&self, cl: &Clip) -> Clip {
        let n = self.node_terpilih(cl);
        let mut o = cl.clone();
        if n != POKOK {
            o.grade = cl.grade.as_ref().and_then(|g| simpul::isi(g, n)).cloned();
        }
        o
    }
    /// Taruh `g` di node terpilih. Hasilnya koreksi klip yang utuh.
    pub(super) fn ke_node(&self, id: u64, g: Grade) -> Grade {
        let Some(cl) = self.p.clip(id).filter(|_| self.mode_warna()) else { return g };
        let n = self.node_terpilih(cl);
        if n == POKOK {
            return g;
        }
        let mut b = cl.grade.clone().unwrap_or_default();
        if let Some(x) = simpul::isi_mut(&mut b, n) {
            *x = Grade { graph: None, ..g };
        }
        b
    }
    pub(super) fn kunci_node(&self, id: u64, key: &str) -> String {
        match self.p.clip(id) {
            Some(cl) if self.mode_warna() => format!("node{}-{key}", self.node_terpilih(cl)),
            _ => key.into(),
        }
    }
    /// Ubah rangkaian node sebuah klip sebagai satu langkah yang bisa diurungkan.
    fn ubah_rangkaian(&mut self, id: u64, key: &str, f: impl FnOnce(&mut Grade) -> anyhow::Result<()>) -> bool {
        let Some(cl) = self.p.clip(id) else { return false };
        let mut g = cl.grade.clone().unwrap_or_default();
        if let Err(e) = f(&mut g) {
            self.fail(format!("{e:#}"));
            return false;
        }
        self.patch(id, ClipPatch { grade: Some((!g.is_empty()).then_some(g)), ..Default::default() }, key);
        true
    }
    fn tambah_node(&mut self, id: u64, dari: u32, sejajar: bool) {
        let mut baru = POKOK;
        if self.ubah_rangkaian(id, "node-tambah", |g| {
            baru = simpul::tambah(g, dari, sejajar)?;
            Ok(())
        }) {
            self.warna.node.insert(id, baru);
        }
        self.seal();
    }
    fn hapus_node(&mut self, id: u64, n: u32) {
        if self.ubah_rangkaian(id, "node-hapus", |g| simpul::hapus(g, n)) {
            self.warna.node.remove(&id);
        }
        self.seal();
    }
    fn matikan_node(&mut self, id: u64, n: u32) {
        self.ubah_rangkaian(id, "node-mati", |g| {
            let off = simpul::semua(g).iter().any(|t| t.id == n && t.info.off);
            simpul::matikan(g, n, !off);
            Ok(())
        });
        self.seal();
    }
    fn kosongkan_node(&mut self, id: u64, n: u32) {
        self.ubah_rangkaian(id, "node-ulang", |g| {
            simpul::kosongkan(g, n);
            Ok(())
        });
        self.seal();
    }

    /// Klip yang sedang diwarnai: yang terpilih, atau yang ada di garis putar.
    fn ikuti_klip(&mut self) -> Option<Clip> {
        let t = self.playhead;
        let ada = |c: &Clip| t >= c.start && t < c.end();
        let p = self.p.clone();
        let video = |id: u64| p.find(id).filter(|(t, _)| t.kind == TrackKind::Video).map(|(_, c)| c.clone());
        let kini = self.selection.first().and_then(|id| video(*id));
        if let Some(c) = kini.as_ref().filter(|c| ada(c)) {
            return Some(c.clone());
        }
        let v: Vec<&Clip> = p.tracks.iter().rev().filter(|t| t.kind == TrackKind::Video && !t.hidden).flat_map(|t| &t.clips).filter(|c| ada(c)).collect();
        let pilih = v.iter().find(|c| c.media_id().is_some()).or(v.first()).map(|c| (*c).clone()).or(kini)?;
        if self.selection != [pilih.id] {
            self.selection = vec![pilih.id];
        }
        Some(pilih)
    }
    /// Klip video menurut waktu, dengan nomor jalurnya.
    fn deret(&self) -> Vec<(usize, Clip)> {
        let mut v: Vec<(usize, Clip)> = self.p.tracks.iter().filter(|t| t.kind == TrackKind::Video).enumerate().flat_map(|(i, t)| t.clips.iter().map(move |c| (i + 1, c.clone()))).collect();
        v.sort_by_key(|(t, c)| (c.start, *t));
        v
    }
    fn pilih_klip(&mut self, c: &Clip) {
        self.selection = vec![c.id];
        if self.playhead < c.start || self.playhead >= c.end() {
            self.seek(c.start);
        }
    }

    /// Proyek untuk pratinjau; "sebelum" = klip terpilih tanpa koreksi warna.
    pub(super) fn tayang_warna(&mut self) -> Arc<Project> {
        let p = self.tayang.clone();
        let Some(id) = self.selection.first().copied().filter(|_| self.warna.sebelum && self.mode_warna()) else { return p };
        if let Some((a, i, o)) = &self.warna.polos
            && Arc::ptr_eq(a, &p)
            && *i == id
        {
            return o.clone();
        }
        let mut q = (*p).clone();
        for c in q.tracks.iter_mut().flat_map(|t| &mut t.clips).filter(|c| c.id == id) {
            (c.grade, c.filter, c.lut, c.color) = (None, None, None, Default::default());
            Prop::COLOR.iter().for_each(|k| {
                c.keys.remove(k);
            });
        }
        let q = Arc::new(q);
        self.warna.polos = Some((p, id, q.clone()));
        q
    }
    fn persen(&self, ctx: &egui::Context, tinggi: f32) -> f32 {
        tinggi * ctx.pixels_per_point() / self.p.ratio.size(1080).1 as f32
    }
    /// Ukuran dan geseran gambar pratinjau menurut persentase zoom.
    pub(super) fn perbesaran(&mut self, ui: &egui::Ui, area: Rect, pas: Vec2) -> (Vec2, Vec2) {
        let (w, h) = self.p.ratio.size(1080);
        let penuh = vec2(w as f32, h as f32) / ui.ctx().pixels_per_point();
        if ui.rect_contains_pointer(area) {
            let d = ui.input(|i| i.smooth_scroll_delta.y);
            if d != 0.0 {
                let z = self.warna.zoom.unwrap_or(pas.y / penuh.y) * (d / 300.0).exp();
                self.warna.zoom = (z > pas.y / penuh.y * 0.5).then_some(z.min(8.0));
            }
        }
        let ukuran = self.warna.zoom.map_or(pas, |z| penuh * z);
        let lebih = ((ukuran - area.size()) / 2.0).max(Vec2::ZERO);
        self.warna.geser = self.warna.geser.clamp(-lebih, lebih);
        (self.warna.geser, ukuran)
    }
    pub(super) fn geser_warna(&mut self, r: &egui::Response) {
        if r.double_clicked() {
            self.warna.zoom = None;
        } else if r.dragged() {
            self.warna.geser += r.drag_delta();
        }
    }

    /// Gambar kecil sebuah klip sampai node `n` (KELUAR = hasil akhir), digambar mesin pratinjau sehingga semua koreksinya ikut.
    fn gambar_kecil(&mut self, ui: &egui::Ui, cl: &Clip, n: u32) -> Option<egui::TextureId> {
        let lama = self.warna.gambar.get(&(cl.id, n));
        if let Some(g) = lama.filter(|g| Arc::ptr_eq(&g.proyek, &self.p) && !g.belum) {
            return Some(g.tex);
        }
        if matches!(cl.content, Content::Adjust | Content::Text(_)) {
            return None;
        }
        let mut c = cl.clone();
        // Nomor sendiri supaya simpanan pratinjau besar tidak tertukar.
        c.id |= 1 << 41;
        (c.start, c.transition, c.anim_in, c.anim_out, c.anim_loop, c.follow) = (0, None, None, None, None, None);
        if n != KELUAR {
            c.grade = Some(simpul::potong(&cl.grade.clone().unwrap_or_default(), n));
        }
        let media = c.media_id().and_then(|m| self.p.media(m)).cloned();
        let kunci = (c, media, self.p.ratio);
        if lama.is_some_and(|g| g.kunci == kunci && !g.belum) {
            let g = self.warna.gambar.get_mut(&(cl.id, n))?;
            g.proyek = self.p.clone();
            return Some(g.tex);
        }
        let lama = lama.map(|g| g.tex);
        // Beberapa saja tiap gambar layar, supaya menggeser roda dan memutar video tetap lancar.
        let id = egui::Id::unique("jatah-gambar-warna");
        let pass = ui.ctx().cumulative_pass_nr();
        let pakai = ui.data(|d| d.get_temp::<(u64, u32)>(id)).filter(|x| x.0 == pass).map_or(0, |x| x.1);
        if pakai >= if self.player.playing() { 1 } else { 3 } {
            ui.ctx().request_repaint();
            return lama;
        }
        ui.data_mut(|d| d.insert_temp(id, (pass, pakai + 1)));
        let mut p = Project::new("mini", "mini");
        (p.ratio, p.fps, p.background, p.media, p.next_id) = (self.p.ratio, self.p.fps, self.p.background, self.p.media.clone(), self.p.next_id);
        let at = kunci.0.duration() / 4;
        p.tracks = vec![Track { id: 1 << 42, kind: TrackKind::Video, name: String::new(), muted: false, hidden: false, locked: false, clips: vec![kunci.0.clone()] }];
        let (w, h) = self.p.ratio.size(108);
        let s = (240.0 / w as f32).min(1.0);
        let e = |v: u32| ((v as f32 * s / 2.0).round() as u32 * 2).max(2);
        let (tex, belum) = self.preview.as_mut()?.mini(&format!("warna-{}-{n}", cl.id), &p, at, &self.lib, (e(w), e(h)));
        if belum {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        }
        self.warna.gambar.insert((cl.id, n), Gambar { proyek: self.p.clone(), kunci, tex, belum });
        Some(tex)
    }
    /// Gambar kecil proyek di dalam `r`, utuh seperti di pratinjau.
    fn muat_gambar(&self, p: &egui::Painter, r: Rect, t: egui::TextureId) {
        let a = self.p.ratio.aspect() as f32;
        let s = if r.width() / r.height() > a { vec2(r.height() * a, r.height()) } else { vec2(r.width(), r.width() / a) };
        p.image(t, Rect::from_center_size(r.center(), s), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    /// Gambar memenuhi `r` tanpa gepeng; kelebihannya dipotong.
    fn isi_gambar(p: &egui::Painter, ctx: &egui::Context, r: Rect, t: egui::TextureId) {
        let Some(s) = ctx.tex_manager().read().meta(t).map(|m| m.resolution) else { return };
        let a = (r.width() / r.height()) / (s[0] as f32 / s[1].max(1) as f32);
        let uv = if a < 1.0 { Rect::from_center_size(pos2(0.5, 0.5), vec2(a, 1.0)) } else { Rect::from_center_size(pos2(0.5, 0.5), vec2(1.0, 1.0 / a)) };
        p.image(t, r, uv, Color32::WHITE);
    }

    pub(super) fn warna(&mut self, ui: &mut egui::Ui) {
        let r = ui.max_rect();
        ui.painter().rect_filled(r, 0, NETRAL.line);
        {
            let s = ui.style_mut();
            for (k, v) in [(egui::TextStyle::Body, 12.0), (egui::TextStyle::Button, 12.0), (egui::TextStyle::Small, 11.0)] {
                s.text_styles.insert(k, FontId::proportional(v));
            }
            s.spacing.item_spacing = vec2(6.0, 4.0);
            s.spacing.button_padding = vec2(6.0, 2.0);
            s.spacing.interact_size.y = 20.0;
        }
        self.putaran(ui.ctx());
        let cl = self.ikuti_klip();
        let (w, h) = (r.width(), r.height());
        let kaki = (h * 0.033).clamp(26.0, 36.0);
        let klip = if self.warna.klip { (h * 0.1).clamp(84.0, 116.0) } else { 0.0 };
        let bawah = (h * 0.293).clamp(236.0, 330.0);
        let y = |a: f32, t: f32| Rect::from_min_size(pos2(r.left(), a), vec2(w, t));
        let atas = y(r.top(), 25.0);
        let y4 = r.bottom() - kaki;
        let y3 = y4 - bawah;
        let y2 = y3 - 30.0;
        let y1 = y2 - klip;
        self.bilah_atas(ui, atas);
        // Baris utama.
        let (t0, t1) = (atas.bottom() + 1.0, y1 - 1.0);
        let (mut a, mut b) = (r.left(), r.right());
        if self.warna.media {
            let m = Rect::from_min_max(pos2(a, t0), pos2(a + w * 0.235, t1));
            a = m.right() + 1.0;
            petak(ui, "media", m, |ui| self.media_warna(ui, m));
        }
        if self.warna.pustaka {
            let m = Rect::from_min_max(pos2(b - w * 0.155, t0), pos2(b, t1));
            b = m.left() - 1.0;
            petak(ui, "pustaka", m, |ui| self.pustaka_warna(ui, m, cl.as_ref()));
        }
        if self.warna.simpul {
            let m = Rect::from_min_max(pos2(b - w * 0.19, t0), pos2(b, t1));
            b = m.left() - 1.0;
            petak(ui, "node", m, |ui| self.panel_node(ui, m, cl.as_ref()));
        }
        let m = Rect::from_min_max(pos2(a, t0), pos2(b, t1));
        petak(ui, "pemutar", m, |ui| self.pemutar_warna(ui, m));
        if self.warna.klip {
            petak(ui, "klip", y(y1, klip - 1.0), |ui| self.deret_klip(ui, y(y1, klip - 1.0), cl.as_ref()));
        }
        // Di jendela sempit roda mendapat bagian lebih besar, supaya angkanya tetap terbaca.
        let (b1, b2) = if w < 1300.0 { (0.47, 0.79) } else { (0.374, 0.751) };
        petak(ui, "alat", y(y2, 29.0), |ui| self.baris_alat(ui, y(y2, 29.0), (b1, b2), cl.as_ref()));
        // Baris pengatur.
        let (x1, x2) = (r.left() + w * b1, r.left() + w * b2);
        let k = |a: f32, b: f32| Rect::from_min_max(pos2(a, y3), pos2(b, y4 - 1.0));
        let isi = cl.as_ref().map(|c| self.klip_node(c));
        let (p1, p2, p3) = (k(r.left(), x1), k(x1 + 1.0, x2), k(x2 + 1.0, r.right()));
        petak(ui, "roda", p1, |ui| self.panel_kiri(ui, p1, cl.as_ref(), isi.as_ref()));
        petak(ui, "kurva", p2, |ui| self.panel_tengah(ui, p2, isi.as_ref()));
        petak(ui, "scopes", p3, |ui| self.panel_scopes(ui, p3));
        petak(ui, "kaki", y(y4, kaki), |ui| self.kaki(ui, y(y4, kaki)));
    }

    fn bilah_atas(&mut self, ui: &mut egui::Ui, r: Rect) {
        petak(ui, "atas", r, |ui| {
            ui.painter().rect_filled(r, 0, NETRAL.bg);
            let tengah = Rect::from_center_size(r.center(), vec2(260.0, r.height()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(tengah).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)), |ui| self.name_edit(ui, Align2::CENTER_CENTER));
            let isi = r.shrink2(vec2(6.0, 2.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(isi).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                saklar(ui, &mut self.warna.media, ic::IMAGES, "Media");
                let (ok, galat) = self.store.status();
                match galat {
                    Some(e) => ui.label(RichText::new(format!("{} Gagal menyimpan", ic::WARNING)).color(NETRAL.danger)).on_hover_text(e),
                    None => ui.label(RichText::new(if ok { "Tersimpan otomatis" } else { "Menyimpan…" }).color(NETRAL.dim).small()),
                };
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(isi).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                saklar(ui, &mut self.warna.pustaka, ic::SPARKLE, "Pustaka");
                saklar(ui, &mut self.warna.simpul, ic::GRAPH, "Node");
                saklar(ui, &mut self.warna.klip, ic::FILM_STRIP, "Klip");
            });
        });
    }

    fn media_warna(&mut self, ui: &mut egui::Ui, r: Rect) {
        ui.painter().rect_filled(r, 0, NETRAL.panel);
        const FOLDER: [&str; 6] = ["Semua media", "Video", "Foto", "Audio", "Dipakai", "Belum dipakai"];
        let (a, isi) = kepala(ui, r, "");
        ui.painter().text(a.center(), Align2::CENTER_CENTER, FOLDER[self.warna.folder], FontId::proportional(11.5), NETRAL.text);
        petak(ui, "impor", Rect::from_min_max(pos2(a.right() - 30.0, a.top()), a.max), |ui| {
            if ikon(ui, false, ic::PLUS, "Impor media", "Impor media (Ctrl+I)") {
                self.pick_files();
            }
        });
        let lebar = (r.width() * 0.25).clamp(92.0, 124.0);
        let kiri = Rect::from_min_size(isi.min, vec2(lebar, isi.height()));
        ui.painter().vline(kiri.right(), kiri.y_range(), Stroke::new(1.0, NETRAL.line));
        petak(ui, "folder", kiri.shrink2(vec2(0.0, 6.0)), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, l) in FOLDER.into_iter().enumerate() {
                if i == 0 || i == 4 {
                    if i == 4 {
                        ui.add_space(10.0);
                    }
                    let (q, _) = ui.allocate_exact_size(vec2(lebar, 20.0), Sense::hover());
                    ui.painter().text(q.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, if i == 0 { "Proyek" } else { "Saringan" }, FontId::proportional(11.0), NETRAL.dim);
                }
                let (q, resp) = ui.allocate_exact_size(vec2(lebar, 21.0), Sense::click());
                let on = self.warna.folder == i;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("Folder {l}")));
                if on || resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(q, 0, if on { NETRAL.bg } else { NETRAL.hover });
                }
                ui.painter().text(q.left_center() + vec2(if lebar < 110.0 { 12.0 } else { 18.0 }, 0.0), Align2::LEFT_CENTER, l, FontId::proportional(11.5), if on { NETRAL.text } else { NETRAL.dim });
                if resp.clicked() {
                    self.warna.folder = i;
                }
            }
        });
        let kisi = Rect::from_min_max(pos2(kiri.right() + 1.0, isi.top()), isi.max).shrink2(vec2(8.0, 6.0));
        petak(ui, "kisi", kisi, |ui| {
            let p = self.p.clone();
            let v: Vec<&Media> = p
                .media
                .iter()
                .filter(|m| {
                    let dipakai = || p.clips().any(|c| c.media_id() == Some(m.id));
                    match self.warna.folder {
                        1 => m.kind == MediaKind::Video,
                        2 => m.kind == MediaKind::Image,
                        3 => m.kind == MediaKind::Audio,
                        4 => dipakai(),
                        5 => !dipakai(),
                        _ => true,
                    }
                })
                .collect();
            if v.is_empty() {
                ui.label(RichText::new("Tidak ada media di sini.").color(NETRAL.dim));
                return;
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let sela = 10.0;
                let n = (ui.available_width() / 98.0).floor().max(2.0);
                let w = ((ui.available_width() - 6.0 - sela * (n - 1.0)) / n).floor();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP).with_main_wrap(true), |ui| {
                    ui.spacing_mut().item_spacing = vec2(sela, 6.0);
                    for m in v {
                        let (q, resp) = ui.allocate_exact_size(vec2(w, w * 0.56 + 17.0), Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Media {}", m.name)));
                        if !ui.is_rect_visible(q) {
                            continue;
                        }
                        let g = Rect::from_min_size(q.min, vec2(w, (w * 0.56).round()));
                        let paint = ui.painter().with_clip_rect(q.intersect(ui.clip_rect()));
                        paint.rect_filled(g, 0, NETRAL.bg);
                        let a = self.lib.asset(m);
                        let tex = match (&a.proxy, &*a.image.read().unwrap()) {
                            (Some(reel), _) if let Some(k) = reel.wakil(m.duration / 4) => self.thumb(ui, reel.id, k, || reel.decode(k).ok()),
                            (_, Some(f)) => self.thumb(ui, f.id, 0, || Some(crate::media::Frame::new(f.w, f.h, f.data.clone()))),
                            _ => None,
                        };
                        match tex {
                            Some(t) => Self::isi_gambar(&paint, ui.ctx(), g, t),
                            None => {
                                paint.text(g.center(), Align2::CENTER_CENTER, if m.kind == MediaKind::Audio { ic::MUSIC_NOTES } else { ic::HOURGLASS }, FontId::proportional(20.0), NETRAL.dim);
                            }
                        }
                        if resp.hovered() || resp.has_focus() {
                            paint.rect_stroke(g, 0, Stroke::new(1.0, NETRAL.accent), StrokeKind::Inside);
                        }
                        let job = egui::text::LayoutJob { wrap: egui::text::TextWrapping::truncate_at_width(w), ..egui::text::LayoutJob::single_section(std::path::Path::new(&m.name).file_stem().map_or(m.name.clone(), |n| n.to_string_lossy().into_owned()), egui::TextFormat::simple(FontId::proportional(11.0), NETRAL.dim)) };
                        let t = paint.layout_job(job);
                        paint.galley(pos2(q.center().x - t.size().x / 2.0, g.bottom() + 2.0), t, NETRAL.dim);
                        let klip = p.clips().find(|c| c.media_id() == Some(m.id)).cloned();
                        if resp.clicked()
                            && let Some(c) = &klip
                        {
                            self.pilih_klip(c);
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Tambahkan ke timeline").clicked() {
                                self.run(Command::AddClip { media: m.id, track: None, start: None, src_in: None, src_out: None });
                                ui.close();
                            }
                        });
                        resp.on_hover_text(format!("{}\n{}", m.name, if klip.is_some() { "Klik untuk membuka klipnya" } else { "Belum dipakai. Klik kanan untuk menambahkannya ke timeline" }));
                    }
                });
            });
        });
    }

    fn pemutar_warna(&mut self, ui: &mut egui::Ui, r: Rect) {
        let (a, isi) = kepala(ui, r, "");
        let kendali = Rect::from_min_max(pos2(r.left(), r.bottom() - 30.0), r.max);
        let garis = Rect::from_min_max(pos2(r.left(), kendali.top() - 12.0), kendali.right_top());
        let layar = Rect::from_min_max(isi.min, garis.right_top());
        ui.painter().text(a.center(), Align2::CENTER_CENTER, if self.warna.sebelum { "Sebelum koreksi" } else { "Pratinjau" }, FontId::proportional(11.5), if self.warna.sebelum { NETRAL.accent } else { NETRAL.text });
        let ctx = ui.ctx().clone();
        petak(ui, "judul", a.shrink2(vec2(6.0, 1.0)), |ui| {
            let kotak = ui.max_rect();
            ui.scope_builder(egui::UiBuilder::new().max_rect(kotak).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                let asp = self.p.ratio.aspect() as f32;
                let pas = layar.height().min(layar.width() / asp);
                let kini = self.warna.zoom.unwrap_or(self.persen(&ctx, pas));
                let m = ui.menu_button(RichText::new(format!("{:.0}% {}", kini * 100.0, ic::CARET_DOWN)).size(11.5), |ui| {
                    if ui.button("Pas di layar").clicked() {
                        self.warna.zoom = None;
                        ui.close();
                    }
                    for z in [0.25, 0.5, 1.0, 2.0, 4.0] {
                        if ui.button(format!("{:.0}%", z * 100.0)).clicked() {
                            self.warna.zoom = Some(z);
                            ui.close();
                        }
                    }
                });
                m.response.on_hover_text("Perbesar gambar. Bisa juga dengan roda tetikus; tarik gambarnya untuk menggeser.");
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(kotak).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                if ikon(ui, false, ic::CORNERS_OUT, "Layar penuh", "") {
                    self.set_full(&ctx, true);
                }
                ui.label(RichText::new(timecode(self.tayang.duration(), self.p.fps)).size(11.5).color(NETRAL.dim)).on_hover_text("Lama proyek");
            });
        });
        petak(ui, "layar", layar, |ui| self.preview_panel(ui));
        // Garis waktu.
        ui.painter().rect_filled(Rect::from_min_max(garis.min, r.max), 0, NETRAL.panel);
        let resp = ui.interact(garis, ui.scope_id().with("garis-waktu"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Garis waktu"));
        let lama = self.tayang.duration().max(1);
        let x = garis.x_range().shrink(6.0);
        if (resp.dragged() || resp.clicked())
            && let Some(q) = resp.interact_pointer_pos()
        {
            self.seek((((q.x - x.min) / x.span()).clamp(0.0, 1.0) as f64 * lama as f64) as i64);
        }
        ui.painter().hline(x, garis.center().y, Stroke::new(1.0, Color32::from_gray(90)));
        let k = x.min + (self.playhead as f64 / lama as f64) as f32 * x.span();
        ui.painter().rect_filled(Rect::from_center_size(pos2(k, garis.center().y), vec2(3.0, 9.0)), 1, NETRAL.accent);
        petak(ui, "kendali", kendali.shrink2(vec2(6.0, 3.0)), |ui| {
            let kotak = ui.max_rect();
            ui.scope_builder(egui::UiBuilder::new().max_rect(kotak).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                if ikon(ui, self.warna.sebelum, ic::SQUARE_SPLIT_HORIZONTAL, "Sebelum dan sesudah", "Lihat klip ini tanpa koreksi warna, lalu tekan lagi untuk kembali") {
                    self.warna.sebelum = !self.warna.sebelum;
                }
            });
            let main = self.player.playing();
            let tengah = Rect::from_center_size(kotak.center(), vec2(8.0 * 24.0 + 7.0 * 6.0, kotak.height()));
            let f = self.p.frame_ticks();
            ui.scope_builder(egui::UiBuilder::new().max_rect(tengah).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                if ikon(ui, false, ic::SKIP_BACK, "Klip sebelumnya", "") {
                    self.lompat(-1);
                }
                if ikon(ui, false, ic::CARET_LEFT, "Mundur satu gambar", "Mundur satu gambar (panah kiri)") {
                    self.seek((self.playhead / f - 1) * f);
                }
                if ikon(ui, self.warna.mundur.is_some(), ic::REWIND, "Putar mundur", "Putar mundur, tanpa suara") {
                    self.player.pause();
                    let kini = ui.input(|i| i.time);
                    self.warna.mundur = if self.warna.mundur.is_some() { None } else { Some((kini, self.playhead)) };
                }
                if ikon(ui, false, ic::STOP, "Berhenti", "Berhenti dan kembali ke awal klip") {
                    self.player.pause();
                    self.warna.mundur = None;
                    if let Some(a) = self.selection.first().and_then(|id| self.p.clip(*id)).map(|c| c.start) {
                        self.seek(a);
                    }
                }
                if ikon(ui, main, if main { ic::PAUSE } else { ic::PLAY }, if main { "Jeda" } else { "Putar" }, "Putar atau jeda (Spasi)") {
                    self.toggle_play();
                }
                if ikon(ui, false, ic::CARET_RIGHT, "Maju satu gambar", "Maju satu gambar (panah kanan)") {
                    self.seek((self.playhead / f + 1) * f);
                }
                if ikon(ui, false, ic::SKIP_FORWARD, "Klip berikutnya", "") {
                    self.lompat(1);
                }
                if ikon(ui, self.warna.ulang.is_some(), ic::REPEAT, "Ulangi klip", "Putar klip ini berulang-ulang") {
                    self.warna.ulang = if self.warna.ulang.is_some() { None } else { self.selection.first().copied() };
                }
            });
            ui.painter().text(kotak.right_center(), Align2::RIGHT_CENTER, timecode(self.playhead, self.p.fps), FontId::proportional(12.5), NETRAL.text);
        });
    }
    /// Putar mundur dan putar berulang, tiap gambar layar.
    fn putaran(&mut self, ctx: &egui::Context) {
        let (main, tadi) = (self.player.playing(), self.warna.main);
        if let Some((t, a)) = self.warna.mundur {
            let kini = a - ticks(ctx.input(|i| i.time) - t);
            if main || kini <= 0 {
                self.warna.mundur = None;
            }
            if !main {
                self.playhead = kini.max(0);
                ctx.request_repaint();
            }
        }
        if let Some(c) = self.warna.ulang {
            match self.p.clip(c).map(|c| (c.start, c.end())) {
                // Di ujung proyek pemutarnya sudah berhenti sendiri.
                Some((a, b)) if (main || tadi && self.playhead >= self.tayang.duration()) && (self.playhead >= b || self.playhead < a) => {
                    self.seek(a);
                    if !main {
                        self.toggle_play();
                    }
                }
                None => self.warna.ulang = None,
                _ => {}
            }
        }
        self.warna.main = self.player.playing();
    }
    /// Pindah ke klip sebelum atau sesudahnya di deretan klip.
    fn lompat(&mut self, arah: isize) {
        let v = self.deret();
        let i = self.selection.first().and_then(|id| v.iter().position(|c| c.1.id == *id));
        let k = i.map_or(0, |i| i.saturating_add_signed(arah).min(v.len().saturating_sub(1)));
        if let Some((_, c)) = v.get(k) {
            self.selection = vec![c.id];
            self.seek(c.start);
        }
    }

    fn panel_node(&mut self, ui: &mut egui::Ui, r: Rect, cl: Option<&Clip>) {
        ui.painter().rect_filled(r, 0, NETRAL.panel);
        let (a, isi) = kepala(ui, r, "Node");
        let Some(cl) = cl else {
            ui.painter().text(isi.center(), Align2::CENTER_CENTER, "Pilih satu klip", FontId::proportional(12.0), NETRAL.dim);
            return;
        };
        let g = cl.grade.clone().unwrap_or_default();
        let sel = self.node_terpilih(cl);
        let node = simpul::tampil(&g);
        let rk = simpul::rangkaian(&g);
        petak(ui, "alat-node", a.shrink2(vec2(4.0, 1.0)), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                if ikon(ui, false, ic::TRASH, "Hapus node", "Hapus node terpilih (Delete)") {
                    self.hapus_node(cl.id, sel);
                }
                let mati = node.iter().any(|n| n.id == sel && n.info.off);
                if ikon(ui, mati, ic::POWER, if mati { "Nyalakan node" } else { "Matikan node" }, "Matikan atau nyalakan node terpilih, untuk melihat pengaruhnya") {
                    self.matikan_node(cl.id, sel);
                }
                if ikon(ui, false, ic::ROWS_PLUS_BOTTOM, "Tambah node paralel", "Node paralel: dikerjakan berdampingan dari gambar yang sama, lalu hasilnya digabung (Alt+P)") {
                    self.tambah_node(cl.id, sel, true);
                }
                if ikon(ui, false, ic::COLUMNS_PLUS_RIGHT, "Tambah node serial", "Node serial: dikerjakan sesudah node terpilih (Alt+S)") {
                    self.tambah_node(cl.id, sel, false);
                }
            });
        });
        let isi = if self.warna.bantuan { self.petunjuk(ui, isi, "Tiap kotak adalah satu tahap koreksi. Tarik titik hijau untuk menyambung.") } else { isi };
        // Semua node muat di panel; tampilannya tidak berubah selama ada yang ditarik.
        if self.warna.tarik.is_none() {
            let k = |n: &simpul::Tampil| pos2(n.info.x * PETAK.x, n.info.y * PETAK.y);
            let b = Rect::from_points(&node.iter().map(k).collect::<Vec<_>>()).expand2(KOTAK / 2.0);
            let ruang = isi.shrink2(vec2(30.0, 14.0)).size();
            let s = (ruang.x / b.width()).min(ruang.y / b.height()).clamp(0.3, 1.25);
            self.warna.tampak = (b.center().to_vec2(), s);
        }
        let (o, s) = self.warna.tampak;
        let ke = |x: f32, y: f32| isi.center() + (vec2(x * PETAK.x, y * PETAK.y) - o) * s;
        let (masuk, keluar) = (pos2(isi.left() + 10.0, isi.center().y), pos2(isi.right() - 10.0, isi.center().y));
        let kotak: Vec<(u32, Rect)> = node.iter().map(|n| (n.id, Rect::from_center_size(ke(n.info.x, n.info.y), if n.mixer { vec2(18.0, 30.0) * s } else { KOTAK * s }))).collect();
        let colok = |id: u32, kanan: bool| match id {
            MASUK => masuk,
            KELUAR => keluar,
            _ => kotak.iter().find(|k| k.0 == id).map_or(isi.center(), |k| if kanan { k.1.right_center() } else { k.1.left_center() }),
        };
        let paint = ui.painter().with_clip_rect(isi);
        let mut y = isi.top() + 12.0;
        while y < isi.bottom() {
            let mut x = isi.left() + 12.0;
            while x < isi.right() {
                paint.rect_filled(Rect::from_center_size(pos2(x, y), vec2(1.0, 1.0)), 0, Color32::from_gray(66));
                x += 16.0;
            }
            y += 16.0;
        }
        let kabel = |a: Pos2, b: Pos2, c: Color32| {
            let d = ((b.x - a.x).abs() * 0.4).clamp(8.0, 40.0);
            paint.add(egui::epaint::CubicBezierShape::from_points_stroke([a, a + vec2(d, 0.0), b - vec2(d, 0.0), b], false, Color32::TRANSPARENT, Stroke::new(1.3, c)));
        };
        let dicabut = match self.warna.tarik {
            Some(Tarik::Kabel(a, Some(b))) => Some((a, b)),
            _ => None,
        };
        for l in rk.links.iter().filter(|l| Some(**l) != dicabut) {
            kabel(colok(l.0, true), colok(l.1, false), Color32::from_gray(150));
        }
        let penunjuk = ui.input(|i| i.pointer.latest_pos());
        // Badan node.
        for (n, (_, q)) in node.iter().zip(&kotak) {
            let resp = ui.interact(*q, ui.scope_id().with(("node", n.id)), Sense::click_and_drag());
            if n.mixer {
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Penggabung node"));
                paint.rect(*q, 3, NETRAL.hover, Stroke::new(1.0, Color32::from_gray(110)), StrokeKind::Inside);
                paint.text(q.center(), Align2::CENTER_CENTER, ic::GIT_MERGE, FontId::proportional(12.0 * s), NETRAL.text);
            } else {
                let nomor = format!("{:02}", n.id);
                let on = n.id == sel;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Node {nomor}{}", if n.info.off { " mati" } else { "" })));
                let t = self.gambar_kecil(ui, cl, n.id);
                paint.rect_filled(*q, 2, if n.info.off { NETRAL.bg } else { Color32::from_gray(70) });
                let gb = Rect::from_min_max(q.min + vec2(2.0, 2.0), pos2(q.right() - 2.0, q.bottom() - 15.0 * s));
                match t {
                    Some(t) => self.muat_gambar(&paint, gb, t),
                    None => {
                        paint.rect_filled(gb, 0, NETRAL.bg);
                    }
                }
                if n.info.off {
                    paint.rect_filled(gb, 0, Color32::from_black_alpha(150));
                }
                let bawah = pos2(q.left() + 4.0, q.bottom() - 7.5 * s);
                let nama = if n.info.name.is_empty() { nomor.clone() } else { format!("{nomor} {}", n.info.name) };
                let job = egui::text::LayoutJob { wrap: egui::text::TextWrapping::truncate_at_width(q.width() - 20.0), ..egui::text::LayoutJob::single_section(nama, egui::TextFormat::simple(FontId::proportional((11.0 * s).max(9.0)), NETRAL.text)) };
                let t = paint.layout_job(job);
                paint.galley(bawah - vec2(0.0, t.size().y / 2.0), t, NETRAL.text);
                // Titik kecil: node ini punya koreksi.
                if simpul::isi(&g, n.id).is_some_and(|x| Grade { graph: None, ..x.clone() } != Grade::default()) {
                    paint.circle_filled(pos2(q.right() - 7.0, bawah.y), 2.5, NETRAL.accent);
                }
                if on || resp.hovered() || resp.has_focus() {
                    paint.rect_stroke(*q, 2, Stroke::new(1.5, if on { NETRAL.accent } else { NETRAL.dim }), StrokeKind::Outside);
                }
                if resp.clicked() || resp.drag_started() || resp.secondary_clicked() {
                    self.warna.node.insert(cl.id, n.id);
                }
                if resp.double_clicked() {
                    self.warna.namai = Some((cl.id, n.id, n.info.name.clone()));
                }
                resp.context_menu(|ui| {
                    let mut tutup = true;
                    if ui.button("Tambah node serial").clicked() {
                        self.tambah_node(cl.id, n.id, false);
                    } else if ui.button("Tambah node paralel").clicked() {
                        self.tambah_node(cl.id, n.id, true);
                    } else if ui.button(if n.info.off { "Nyalakan" } else { "Matikan" }).clicked() {
                        self.matikan_node(cl.id, n.id);
                    } else if ui.button("Beri nama…").clicked() {
                        self.warna.namai = Some((cl.id, n.id, n.info.name.clone()));
                    } else if ui.button("Kosongkan koreksinya").clicked() {
                        self.kosongkan_node(cl.id, n.id);
                    } else if ui.button(RichText::new("Hapus node").color(NETRAL.danger)).clicked() {
                        self.hapus_node(cl.id, n.id);
                    } else {
                        tutup = false;
                    }
                    if tutup {
                        ui.close();
                    }
                });
            }
            if resp.drag_started() {
                self.warna.tarik = Some(Tarik::Node(n.id, pos2(n.info.x, n.info.y)));
            }
            if let Some(Tarik::Node(id, awal)) = self.warna.tarik
                && id == n.id
                && resp.dragged()
                && let (Some(a), Some(b)) = (ui.input(|i| i.pointer.press_origin()), resp.interact_pointer_pos())
            {
                let d = (b - a) / s;
                self.ubah_rangkaian(cl.id, &format!("node-geser{id}"), |g| {
                    simpul::pindah(g, id, awal.x + d.x / PETAK.x, awal.y + d.y / PETAK.y);
                    Ok(())
                });
            }
        }
        // Colokan: hijau. Kanan menarik sambungan baru, kiri mencabut yang lama.
        let mut titik: Vec<(u32, bool)> = vec![(MASUK, true), (KELUAR, false)];
        titik.extend(node.iter().flat_map(|n| [(n.id, true), (n.id, false)]));
        for &(id, kanan) in &titik {
            let q = colok(id, kanan);
            let resp = ui.interact(Rect::from_center_size(q, Vec2::splat(if jari(ui) { 26.0 } else { 14.0 })), ui.scope_id().with(("colok", id, kanan)), Sense::drag());
            let nama = match id {
                MASUK => "Gambar masuk".into(),
                KELUAR => "Hasil akhir".into(),
                _ => format!("{} node {id:02}", if kanan { "Keluaran" } else { "Masukan" }),
            };
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &nama));
            paint.circle(q, if resp.hovered() { 5.0 } else { 3.5 }, Color32::from_rgb(96, 190, 80), Stroke::new(1.0, NETRAL.line));
            if resp.drag_started() {
                self.warna.tarik = if kanan { Some(Tarik::Kabel(id, None)) } else { rk.links.iter().find(|l| l.1 == id).map(|l| Tarik::Kabel(l.0, Some(id))) };
            }
            resp.on_hover_text(match id {
                MASUK => "Gambar sebelum koreksi",
                KELUAR => "Hasil akhir",
                _ if kanan => "Tarik ke titik kiri node lain untuk menyambung",
                _ => "Tarik menjauh untuk mencabut sambungan",
            });
        }
        if let (Some(Tarik::Kabel(dari, _)), Some(q)) = (self.warna.tarik, penunjuk) {
            kabel(colok(dari, true), q, NETRAL.accent);
        }
        if self.warna.tarik.is_some() && ui.input(|i| !i.pointer.primary_down()) {
            if let (Some(Tarik::Kabel(dari, lama)), Some(q)) = (self.warna.tarik, penunjuk) {
                let ke = titik.iter().filter(|t| !t.1).map(|t| (t.0, colok(t.0, false).distance(q))).filter(|t| t.1 < if jari(ui) { 30.0 } else { 18.0 }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|t| t.0);
                if ke != lama {
                    self.ubah_rangkaian(cl.id, "node-sambung", |g| {
                        if let Some(l) = lama {
                            simpul::putus(g, dari, l);
                        }
                        ke.map_or(Ok(()), |k| simpul::sambung(g, dari, k))
                    });
                }
            }
            self.warna.tarik = None;
            self.seal();
        }
        // Tanpa jalan sampai hasil akhir, koreksinya tidak dipakai.
        if g.graph.is_some() && !rk.links.iter().any(|l| l.1 == KELUAR) {
            paint.text(isi.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_BOTTOM, "Belum tersambung ke hasil akhir", FontId::proportional(11.5), NETRAL.accent);
        }
        if let Some((c, n, mut t)) = self.warna.namai.take_if(|x| x.0 == cl.id)
            && let Some((_, q)) = kotak.iter().find(|k| k.0 == n)
        {
            let id = ui.scope_id().with("nama-node");
            let w = 110.0f32.min(isi.width() - 8.0);
            let k = Rect::from_min_size(pos2(q.left().clamp(isi.left() + 4.0, isi.right() - w - 4.0), q.bottom() + 2.0), vec2(w, 20.0));
            let resp = ui.place(k, egui::TextEdit::singleline(&mut t).id(id).char_limit(24).hint_text("Nama node"));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Nama node"));
            if resp.lost_focus() {
                self.ubah_rangkaian(c, "node-nama", |g| {
                    simpul::namai(g, n, t.trim());
                    Ok(())
                });
                self.seal();
            } else {
                if !resp.has_focus() {
                    resp.request_focus();
                }
                self.warna.namai = Some((c, n, t));
            }
        }
    }
    /// Penjelasan singkat di atas panel, tampil saat bantuan dinyalakan.
    fn petunjuk(&self, ui: &egui::Ui, r: Rect, t: &str) -> Rect {
        let g = ui.painter().layout(t.into(), FontId::proportional(11.0), NETRAL.dim, r.width() - 16.0);
        let h = g.size().y + 6.0;
        ui.painter().galley(r.min + vec2(8.0, 3.0), g, NETRAL.dim);
        Rect::from_min_max(r.min + vec2(0.0, h), r.max)
    }

    fn pustaka_warna(&mut self, ui: &mut egui::Ui, r: Rect, cl: Option<&Clip>) {
        ui.painter().rect_filled(r, 0, NETRAL.panel);
        let (a, isi) = kepala(ui, r, "");
        for (i, l) in ["Pustaka", "Pengaturan"].into_iter().enumerate() {
            let q = Rect::from_min_size(a.min + vec2(a.width() * 0.5 * i as f32, 0.0), vec2(a.width() * 0.5, a.height()));
            let on = self.warna.pengaturan == (i == 1);
            let resp = ui.interact(q, ui.scope_id().with(("tab", i)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("Tab {l}")));
            ui.painter().text(q.center(), Align2::CENTER_CENTER, l, FontId::proportional(11.5), if on || resp.hovered() { NETRAL.text } else { NETRAL.dim });
            if on {
                ui.painter().hline(q.x_range().shrink(6.0), q.bottom() - 1.0, Stroke::new(1.5, NETRAL.accent));
            }
            if resp.clicked() {
                self.warna.pengaturan = i == 1;
            }
        }
        petak(ui, "isi-pustaka", isi.shrink2(vec2(7.0, 6.0)), |ui| {
            let Some(cl) = cl else {
                ui.label(RichText::new("Pilih satu klip.").color(NETRAL.dim));
                return;
            };
            if self.warna.pengaturan {
                egui::ScrollArea::vertical().id_salt("atur-efek").auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 8.0);
                    if let Some(f) = cl.filter.clone() {
                        let nama = crate::look::recipe(&f.name).map_or("", |r| r.label);
                        self.kekuatan(ui, cl, &format!("Filter {nama}"), f.amount, |v| ClipPatch { filter: Some(Some(Filter { amount: v, ..f.clone() })), ..Default::default() }, ClipPatch { filter: Some(None), ..Default::default() });
                    }
                    if let Some(l) = cl.lut.clone() {
                        self.kekuatan(ui, cl, &format!("LUT {}", nama_file(&l.path)), l.amount, |v| ClipPatch { lut: Some(Some(Lut { amount: v, ..l.clone() })), ..Default::default() }, ClipPatch { lut: Some(None), ..Default::default() });
                    }
                    self.effects(ui, cl);
                });
                return;
            }
            let cari = ui.add(egui::TextEdit::singleline(&mut self.warna.cari).hint_text(format!("{} Cari efek, filter, LUT", ic::MAGNIFYING_GLASS)).desired_width(ui.available_width()));
            cari.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Cari pustaka"));
            ui.add_space(4.0);
            let q = self.warna.cari.trim().to_lowercase();
            let mut hasil = None;
            let mut lut = None;
            egui::ScrollArea::vertical().id_salt("daftar").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let w = ui.available_width() - 8.0;
                let mut ada = false;
                let mut grup = |ui: &mut egui::Ui, judul: String, isi: Vec<(String, bool, Isi)>| {
                    let isi: Vec<_> = isi.into_iter().filter(|x| q.is_empty() || x.0.to_lowercase().contains(&q) || judul.to_lowercase().contains(&q)).collect();
                    if isi.is_empty() {
                        return;
                    }
                    ada = true;
                    ui.add_space(6.0);
                    ui.label(bold(judul.clone()).size(11.5));
                    ui.add_space(4.0);
                    let (kotak, _) = ui.allocate_exact_size(vec2(w, isi.len() as f32 * 23.0), Sense::hover());
                    ui.painter().rect_stroke(kotak, 2, Stroke::new(1.0, Color32::from_gray(62)), StrokeKind::Inside);
                    for (i, (l, on, k)) in isi.into_iter().enumerate() {
                        let b = Rect::from_min_size(kotak.min + vec2(0.0, i as f32 * 23.0), vec2(w, 23.0));
                        if !ui.is_rect_visible(b) {
                            continue;
                        }
                        let resp = ui.interact(b, ui.scope_id().with((&judul, &l)), Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &l));
                        if on || resp.hovered() || resp.has_focus() {
                            ui.painter().rect_filled(b.shrink(1.0), 0, if on { NETRAL.bg } else { NETRAL.hover });
                        }
                        ui.painter().text(b.left_center() + vec2(7.0, 0.0), Align2::LEFT_CENTER, k.ikon(), FontId::proportional(13.0), if on { NETRAL.accent } else { NETRAL.dim });
                        ui.painter().text(b.left_center() + vec2(27.0, 0.0), Align2::LEFT_CENTER, &l, FontId::proportional(11.5), if on { Color32::WHITE } else { NETRAL.text });
                        if resp.on_hover_text(if on { "Terpasang. Klik untuk melepas" } else { "Klik untuk memasang ke klip ini" }).clicked() {
                            match k {
                                Isi::Kartu(k) => hasil = Some(k),
                                Isi::Lut(l) => lut = Some(l),
                            }
                        }
                    }
                };
                let mut luts: Vec<String> = vec![];
                for l in self.p.clips().filter_map(|c| c.lut.as_ref()) {
                    if !luts.contains(&l.path) {
                        luts.push(l.path.clone());
                    }
                }
                let mut v: Vec<_> = luts.into_iter().map(|l| (nama_file(&l), cl.lut.as_ref().is_some_and(|x| x.path == l), Isi::Lut(Some(l)))).collect();
                v.push(("Pilih file .cube…".into(), false, Isi::Lut(None)));
                grup(ui, "LUT".into(), v);
                for g in super::panels::filter_groups().into_iter().filter(|g| *g != "Semua") {
                    let v = (0..FILTERS.len()).filter(|i| FILTERS[*i].group == g).map(|i| (FILTERS[i].label.to_string(), cl.filter.as_ref().is_some_and(|f| f.name == FILTERS[i].id), Isi::Kartu(Card::Filter(i)))).collect();
                    grup(ui, format!("Filter {g}"), v);
                }
                for (g, isi) in super::panels::FX_GROUPS.iter().filter(|g| g.0 != "Semua") {
                    let v = isi.iter().map(|k| (k.label().to_string(), cl.fx.iter().any(|f| f.kind == *k), Isi::Kartu(Card::Fx(*k)))).collect();
                    grup(ui, format!("Efek {g}"), v);
                }
                if !ada {
                    ui.label(RichText::new("Tidak ada yang cocok.").color(NETRAL.dim));
                }
            });
            if let Some(k) = hasil {
                self.apply_card(k, Some(cl.id), self.playhead);
            }
            match lut {
                Some(Some(l)) if cl.lut.as_ref().is_some_and(|x| x.path == l) => {
                    self.run(Command::SetClip { clip: cl.id, set: ClipPatch { lut: Some(None), ..Default::default() } });
                }
                Some(Some(l)) => self.use_lut(l.into(), Some(cl.id)),
                Some(None) => self.pick_lut(Some(cl.id)),
                None => {}
            }
        });
    }
    fn kekuatan(&mut self, ui: &mut egui::Ui, cl: &Clip, nama: &str, v: f32, set: impl Fn(f32) -> ClipPatch, lepas: ClipPatch) {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(bold(nama)).truncate());
            if ikon(ui, false, ic::TRASH, &format!("Lepas {nama}"), "") {
                self.run(Command::SetClip { clip: cl.id, set: lepas });
            }
        });
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let mut k = v;
        let (ch, end) = rel(ui, Rect::from_min_max(r.min, r.max - vec2(40.0, 0.0)), &format!("Kekuatan {nama}"), &mut k, 0.0, 1.0, 1.0, NETRAL.text);
        ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, format!("{:.0}%", k * 100.0), FontId::proportional(11.0), NETRAL.text);
        if ch {
            self.patch(cl.id, set(k), &format!("kuat-{nama}"));
        }
        if end {
            self.seal();
        }
        ui.separator();
    }

    fn kodek(&self, m: &Media) -> String {
        if m.kind == MediaKind::Image {
            return std::path::Path::new(&m.path).extension().map_or("Foto".into(), |e| e.to_string_lossy().to_uppercase());
        }
        let mut k = self.warna.kodek.lock().unwrap();
        if let Some(s) = k.get(&m.path) {
            return s.clone();
        }
        // Semua yang belum diketahui ditanyakan sekaligus, satu per satu di belakang layar.
        let v: Vec<String> = self.p.media.iter().filter(|m| m.kind == MediaKind::Video && !k.contains_key(&m.path)).map(|m| m.path.clone()).collect();
        v.iter().for_each(|p| {
            k.insert(p.clone(), String::new());
        });
        let (tempat, lib) = (self.warna.kodek.clone(), self.lib.clone());
        std::thread::spawn(move || {
            for p in v {
                let n = crate::media::kodek(std::path::Path::new(&p));
                tempat.lock().unwrap().insert(p, n);
                lib.ping();
            }
        });
        String::new()
    }
    fn deret_klip(&mut self, ui: &mut egui::Ui, r: Rect, cl: Option<&Clip>) {
        ui.painter().rect_filled(r, 0, NETRAL.panel);
        let v = self.deret();
        if v.is_empty() {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "Belum ada klip video di timeline", FontId::proportional(12.0), NETRAL.dim);
            return;
        }
        // Di layar 1920 muat 17 klip, seperti di contohnya.
        let w = (r.width() / 17.0).max(88.0);
        egui::ScrollArea::horizontal().id_salt("deret").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.horizontal(|ui| {
                for (i, (jalur, c)) in v.iter().enumerate() {
                    let (q, resp) = ui.allocate_exact_size(vec2(w, r.height() - 8.0), Sense::click());
                    let on = cl.is_some_and(|x| x.id == c.id);
                    let nama = clip_name(&self.p, c);
                    let jenis = match &c.content {
                        Content::Media(m) => self.p.media(*m).map(|m| self.kodek(m)).unwrap_or_default(),
                        Content::Adjust => "Penyesuaian".into(),
                        Content::Group(_) => "Gabungan".into(),
                        _ => String::new(),
                    };
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Klip {:02} {nama} {jenis}", i + 1)));
                    if on && self.warna.terlihat != Some(c.id) {
                        self.warna.terlihat = Some(c.id);
                        resp.scroll_to_me(None);
                    }
                    if resp.clicked() {
                        self.pilih_klip(c);
                    }
                    if !ui.is_rect_visible(q) {
                        continue;
                    }
                    let gb = Rect::from_min_max(q.min + vec2(1.0, 17.0), pos2(q.right() - 1.0, q.bottom() - 15.0));
                    let t = self.gambar_kecil(ui, c, KELUAR);
                    let paint = ui.painter().with_clip_rect(q.intersect(ui.clip_rect()));
                    let warna = if on { NETRAL.accent } else { NETRAL.dim };
                    let k = Rect::from_min_size(q.min + vec2(3.0, 2.0), vec2(18.0, 13.0));
                    if on {
                        paint.rect_filled(k, 2, NETRAL.accent);
                    } else {
                        paint.rect_stroke(k, 2, Stroke::new(1.0, Color32::from_gray(110)), StrokeKind::Inside);
                    }
                    paint.text(k.center(), Align2::CENTER_CENTER, format!("{:02}", i + 1), FontId::proportional(10.0), if on { NETRAL.on_accent } else { NETRAL.text });
                    paint.text(pos2(q.center().x + if w < 104.0 { 11.0 } else { 4.0 }, q.top() + 8.5), Align2::CENTER_CENTER, timecode(c.start, self.p.fps), FontId::proportional(10.5), if on { NETRAL.text } else { NETRAL.dim });
                    paint.text(if w < 104.0 { pos2(q.right() - 14.0, q.bottom() - 7.0) } else { pos2(q.right() - 4.0, q.top() + 8.5) }, Align2::RIGHT_CENTER, format!("V{jalur}"), FontId::proportional(10.0), warna);
                    paint.rect_filled(gb, 0, NETRAL.bg);
                    match t {
                        Some(t) => self.muat_gambar(&paint, gb, t),
                        None => {
                            paint.text(gb.center(), Align2::CENTER_CENTER, if c.media_id().is_some() { ic::HOURGLASS } else { ic::SLIDERS_HORIZONTAL }, FontId::proportional(20.0), NETRAL.dim);
                        }
                    }
                    if on || resp.hovered() || resp.has_focus() {
                        paint.rect_stroke(gb, 0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { NETRAL.accent } else { NETRAL.dim }), StrokeKind::Inside);
                    }
                    paint.text(pos2(q.left() + 4.0, q.bottom() - 7.0), Align2::LEFT_CENTER, jenis, FontId::proportional(10.0), NETRAL.dim);
                    if c.grade.is_some() || c.filter.is_some() || c.lut.is_some() || c.color != Default::default() {
                        paint.circle_filled(pos2(q.right() - 8.0, q.bottom() - 7.0), 2.5, NETRAL.accent);
                    }
                    resp.on_hover_text(nama);
                }
            });
        });
    }

    fn baris_alat(&mut self, ui: &mut egui::Ui, r: Rect, (b1, b2): (f32, f32), cl: Option<&Clip>) {
        ui.painter().rect_filled(r, 0, NETRAL.panel);
        let w = r.width();
        let bagian = |a: f32, b: f32| Rect::from_min_max(pos2(r.left() + w * a + 6.0, r.top()), pos2(r.left() + w * b - 6.0, r.bottom()));
        let kiri = egui::Layout::left_to_right(egui::Align::Center);
        ui.scope_builder(egui::UiBuilder::new().max_rect(bagian(0.0, b1)).layout(kiri), |ui| {
            if ikon(ui, self.warna.kiri == Kiri::Roda, ic::CIRCLES_FOUR, "Roda warna", "Roda warna: Lift, Gamma, Gain, Offset") {
                self.warna.kiri = Kiri::Roda;
            }
            if ikon(ui, self.warna.kiri == Kiri::Dasar, ic::SLIDERS_HORIZONTAL, "Pengaturan dasar", "Pengaturan dasar: suhu, terang, ketajaman, dan lainnya, sama dengan mode biasa") {
                self.warna.kiri = Kiri::Dasar;
            }
            let lama = cl.is_some_and(|c| self.klip_node(c).grade.is_some_and(|g| g.wheels != <[[f32; 3]; 3]>::default()));
            if lama && ikon(ui, self.warna.kiri == Kiri::RodaLama, ic::CIRCLES_THREE, "Roda lama", "Roda gelap, sedang, dan terang dari mode biasa, yang sudah dipakai klip ini") {
                self.warna.kiri = Kiri::RodaLama;
            }
            if !lama && self.warna.kiri == Kiri::RodaLama {
                self.warna.kiri = Kiri::Roda;
            }
            let Some(cl) = cl.filter(|c| c.media_id().is_some()) else { return };
            if ikon(ui, false, ic::MAGIC_WAND, "Warna otomatis", "Perbaiki terang dan keseimbangan warna otomatis") {
                self.run(Command::AutoColor { clip: cl.id });
            }
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(bagian(b1, b2)).layout(kiri), |ui| {
            if ikon(ui, self.warna.tengah == Tengah::Kurva, ic::BEZIER_CURVE, "Kurva", "Kurva: atur terang dan warna di tiap tingkat gelap-terang") {
                self.warna.tengah = Tengah::Kurva;
            }
            if ikon(ui, self.warna.tengah == Tengah::Hsl, ic::PALETTE, "HSL", "HSL: ubah satu warna saja, misalnya hanya biru") {
                self.warna.tengah = Tengah::Hsl;
            }
            let Some(cl) = cl else { return };
            ui.separator();
            if ikon(ui, false, ic::COPY, "Salin warna", "Salin semua koreksi warna klip ini") {
                self.warna.salinan = Some(salinan(cl));
                self.say("Warna klip disalin. Pilih klip lain, lalu tekan Tempel warna.");
            }
            let ada = self.warna.salinan.is_some();
            if ada && ikon(ui, false, ic::CLIPBOARD_TEXT, "Tempel warna", "Tempel koreksi yang disalin ke klip ini") {
                let set = self.warna.salinan.clone().unwrap();
                self.run(Command::SetClip { clip: cl.id, set });
            }
            if ikon(ui, false, ic::STACK, "Terapkan ke semua klip", "Salin warna klip ini ke semua klip video dan gambar") {
                let set = salinan(cl);
                let commands = self.p.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.locked).flat_map(|t| &t.clips).filter(|c| c.media_id().is_some() && c.id != cl.id).map(|c| Command::SetClip { clip: c.id, set: set.clone() }).collect();
                self.run(Command::Batch { label: "Warna semua klip".into(), commands, atomic: true });
            }
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(bagian(b2, 1.0)).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            if ikon(ui, self.warna.bantuan, ic::INFO, "Penjelasan", "Tampilkan penjelasan singkat tiap panel") {
                self.warna.bantuan = !self.warna.bantuan;
            }
            for (j, i, l) in [(Jenis::Vektor, ic::CROSSHAIR, "Vectorscope"), (Jenis::Histogram, ic::CHART_BAR, "Histogram"), (Jenis::Waveform, ic::WAVEFORM, "Waveform"), (Jenis::Parade, ic::CHART_LINE, "Parade")] {
                if ikon(ui, self.warna.skop == j, i, l, "") {
                    self.warna.skop = j;
                }
            }
        });
    }

    fn panel_kiri(&mut self, ui: &mut egui::Ui, r: Rect, asli: Option<&Clip>, cl: Option<&Clip>) {
        ui.painter().rect_filled(r, 0, NETRAL.panel);
        let (a, isi) = kepala(ui, r, match self.warna.kiri { Kiri::Roda => "Roda warna", Kiri::RodaLama => "Roda lama", Kiri::Dasar => "Pengaturan dasar" });
        let (Some(asli), Some(cl)) = (asli, cl) else { return };
        if self.warna.kiri != Kiri::Dasar {
            let n = self.node_terpilih(asli);
            ui.painter().text(a.right_center() - vec2(34.0, 0.0), Align2::RIGHT_CENTER, format!("Node {n:02}"), FontId::proportional(11.0), NETRAL.dim);
        }
        petak(ui, "ulang", Rect::from_min_max(pos2(a.right() - 28.0, a.top()), a.max), |ui| {
            if self.warna.kiri == Kiri::Roda && ikon(ui, false, ic::ARROW_COUNTER_CLOCKWISE, "Atur ulang roda", "") {
                self.ubah_utama(cl, "utama-ulang", |u| *u = Utama::default());
                self.seal();
            }
        });
        match self.warna.kiri {
            Kiri::Roda => {
                let isi = if self.warna.bantuan { self.petunjuk(ui, isi, "Lift mengatur bagian gelap, Gamma bagian tengah, Gain bagian terang, Offset seluruh gambar. Tarik titik di roda ke arah warna yang diinginkan.") } else { isi };
                self.roda(ui, isi, cl)
            }
            k => petak(ui, "gulir", isi.shrink2(vec2(10.0, 6.0)), |ui| {
                egui::ScrollArea::vertical().id_salt(k == Kiri::Dasar).auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 8.0);
                    if k == Kiri::Dasar { self.color(ui, asli, asli.media_id().is_some()) } else { self.wheels(ui, cl, NETRAL) }
                });
            }),
        }
    }
    fn ubah_utama(&mut self, cl: &Clip, key: &str, f: impl FnOnce(&mut Utama)) {
        let mut g = cl.grade.clone().unwrap_or_default();
        f(&mut g.primaries);
        self.set_grade(cl.id, g, key);
    }
    /// Satu roda dengan judul, pengatur terang, dan angkanya di dalam `k`.
    fn satu_roda(&mut self, ui: &mut egui::Ui, k: Rect, i: usize, cl: &Clip) {
        // Rentang satu jari-jari roda.
        const JANGKAUAN: [f32; 4] = [0.5, 0.5, 1.0, 0.5];
        let u = cl.grade.as_ref().map(|g| g.primaries).unwrap_or_default();
        let (nama, arti) = RODA[i];
        let (w, besar) = (k.width(), jari(ui));
        // Offset tidak punya terang tersendiri; rodanya menggeser ketiga warna.
        let mut v = [u.lift, u.gamma, u.gain, [0.0, u.offset[0], u.offset[1], u.offset[2]]][i];
        let netral = if i == 2 { 1.0 } else { 0.0 };
        // Di HP namanya sudah ada di tombol pilihannya.
        let kepala = if besar { 6.0 } else { 24.0 };
        if !besar {
            ui.painter().text(pos2(k.center().x, k.top() + 11.0), Align2::CENTER_CENTER, nama, FontId::proportional(12.0), NETRAL.text);
        }
        let mut ubah = None;
        let mut selesai = false;
        petak(ui, nama, Rect::from_min_size(pos2(k.right() - if besar { 46.0 } else { 30.0 }, k.top() + 1.0), if besar { vec2(42.0, 38.0) } else { vec2(26.0, 20.0) }), |ui| {
            if ikon(ui, false, ic::ARROW_COUNTER_CLOCKWISE, &format!("Atur ulang {nama}"), "") {
                ubah = Some([netral; 4]);
                selesai = true;
            }
        });
        // Angka paling bawah, lalu pengatur terang, dan sisanya untuk roda.
        let huruf = k.bottom() - 9.0;
        let tk = if besar { 34.0 } else { 17.0 };
        let kotak = huruf - 9.0 - tk;
        let jog = Rect::from_center_size(pos2(k.center().x, kotak - if besar { 20.0 } else { 11.0 }), if besar { vec2((w * 0.8).min(320.0), 22.0) } else { vec2((w * 0.62).min(92.0), 9.0) });
        let d = (jog.top() - 7.0 - (k.top() + kepala)).min(w - 18.0).max(30.0);
        let o = pos2(k.center().x, (k.top() + kepala + jog.top() - 7.0) / 2.0);
        let (luar, dalam) = (d / 2.0, d / 2.0 - (d * 0.062).max(5.0));
        let resp = ui.interact(Rect::from_center_size(o, vec2(d, d)), ui.scope_id().with(("roda", i)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Roda {nama}")));
        let p = ui.painter();
        p.circle_filled(o, luar, NETRAL.raised);
        let mut m = egui::Mesh::default();
        const N: u32 = 96;
        for s in 0..=N {
            let sudut = s as f32 / N as f32 * std::f32::consts::TAU;
            let arah = ke_layar(Vec2::angled(sudut));
            let c = rona(sudut);
            m.colored_vertex(o + arah * dalam, c);
            m.colored_vertex(o + arah * luar, c);
            if s > 0 {
                let b = s * 2;
                m.add_triangle(b - 2, b - 1, b);
                m.add_triangle(b - 1, b, b + 1);
            }
        }
        p.add(egui::Shape::mesh(m));
        let tipis = Stroke::new(1.0, Color32::from_gray(58));
        p.hline((o.x - dalam)..=(o.x + dalam), o.y, tipis);
        p.vline(o.x, (o.y - dalam)..=(o.y + dalam), tipis);
        // Busur di luar cincin: terang keseluruhan.
        let terang = v[0] - netral;
        if i < 3 && terang.abs() > 1e-3 {
            let t: Vec<Pos2> = (0..=24).map(|s| o + Vec2::angled(std::f32::consts::PI + terang.clamp(-1.0, 1.0) * s as f32 / 24.0 * 2.6) * (luar + 3.5)).collect();
            p.add(egui::Shape::line(t, Stroke::new(1.5, NETRAL.text)));
        }
        let rgb = [v[1] - netral, v[2] - netral, v[3] - netral];
        let letak = dari_rgb(rgb) / JANGKAUAN[i];
        let letak = if letak.length() > 1.0 { letak.normalized() } else { letak };
        let titik = o + ke_layar(letak) * dalam;
        if letak.length() > 0.01 {
            p.line_segment([o, titik], Stroke::new(1.0, Color32::from_gray(140)));
        }
        p.circle(titik, 4.0, NETRAL.raised, Stroke::new(1.5, if resp.hovered() || resp.dragged() || resp.has_focus() { Color32::WHITE } else { Color32::from_gray(190) }));
        if resp.double_clicked() {
            // Hanya warnanya yang kembali netral; rata-rata terangnya tetap.
            let rata = (v[1] + v[2] + v[3]) / 3.0;
            ubah = Some([v[0], rata, rata, rata]);
            selesai = true;
        } else if resp.dragged() && resp.drag_delta() != Vec2::ZERO {
            let g = ke_rgb(dari_layar(resp.drag_delta() / dalam * 0.6) * JANGKAUAN[i]);
            (0..3).for_each(|c| v[c + 1] += g[c]);
            ubah = Some(v);
        }
        selesai |= resp.drag_stopped();
        resp.on_hover_text(format!("{nama}: warna {arti}. Tarik untuk mengubah, klik dua kali untuk mengembalikan."));
        // Pengatur terang bergerigi.
        let rj = ui.interact(jog.expand2(vec2(0.0, 3.0)), ui.scope_id().with(("terang", i)), Sense::click_and_drag());
        rj.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Terang {nama}")));
        let p = ui.painter();
        p.rect_filled(jog, 2, NETRAL.raised);
        let geser = if i < 3 { v[0] - netral } else { (v[1] + v[2] + v[3]) / 3.0 } * 200.0;
        for s in 0..=26 {
            let f = (s as f32 / 26.0 + geser / jog.width()).rem_euclid(1.0) * 2.0 - 1.0;
            let x = jog.center().x + (f * 1.35).sin() / 1.35f32.sin() * jog.width() / 2.0;
            p.vline(x, jog.y_range().shrink(1.0), Stroke::new(1.0, Color32::from_gray((120.0 - 75.0 * f.abs()) as u8)));
        }
        if rj.double_clicked() {
            if i < 3 {
                v[0] = netral;
            } else {
                let rata = (v[1] + v[2] + v[3]) / 3.0;
                (1..4).for_each(|c| v[c] -= rata);
            }
            ubah = Some(v);
            selesai = true;
        } else if rj.dragged() && rj.drag_delta().x != 0.0 {
            let g = rj.drag_delta().x * if i == 2 { 0.004 } else { 0.002 };
            if i < 3 { v[0] += g } else { (1..4).for_each(|c| v[c] += g) }
            ubah = Some(v);
        }
        selesai |= rj.drag_stopped();
        rj.on_hover_text(format!("Terang {arti}. Tarik ke kiri untuk menggelapkan, ke kanan untuk menerangkan."));
        // Angka Y R G B.
        let awal = if i < 3 { 0 } else { 1 };
        let n = 4 - awal;
        let lk = ((w - 10.0) / n as f32 - 3.0).min(if besar { 74.0 } else { 36.0 });
        let x0 = k.center().x - (lk + 3.0) * n as f32 / 2.0 + 1.5;
        for c in awal..4 {
            let q = Rect::from_min_size(pos2(x0 + (lk + 3.0) * (c - awal) as f32, kotak), vec2(lk, tk));
            let (sal, artinya, warna) = SALURAN[c];
            let tampil = if i < 3 { (1.0, 0.0) } else { (100.0, 25.0) };
            let (ch, end) = angka(ui, q, &format!("{nama} {sal}"), &format!("{nama} {artinya}"), &mut v[c], tampil, if i < 3 { 0.005 } else { 0.2 }, 2);
            if ch {
                ubah = Some(v);
            }
            selesai |= end;
            ui.painter().hline(q.x_range(), q.bottom() - 0.5, Stroke::new(1.0, warna.gamma_multiply(0.8)));
            ui.painter().text(pos2(q.center().x, huruf), Align2::CENTER_CENTER, sal, FontId::proportional(10.0), NETRAL.dim);
        }
        if let Some(v) = ubah {
            self.ubah_utama(cl, &format!("utama{i}"), |u| match i {
                0 => u.lift = v,
                1 => u.gamma = v,
                2 => u.gain = v,
                _ => u.offset = [v[1], v[2], v[3]],
            });
        }
        if selesai {
            self.seal();
        }
    }
    fn roda(&mut self, ui: &mut egui::Ui, r: Rect, cl: &Clip) {
        let kaki = 25.0;
        let w = r.width() / 4.0;
        for i in 0..4 {
            self.satu_roda(ui, Rect::from_min_size(r.min + vec2(w * i as f32, 0.0), vec2(w, r.height() - kaki)), i, cl);
        }
        let u = cl.grade.as_ref().map(|g| g.primaries).unwrap_or_default();
        // Baris bawah.
        let b = Rect::from_min_max(pos2(r.left(), r.bottom() - kaki), r.max);
        ui.painter().rect_filled(b, 0, NETRAL.raised);
        let mut n = u;
        type Baris<'a> = (&'a str, &'a str, &'a mut f32, (f32, f32), f64, usize);
        let v: [Baris; 5] = [
            ("Kontras", "Beda antara gelap dan terang", &mut n.contrast, (1.0, 0.0), 0.004, 3),
            ("Pivot", "Tingkat terang yang tidak berubah saat kontras digeser", &mut n.pivot, (1.0, 0.0), 0.002, 3),
            ("Saturasi", "Kepekatan warna. 50 = tidak berubah, 0 = hitam putih", &mut n.saturation, (50.0, 0.0), 0.2, 2),
            ("Rona", "Putar semua warna. 50 = tidak berubah", &mut n.hue, (50.0, 50.0), 0.2, 2),
            ("Camp. terang", "Campuran terang. 100 = roda warna tidak mengubah terang gambar", &mut n.lum_mix, (100.0, 0.0), 0.4, 2),
        ];
        let lebar = b.width() / 5.0;
        let sempit = lebar < 118.0;
        let mut ubah = None;
        let mut selesai = false;
        for (i, (l, tip, x, tampil, laju, des)) in v.into_iter().enumerate() {
            let q = Rect::from_min_size(b.min + vec2(lebar * i as f32, 0.0), vec2(lebar, b.height()));
            let a = Rect::from_min_max(pos2(q.right() - if sempit { 42.0 } else { 48.0 }, q.center().y - 8.5), pos2(q.right() - 5.0, q.center().y + 8.5));
            ui.painter().text(pos2(a.left() - 4.0, q.center().y), Align2::RIGHT_CENTER, if sempit { ["Kontras", "Pivot", "Satur.", "Rona", "Terang"][i] } else { l }, FontId::proportional(11.0), NETRAL.dim);
            let (ch, end) = angka(ui, a, l, tip, x, tampil, laju, des);
            if ch {
                ubah = Some(format!("utama-{l}"));
            }
            selesai |= end;
        }
        if let Some(k) = ubah {
            self.ubah_utama(cl, &k, |u| *u = n);
        }
        if selesai {
            self.seal();
        }
    }

    fn panel_tengah(&mut self, ui: &mut egui::Ui, r: Rect, cl: Option<&Clip>) {
        ui.painter().rect_filled(r, 0, NETRAL.panel);
        let (a, isi) = kepala(ui, r, if self.warna.tengah == Tengah::Kurva { "Kurva" } else { "HSL" });
        let Some(cl) = cl else { return };
        let g = cl.grade.clone().unwrap_or_default();
        if self.warna.tengah == Tengah::Hsl {
            petak(ui, "hsl", isi.shrink2(vec2(12.0, 8.0)), |ui| {
                ui.set_max_width(ui.available_width().min(460.0));
                self.hsl(ui, cl);
            });
            return;
        }
        petak(ui, "ulang-kurva", Rect::from_min_max(pos2(a.right() - 28.0, a.top()), a.max), |ui| {
            if ikon(ui, false, ic::ARROW_COUNTER_CLOCKWISE, "Atur ulang kurva", "Kembalikan kurva, kekuatannya, dan Soft Clip") {
                self.set_grade(cl.id, Grade { curves: Default::default(), curve_mix: [1.0; 4], soft_clip: Default::default(), ..g.clone() }, "kurva-ulang");
                self.seal();
            }
        });
        let isi = if self.warna.bantuan { self.petunjuk(ui, isi, "Kiri = bagian gelap, kanan = terang. Tarik garis ke atas untuk menerangkan. Klik dua kali pada titik untuk menghapusnya.") } else { isi };
        let sisi = (isi.width() * 0.26).clamp(150.0, 200.0);
        let q = Rect::from_min_max(isi.min + vec2(6.0, 5.0), isi.max - vec2(sisi + 4.0, 5.0));
        self.kanvas_besar(ui, q, cl);

        // Kolom pengatur.
        let s = Rect::from_min_max(pos2(isi.right() - sisi, isi.top()), isi.max).shrink2(vec2(6.0, 4.0));
        let t = (s.height() / 11.0).min(23.0);
        let baris = |i: usize| Rect::from_min_size(s.min + vec2(0.0, t * i as f32), vec2(s.width(), t));
        let mut n = g.clone();
        let mut key = None;
        let mut selesai = false;
        let kotak = |ui: &mut egui::Ui, q: Rect, i: usize, on: bool, nama: String, tip: &str| {
            let resp = ui.interact(q, ui.scope_id().with(&nama), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &nama));
            ui.painter().rect_filled(q, 2, if on { SALURAN[i].2 } else { SALURAN[i].2.gamma_multiply(0.3) });
            if resp.hovered() || resp.has_focus() {
                ui.painter().rect_stroke(q, 2, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            }
            ui.painter().text(q.center(), Align2::CENTER_CENTER, SALURAN[i].0, FontId::proportional(10.0), if on && i == 0 { Color32::BLACK } else { Color32::WHITE });
            resp.on_hover_text(tip).clicked()
        };
        let petak_kecil = |b: Rect, i: usize| Rect::from_center_size(pos2(b.right() - 24.0 - (3 - i) as f32 * 20.0, b.center().y), vec2(17.0, 14.0));
        let judul = |ui: &egui::Ui, b: Rect, l: &str| {
            ui.painter().text(b.left_center(), Align2::LEFT_CENTER, l, FontId::new(11.0, egui::FontFamily::Name("bold".into())), NETRAL.text);
        };
        let ulang = |ui: &mut egui::Ui, b: Rect, nama: &str| {
            let q = Rect::from_center_size(pos2(b.right() - 6.0, b.center().y), vec2(14.0, 16.0));
            let resp = ui.interact(q, ui.scope_id().with(("ulang", nama)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Atur ulang {nama}")));
            ui.painter().text(q.center(), Align2::CENTER_CENTER, ic::ARROW_COUNTER_CLOCKWISE, FontId::proportional(12.0), if resp.hovered() || resp.has_focus() { NETRAL.text } else { NETRAL.dim });
            resp.on_hover_text(format!("Atur ulang {nama}")).clicked()
        };
        judul(ui, baris(0), "Edit");
        for i in 0..4 {
            if kotak(ui, petak_kecil(baris(0), i), i, self.warna.saluran == i, format!("Kurva {}", SALURAN[i].1), &format!("Atur kurva {}", SALURAN[i].1)) {
                self.warna.saluran = i;
            }
            let b = baris(i + 1);
            let nama = format!("Kekuatan kurva {}", SALURAN[i].1);
            let (ch, end) = rel(ui, Rect::from_min_max(b.min, pos2(b.right() - 50.0, b.bottom())), &nama, &mut n.curve_mix[i], 0.0, 1.0, 1.0, SALURAN[i].2);
            let (ch2, end2) = angka(ui, Rect::from_center_size(pos2(b.right() - 32.0, b.center().y), vec2(30.0, 16.0)), &format!("Angka {nama}"), &nama, &mut n.curve_mix[i], (100.0, 0.0), 0.5, 0);
            if ulang(ui, b, &nama) {
                n.curve_mix[i] = 1.0;
                n.curves[i].clear();
                (key, selesai) = (Some(format!("kuat-kurva{i}")), true);
            }
            if ch || ch2 {
                key = Some(format!("kuat-kurva{i}"));
            }
            selesai |= end || end2;
        }
        let b = baris(6);
        judul(ui, b, "Soft Clip");
        for i in 0..3 {
            if kotak(ui, petak_kecil(b, i + 1), i + 1, self.warna.lunak[i], format!("Soft Clip {}", SALURAN[i + 1].1), "Pilih warna yang ikut diatur") {
                self.warna.lunak[i] = !self.warna.lunak[i];
                if self.warna.lunak == [false; 3] {
                    self.warna.lunak[i] = true;
                }
            }
        }
        if ulang(ui, b, "Soft Clip") {
            n.soft_clip = Default::default();
            (key, selesai) = (Some("lunak".into()), true);
        }
        let pertama = self.warna.lunak.iter().position(|x| *x).unwrap_or(0);
        let acuan = SoftClip::default();
        for (i, (l, tip, lo, hi)) in [("Low", "Batas bagian paling gelap", 0.0, 0.45), ("Low Soft", "Kelembutan di batas gelap", 0.0, 1.0), ("High", "Batas bagian paling terang", 0.55, 1.0), ("High Soft", "Kelembutan di batas terang", 0.0, 1.0)].into_iter().enumerate() {
            let b = baris(i + 7);
            let ambil = |s: &SoftClip| [s.low, s.low_soft, s.high, s.high_soft][i];
            ui.painter().text(b.left_center(), Align2::LEFT_CENTER, l, FontId::proportional(11.0), NETRAL.dim);
            let mut v = ambil(&n.soft_clip[pertama]);
            let (ch, end) = rel(ui, Rect::from_min_max(b.min + vec2(56.0, 0.0), b.max), &format!("Soft Clip {l}: {tip}"), &mut v, lo, hi, ambil(&acuan), NETRAL.text);
            if ch {
                for (_, s) in n.soft_clip.iter_mut().enumerate().filter(|(c, _)| self.warna.lunak[*c]) {
                    *[&mut s.low, &mut s.low_soft, &mut s.high, &mut s.high_soft][i] = v;
                }
                key = Some(format!("lunak{i}"));
            }
            selesai |= end;
        }
        if let Some(k) = key {
            self.set_grade(cl.id, n, &k);
        }
        if selesai {
            self.seal();
        }
    }

    /// Kurva dengan sebaran warna gambar di belakangnya.
    fn kanvas_besar(&mut self, ui: &mut egui::Ui, q: Rect, cl: &Clip) {
        let g = cl.grade.clone().unwrap_or_default();
        let resp = ui.interact(q, ui.scope_id().with("kanvas-kurva"), Sense::click_and_drag());
        let paint = ui.painter().with_clip_rect(q);
        paint.rect_filled(q, 0, Color32::from_rgb(0x20, 0x1f, 0x24));
        let dalam = q.shrink(10.0);
        if let Some(b) = self.sebaran(ui.ctx()).filter(|b| b.len() == 256) {
            // Dua tingkat digabung; ujung hitam dan putih tidak ikut menentukan tingginya.
            let v: Vec<[f32; 3]> = b.chunks(2).map(|x| [0, 1, 2].map(|c| (x[0][c] + x[1][c]) as f32)).collect();
            let maks = v[1..127].iter().flatten().fold(1.0f32, |a, b| a.max(*b));
            let y = |n: f32| dalam.bottom() - (n / maks).min(1.0) * dalam.height() * 0.94;
            let x = |i: usize| dalam.left() + i as f32 / 127.0 * dalam.width();
            let isi = |f: &dyn Fn(&[f32; 3]) -> f32, warna: Color32| {
                let mut m = egui::Mesh::default();
                for (i, k) in v.iter().enumerate() {
                    m.colored_vertex(pos2(x(i), dalam.bottom()), warna);
                    m.colored_vertex(pos2(x(i), y(f(k))), warna);
                    if i > 0 {
                        let b = i as u32 * 2;
                        m.add_triangle(b - 2, b - 1, b);
                        m.add_triangle(b - 1, b, b + 1);
                    }
                }
                paint.add(egui::Shape::mesh(m));
            };
            for c in 0..3 {
                isi(&move |k| k[c], SALURAN[c + 1].2.gamma_multiply(0.2));
                let t: Vec<Pos2> = v.iter().enumerate().map(|(i, k)| pos2(x(i), y(k[c]))).collect();
                paint.add(egui::Shape::line(t, Stroke::new(1.0, SALURAN[c + 1].2.gamma_multiply(0.35))));
            }
            // Bagian yang dipakai sedikitnya dua warna tampil abu-abu.
            isi(&|k| k[0].max(k[1]).min(k[0].min(k[1]).max(k[2])), Color32::from_rgba_unmultiplied(98, 98, 104, 190));
        }
        // Kurva saluran lain tetap terlihat tipis.
        for c in (0..4).filter(|c| *c != self.warna.saluran && !g.curves[*c].is_empty()) {
            let t: Vec<Pos2> = (0..=64).map(|k| k as f32 / 64.0).map(|x| pos2(dalam.left() + x * dalam.width(), dalam.bottom() - crate::look::curve(&g.curves[c], x) * dalam.height())).collect();
            paint.add(egui::Shape::line(t, Stroke::new(1.0, SALURAN[c].2.gamma_multiply(0.7))));
        }
        let mut warna = NETRAL;
        warna.line = Color32::from_rgb(0x38, 0x37, 0x3d);
        self.kanvas_kurva(ui, cl, self.warna.saluran, q, resp, warna);
    }

    /// Panel Penyesuaian di HP dalam mode lanjutan: pengatur yang sama, satu tab sekali tampil.
    pub(super) fn warna_hp(&mut self, ui: &mut egui::Ui, asli: &Clip) {
        use super::inspector::{Unit, note, row};
        use super::theme::segments;
        let cl = self.klip_node(asli);
        let mut tab = self.warna.tab_hp;
        egui::ScrollArea::horizontal().id_salt("tab-warna-hp").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button(format!("{} Mode biasa", ic::ARROW_LEFT)).clicked() {
                    self.buka_warna(false);
                }
                for (i, l) in ["Roda", "Kurva", "Node", "Scopes", "HSL", "Dasar"].into_iter().enumerate() {
                    let r = ui.add(egui::Button::selectable(tab == i, l));
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, tab == i, format!("Warna {l}")));
                    if r.clicked() {
                        tab = i;
                    }
                }
            });
        });
        self.warna.tab_hp = tab;
        if tab != 2 && simpul::semua(&asli.grade.clone().unwrap_or_default()).len() > 1 {
            note(ui, &format!("Mengatur node {:02}. Pilih node lain di tab Node.", self.node_terpilih(asli)));
        }
        egui::ScrollArea::vertical().id_salt(("warna-hp", tab)).auto_shrink(false).show(ui, |ui| {
            theme::reveal(ui);
            ui.set_max_width(ui.available_width() - 6.0);
            let w = ui.available_width();
            let g = cl.grade.clone().unwrap_or_default();
            match tab {
                0 => {
                    let mut i = self.warna.roda_hp;
                    segments(ui, &[(0, "Lift"), (1, "Gamma"), (2, "Gain"), (3, "Offset")], &mut i);
                    self.warna.roda_hp = i;
                    // Roda, pengatur terang, dan angkanya selalu terlihat sekaligus.
                    let (k, _) = ui.allocate_exact_size(vec2(w, (ui.clip_rect().bottom() - ui.cursor().top() - 4.0).clamp(250.0, 400.0)), Sense::hover());
                    self.satu_roda(ui, k, i, &cl);
                    let mut u = g.primaries;
                    let mut selesai = false;
                    let mut key = None;
                    for (l, v, a, b) in [("Kontras", &mut u.contrast, 0.0, 2.0), ("Pivot", &mut u.pivot, 0.0, 1.0), ("Saturasi", &mut u.saturation, 0.0, 2.0), ("Rona", &mut u.hue, -1.0, 1.0), ("Campuran terang", &mut u.lum_mix, 0.0, 1.0)] {
                        let (ch, end) = row(ui, l, v, a..=b, Unit::Percent);
                        if ch {
                            key = Some(l);
                        }
                        selesai |= end;
                    }
                    if ui.button("Atur ulang roda").clicked() {
                        u = Utama::default();
                        (key, selesai) = (Some("ulang"), true);
                    }
                    if let Some(k) = key {
                        self.ubah_utama(&cl, &format!("utama-{k}"), |x| *x = u);
                    }
                    if selesai {
                        self.seal();
                    }
                }
                1 => {
                    let mut i = self.warna.saluran;
                    segments(ui, &[(0, "Semua"), (1, "Merah"), (2, "Hijau"), (3, "Biru")], &mut i);
                    self.warna.saluran = i;
                    let (k, _) = ui.allocate_exact_size(vec2(w, (w * 0.7).clamp(200.0, 320.0)), Sense::hover());
                    self.kanvas_besar(ui, k, &cl);
                    note(ui, "Kiri = gelap, kanan = terang. Ketuk dua kali pada titik untuk menghapusnya.");
                    // Kurva bisa baru saja ditarik, jadi isinya dibaca ulang.
                    let kini = self.p.clip(asli.id).map(|c| self.klip_node(c)).and_then(|c| c.grade).unwrap_or_default();
                    let mut n = kini.clone();
                    let mut selesai = row(ui, "Kekuatan kurva", &mut n.curve_mix[i], 0.0..=1.0, Unit::Percent).1;
                    ui.add_space(6.0);
                    ui.label(bold("Soft Clip"));
                    note(ui, "Melembutkan batas paling gelap dan paling terang.");
                    let mut s = n.soft_clip[0];
                    for (l, v, a, b) in [("Low", &mut s.low, 0.0, 0.45), ("Low Soft", &mut s.low_soft, 0.0, 1.0), ("High", &mut s.high, 0.55, 1.0), ("High Soft", &mut s.high_soft, 0.0, 1.0)] {
                        selesai |= row(ui, l, v, a..=b, Unit::Percent).1;
                    }
                    if s != kini.soft_clip[0] {
                        n.soft_clip = [s; 3];
                    }
                    if ui.button("Atur ulang kurva").clicked() {
                        n = Grade { curves: Default::default(), curve_mix: [1.0; 4], soft_clip: Default::default(), ..n };
                        selesai = true;
                    }
                    if n != kini {
                        self.set_grade(asli.id, n, "kurva-hp");
                    }
                    if selesai {
                        self.seal();
                    }
                }
                2 => {
                    let (k, _) = ui.allocate_exact_size(vec2(w, 280.0), Sense::hover());
                    petak(ui, "node-hp", k, |ui| self.panel_node(ui, k, Some(asli)));
                    note(ui, "Tiap kotak adalah satu tahap koreksi. Tarik titik hijau untuk menyambung, tahan sebuah node untuk pilihan lainnya.");
                }
                3 => {
                    let mut j = self.warna.skop;
                    segments(ui, &Jenis::LANJUTAN.map(|j| (j.0, j.2)), &mut j);
                    self.warna.skop = j;
                    let (k, resp) = ui.allocate_exact_size(vec2(w, (w * 0.62).clamp(180.0, 300.0)), Sense::hover());
                    self.grafik(ui, k, resp, j, true);
                }
                4 => self.hsl(ui, &cl),
                _ => self.color(ui, asli, asli.media_id().is_some()),
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(self.warna.sebelum, "Lihat sebelum koreksi").clicked() {
                    self.warna.sebelum = !self.warna.sebelum;
                }
                if ui.button("Salin warna").clicked() {
                    self.warna.salinan = Some(salinan(asli));
                    self.say("Warna klip disalin. Pilih klip lain, lalu ketuk Tempel warna.");
                }
                if let Some(set) = self.warna.salinan.clone()
                    && ui.button("Tempel warna").clicked()
                {
                    self.run(Command::SetClip { clip: asli.id, set });
                }
            });
        });
    }

    fn panel_scopes(&mut self, ui: &mut egui::Ui, r: Rect) {
        ui.painter().rect_filled(r, 0, NETRAL.panel);
        let (a, isi) = kepala(ui, r, "Scopes");
        let nama = Jenis::LANJUTAN.iter().find(|j| j.0 == self.warna.skop).map_or("", |j| j.2);
        petak(ui, "pilih-scopes", Rect::from_min_max(pos2(a.right() - 120.0, a.top() + 1.0), a.max - vec2(4.0, 0.0)), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(RichText::new(format!("{nama} {}", ic::CARET_DOWN)).size(11.5), |ui| {
                    for (j, _, l) in Jenis::LANJUTAN {
                        if ui.selectable_label(self.warna.skop == j, l).clicked() {
                            self.warna.skop = j;
                            ui.close();
                        }
                    }
                });
            });
        });
        let isi = if self.warna.bantuan {
            let t = match self.warna.skop {
                Jenis::Parade => "Sebaran merah, hijau, dan biru dari kiri ke kanan gambar. Bila tingginya sama, warnanya seimbang. 0 = hitam, 1023 = putih.",
                Jenis::Waveform => "Tingkat terang dari kiri ke kanan gambar. 0 = hitam, 1023 = putih.",
                Jenis::Histogram => "Banyaknya titik di tiap tingkat terang.",
                Jenis::Vektor => "Arah = rona, jarak dari tengah = kepekatan. Kulit sebaiknya di dekat garis miring.",
            };
            self.petunjuk(ui, isi, t)
        } else {
            isi
        };
        let resp = ui.interact(isi, ui.scope_id().with("grafik"), Sense::hover());
        self.grafik(ui, isi, resp, self.warna.skop, true);
    }

    fn kaki(&mut self, ui: &mut egui::Ui, r: Rect) {
        ui.painter().rect_filled(r, 0, NETRAL.bg);
        ui.painter().image(self.logo.id(), Rect::from_center_size(r.left_center() + vec2(18.0, 0.0), vec2(18.0, 18.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        ui.painter().text(r.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, "CanCut", FontId::proportional(11.5), NETRAL.dim);
        for (i, (g, l, tip)) in [(ic::SCISSORS, "Edit", "Kembali ke mode biasa"), (ic::PALETTE, "Warna", "Layar yang sedang dibuka"), (ic::EXPORT, "Ekspor", "Simpan video jadi (Ctrl+E)")].into_iter().enumerate() {
            let q = Rect::from_center_size(r.center() + vec2((i as f32 - 1.0) * 92.0, 0.0), vec2(90.0, r.height()));
            let resp = ui.interact(q, ui.scope_id().with(("halaman", i)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, i == 1, format!("Halaman {l}")));
            if i == 1 {
                ui.painter().rect_filled(q, 0, Color32::BLACK);
                ui.painter().hline(q.x_range(), q.top(), Stroke::new(1.5, NETRAL.accent));
            }
            ui.painter().text(q.center(), Align2::CENTER_CENTER, format!("{g} {l}"), FontId::proportional(12.0), if i == 1 || resp.hovered() || resp.has_focus() { NETRAL.text } else { NETRAL.dim });
            if resp.on_hover_text(tip).clicked() {
                match i {
                    0 => self.buka_warna(false),
                    2 => self.open_export(),
                    _ => {}
                }
            }
        }
        petak(ui, "atur", Rect::from_min_max(pos2(r.right() - 34.0, r.top() + 3.0), r.max), |ui| {
            if ikon(ui, false, ic::GEAR, "Pengaturan", "") {
                self.show_settings = true;
            }
        });
    }

    /// Tombol pintas khusus layar Warna. Yang mengubah susunan klip sengaja tidak ada di sini.
    pub(super) fn keys_warna(&mut self, ctx: &egui::Context) {
        let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        let node = self.selection.first().and_then(|id| self.p.clip(*id)).map(|c| (c.id, self.node_terpilih(c)));
        if let Some((id, n)) = node {
            if hit(Modifiers::ALT, Key::S) {
                self.tambah_node(id, n, false);
            }
            if hit(Modifiers::ALT, Key::P) {
                self.tambah_node(id, n, true);
            }
            if (hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace)) && self.p.clip(id).is_some_and(|c| c.grade.as_ref().is_some_and(|g| g.graph.is_some())) {
                self.hapus_node(id, n);
            }
        }
        if hit(Modifiers::COMMAND, Key::I) {
            self.pick_files();
        }
        if hit(Modifiers::COMMAND, Key::E) {
            self.open_export();
        }
        if hit(Modifiers::NONE, Key::Escape) && self.full {
            self.set_full(ctx, false);
        }
    }
}

enum Isi {
    Kartu(Card),
    /// None = pilih file baru.
    Lut(Option<String>),
}
impl Isi {
    fn ikon(&self) -> &'static str {
        match self {
            Isi::Kartu(Card::Filter(_)) => ic::CIRCLE_HALF,
            Isi::Kartu(_) => ic::STAR_FOUR,
            Isi::Lut(Some(_)) => ic::CUBE,
            Isi::Lut(None) => ic::FOLDER_OPEN,
        }
    }
}
fn nama_file(p: &str) -> String {
    std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
fn salinan(cl: &Clip) -> ClipPatch {
    ClipPatch { color: Some(cl.color), lut: Some(cl.lut.clone()), filter: Some(cl.filter.clone()), grade: Some(cl.grade.clone()), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roda_dan_rgb_bolak_balik() {
        for v in [vec2(0.3, -0.7), vec2(1.0, 0.0), vec2(-0.2, 0.4)] {
            assert!((dari_rgb(ke_rgb(v)) - v).length() < 1e-5);
            assert!((dari_layar(ke_layar(v)) - v).length() < 1e-5);
        }
        // Menarik ke arah merah di layar benar-benar menambah merah.
        let g = ke_rgb(dari_layar(ke_layar(vec2(1.0, 0.0))));
        assert!(g[0] > 0.6 && g[1] < 0.0 && g[2] < 0.0);
    }
    #[test]
    fn tulisan_layar_warna_terbaca() {
        for latar in [NETRAL.panel, NETRAL.raised, NETRAL.bg, NETRAL.hover] {
            assert!(theme::kontras(NETRAL.text, latar) >= 4.5 && theme::kontras(NETRAL.dim, latar) >= 3.5, "{latar:?}");
        }
        assert!(theme::kontras(NETRAL.on_accent, NETRAL.accent) >= 4.5);
    }
}
