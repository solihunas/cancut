//! Scopes di panel Penyesuaian. Gambar pratinjau dibaca balik dari GPU hanya selama grafiknya tampil.
use super::App;
use super::theme::{pal, segments};
use crate::model::*;
use crate::skop::{Hasil, Jenis, hitung, krominan, ukuran};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};
use eframe::wgpu;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// Jarak antar-pembacaan (detik): cukup untuk mata, dan ringan saat video diputar.
const JEDA: f64 = 0.09;

struct Baca {
    buf: wgpu::Buffer,
    w: u32,
    h: u32,
    jenis: Jenis,
    /// 0 = menunggu, 1 = siap, 2 = gagal.
    kabar: Arc<AtomicU8>,
}
type Kunci = (Arc<Project>, Ticks, u32, u32, Jenis);

#[derive(Default)]
pub struct Skop {
    /// Grafik yang diminta panel, dan nomor gambar layar saat memintanya.
    minta: Option<(Jenis, u64)>,
    baca: Option<Baca>,
    simpanan: Option<wgpu::Buffer>,
    pub hasil: Option<Hasil>,
    tex: Option<egui::TextureHandle>,
    /// Isi gambar yang terakhir dibaca, bila gambarnya sudah lengkap.
    sudah: Option<Kunci>,
    kapan: f64,
    /// Berapa kali GPU diminta menyalin gambar. Tetap 0 selama scopes tidak dibuka.
    pub salinan: u64,
}
impl Skop {
    /// Dipanggil sesudah pratinjau digambar.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn langkah(&mut self, ctx: &egui::Context, d: &wgpu::Device, q: &wgpu::Queue, t: &wgpu::Texture, p: &Arc<Project>, at: Ticks, lengkap: bool) {
        let Some((jenis, pass)) = self.minta else { return };
        if ctx.cumulative_pass_nr().saturating_sub(pass) > 3 {
            // Panelnya sudah ditutup: semua dilepas.
            *self = Skop { salinan: self.salinan, ..Default::default() };
            return;
        }
        if let Some(b) = &self.baca {
            let _ = d.poll(wgpu::PollType::Poll);
            match b.kabar.load(Relaxed) {
                0 => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(12));
                    return;
                }
                1 => {
                    let b = self.baca.take().unwrap();
                    if let Ok(m) = b.buf.get_mapped_range(..) {
                        let r = hitung(b.jenis, &m, b.w as usize, b.h as usize, crate::compositor::align(b.w * 4) as usize);
                        let (gw, gh) = ukuran(b.jenis);
                        let i = egui::ColorImage::from_rgba_unmultiplied([gw, gh], &r.gambar);
                        match &mut self.tex {
                            Some(t) => t.set(i, egui::TextureOptions::LINEAR),
                            None => self.tex = Some(ctx.load_texture("scopes", i, egui::TextureOptions::LINEAR)),
                        }
                        self.hasil = Some(r);
                        ctx.request_repaint();
                    }
                    b.buf.unmap();
                    self.simpanan = Some(b.buf);
                }
                _ => {
                    self.baca = None;
                    self.simpanan = None;
                }
            }
        }
        let (w, h) = (t.width(), t.height());
        if self.sudah.as_ref().is_some_and(|s| Arc::ptr_eq(&s.0, p) && (s.1, s.2, s.3, s.4) == (at, w, h, jenis)) {
            return;
        }
        let now = ctx.input(|i| i.time);
        let sisa = JEDA - (now - self.kapan);
        if self.salinan > 0 && sisa > 0.0 && sisa <= JEDA {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(sisa));
            return;
        }
        let stride = crate::compositor::align(w * 4);
        let size = stride as u64 * h as u64;
        let buf = self.simpanan.take().filter(|b| b.size() == size).unwrap_or_else(|| d.create_buffer(&wgpu::BufferDescriptor { label: Some("scopes"), size, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false }));
        let mut enc = d.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            t.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        q.submit([enc.finish()]);
        let kabar = Arc::new(AtomicU8::new(0));
        let k = kabar.clone();
        buf.map_async(wgpu::MapMode::Read, .., move |r| k.store(if r.is_ok() { 1 } else { 2 }, Relaxed));
        self.baca = Some(Baca { buf, w, h, jenis, kabar });
        self.sudah = lengkap.then(|| (p.clone(), at, w, h, jenis));
        self.kapan = now;
        self.salinan += 1;
        ctx.request_repaint_after(std::time::Duration::from_millis(12));
    }
}

impl App {
    /// Banyaknya gambar yang pernah disalin dari GPU untuk scopes, dan hitungan terakhirnya.
    pub fn scopes(&self) -> (u64, Option<&Hasil>) {
        self.preview.as_ref().map_or((0, None), |p| (p.skop.salinan, p.skop.hasil.as_ref()))
    }
    /// Tombol nyala/mati dan grafiknya, di atas pengaturan warna.
    pub(super) fn skop(&mut self, ui: &mut egui::Ui) {
        let mut kini = Jenis::dari(&self.settings.scopes);
        let lama = kini;
        ui.horizontal(|ui| {
            let mut on = kini.is_some();
            if ui.checkbox(&mut on, "Scopes").on_hover_text("Grafik terang dan warna dari gambar pratinjau, sesudah koreksi warna").changed() {
                kini = on.then_some(Jenis::Histogram);
            }
            if let Some(j) = &mut kini {
                segments(ui, &Jenis::ALL.map(|j| (j.0, j.2)), j);
            }
        });
        if kini != lama {
            self.settings.scopes = Jenis::ALL.iter().find(|j| Some(j.0) == kini).map_or("", |j| j.1).into();
            self.save_settings();
        }
        let Some(j) = kini else { return };
        let tinggi = if j == Jenis::Vektor { 150.0 } else { 104.0 };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), tinggi), Sense::hover());
        self.grafik(ui, r, resp, j, false);
        self.mentok(ui);
    }
    /// Sebaran warna gambar pratinjau, untuk latar kurva. Scopes lain boleh tampil bersamaan.
    pub(super) fn sebaran(&mut self, ctx: &egui::Context) -> Option<Vec<[u32; 3]>> {
        let s = &mut self.preview.as_mut()?.skop;
        let pass = ctx.cumulative_pass_nr();
        if s.minta.is_none_or(|m| pass.saturating_sub(m.1) > 1) {
            s.minta = Some((s.minta.map_or(Jenis::Histogram, |m| m.0), pass));
        }
        Some(s.hasil.as_ref()?.batang.clone())
    }
    /// Satu grafik di dalam `r`. `rinci` = angka 0 sampai 1023 di layar Warna.
    pub(super) fn grafik(&mut self, ui: &mut egui::Ui, r: Rect, resp: egui::Response, j: Jenis, rinci: bool) {
        let Some(pv) = &mut self.preview else { return };
        let s = &mut pv.skop;
        s.minta = Some((j, ui.ctx().cumulative_pass_nr()));
        if s.hasil.is_none() {
            ui.ctx().request_repaint();
        }
        let tinggi = r.height().min(r.width());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Grafik scopes"));
        let paint = ui.painter_at(r);
        // Latarnya selalu gelap, supaya warna grafiknya terbaca sama di kedua tema.
        paint.rect_filled(r, if rinci { 0 } else { 6 }, Color32::BLACK);
        let (garis, tulis) = (Stroke::new(1.0, Color32::from_white_alpha(34)), Color32::from_gray(150));
        let angka = |q, a, s: &str| paint.text(q, a, s, FontId::proportional(9.5), tulis);
        let isi = match j {
            Jenis::Vektor => Rect::from_center_size(r.center(), vec2(tinggi - 8.0, tinggi - 8.0)),
            Jenis::Waveform | Jenis::Parade => Rect::from_min_max(r.min + vec2(26.0, 7.0), r.max - vec2(6.0, 7.0)),
            Jenis::Histogram => Rect::from_min_max(r.min + vec2(6.0, 6.0), r.max - vec2(6.0, 15.0)),
        };
        if let (Some(t), Some(h)) = (&s.tex, &s.hasil)
            && h.jenis == j
        {
            paint.image(t.id(), isi, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        match j {
            Jenis::Histogram => {
                for k in 1..4 {
                    paint.vline(isi.left() + isi.width() * k as f32 / 4.0, isi.y_range(), garis);
                }
                angka(isi.left_bottom() + vec2(0.0, 2.0), Align2::LEFT_TOP, "Gelap");
                angka(isi.center_bottom() + vec2(0.0, 2.0), Align2::CENTER_TOP, "Tengah");
                angka(isi.right_bottom() + vec2(0.0, 2.0), Align2::RIGHT_TOP, "Terang");
            }
            Jenis::Waveform | Jenis::Parade => {
                let n = if rinci { 8 } else { 4 };
                for k in 0..=n {
                    let y = isi.bottom() - isi.height() * k as f32 / n as f32;
                    paint.hline(isi.x_range(), y, garis);
                    let t = if rinci { (k * 128).min(1023) } else { k * 25 };
                    angka(pos2(isi.left() - 4.0, y), Align2::RIGHT_CENTER, &t.to_string());
                }
            }
            Jenis::Vektor => {
                let o = isi.center();
                let ke = |u: f32, v: f32| o + vec2(u, -v) * isi.width();
                paint.circle_stroke(o, isi.width() / 2.0, garis);
                paint.circle_stroke(o, isi.width() / 4.0, garis);
                paint.hline(isi.x_range(), o.y, garis);
                paint.vline(o.x, isi.y_range(), garis);
                // Sasaran warna 75%, seperti batang warna standar.
                for (n, w) in [("R", [0.75, 0.0, 0.0]), ("Mg", [0.75, 0.0, 0.75]), ("B", [0.0, 0.0, 0.75]), ("Cy", [0.0, 0.75, 0.75]), ("G", [0.0, 0.75, 0.0]), ("Yl", [0.75, 0.75, 0.0])] {
                    let (u, v) = krominan(w[0], w[1], w[2]);
                    let q = ke(u, v);
                    paint.rect_stroke(Rect::from_center_size(q, vec2(7.0, 7.0)), 0, Stroke::new(1.0, Color32::from_white_alpha(110)), egui::StrokeKind::Middle);
                    angka(q + vec2(u, -v).normalized() * 11.0, Align2::CENTER_CENTER, n);
                }
                // Garis warna kulit.
                let a = 123f32.to_radians();
                paint.line_segment([o, o + vec2(a.cos(), -a.sin()) * isi.width() / 2.0], Stroke::new(1.0, Color32::from_rgb(232, 170, 130)));
                angka(r.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, "Garis miring = warna kulit");
            }
        }
    }
    fn mentok(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        if let Some((g, t)) = self.preview.as_ref().and_then(|p| p.skop.hasil.as_ref()).map(|h| h.mentok).filter(|m| m.0 > 0.005 || m.1 > 0.005) {
            let mut v = vec![];
            if g > 0.005 {
                v.push(format!("{:.0}% hitam pekat", (g * 100.0).max(1.0)));
            }
            if t > 0.005 {
                v.push(format!("{:.0}% putih penuh", (t * 100.0).max(1.0)));
            }
            ui.label(RichText::new(format!("Detail hilang: {}", v.join(" · "))).color(c.dim).small());
        }
    }
}
