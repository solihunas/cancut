//! Bagian "Teks jadi suara": memilih siapa yang membacakan, dan langkah-langkah memakai suara Gemini.
use super::ponsel::Sheet;
use super::theme::{bold, icon_btn, modal, pal, segments, wide};
use super::{App, Msg, Tab};
use crate::gemini::{self, Gemini};
use crate::model::Ticks;
use crate::tts::Sumber;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ic;
use std::sync::atomic::AtomicBool;

const KETENTUAN: &str = "https://aistudio.google.com/docs/terms";
/// Lama menunggu isi papan klip setelah Tempel ditekan, dalam detik.
const TUNGGU: f64 = 1.5;

/// Yang dijalankan setelah pengguna menyetujui pengiriman teks.
#[derive(Clone)]
pub(crate) enum Tunda {
    Ucap(Vec<(Ticks, Option<Ticks>, String)>),
    Contoh,
}
#[derive(Default)]
pub(crate) struct Bicara {
    ada_kunci: Option<bool>,
    memeriksa: bool,
    /// Tempel baru saja ditekan pada waktu ini; hanya saat itu papan klip dibaca.
    tempel: Option<f64>,
    tunda: Option<Tunda>,
}

impl App {
    fn pakai_gemini(&self) -> bool {
        self.settings.sumber_suara == "gemini"
    }
    fn ada_kunci_suara(&mut self) -> bool {
        *self.bicara.ada_kunci.get_or_insert_with(gemini::ada_kunci)
    }
    /// Pembaca yang dipilih pengguna. Bila Gemini belum siap, sebabnya ditampilkan dan tidak ada yang dikirim.
    pub(super) fn pembaca(&mut self, tunda: Tunda) -> Option<Sumber> {
        if !self.pakai_gemini() {
            return Some(Sumber::Perangkat(self.speech.voice.clone()));
        }
        let Some(mesin) = Gemini::tersimpan() else {
            self.bicara.ada_kunci = Some(false);
            self.fail("API key Gemini belum dipasang. Pasang di Audio, Teks jadi suara.");
            return None;
        };
        if !self.settings.gemini_setuju {
            self.bicara.tunda = Some(tunda);
            return None;
        }
        Some(Sumber::Gemini { mesin, suara: self.suara_gemini().into(), gaya: self.gaya_gemini().1.into() })
    }
    fn suara_gemini(&self) -> &'static str {
        gemini::SUARA.iter().find(|s| s.0 == self.settings.gemini_suara).unwrap_or(&gemini::SUARA[0]).0
    }
    fn gaya_gemini(&self) -> (&'static str, &'static str) {
        *gemini::GAYA.iter().find(|g| g.0 == self.settings.gemini_gaya).unwrap_or(&gemini::GAYA[0])
    }
    fn contoh_gemini(&mut self) {
        let Some(by) = self.pembaca(Tunda::Contoh) else { return };
        let kunci = self.kunci_contoh();
        self.sample(&kunci, Box::new(move |d, j| crate::tts::speak(d, gemini::CONTOH, &by, 1.0, &j.cancel)));
    }
    fn kunci_contoh(&self) -> String {
        format!("gemini {} {}", self.suara_gemini(), self.gaya_gemini().0)
    }

    /// Suara perangkat atau Gemini; mengembalikan benar bila Gemini yang dipakai.
    fn pilih_sumber(&mut self, ui: &mut egui::Ui) -> bool {
        let mut g = self.pakai_gemini();
        if segments(ui, &[(false, &format!("Suara {}", crate::sistem::NAMA)), (true, "Suara Gemini (AI)")], &mut g) {
            self.settings.sumber_suara = if g { "gemini" } else { "perangkat" }.into();
            self.save_settings();
        }
        g
    }
    /// Pilihan pembaca untuk teks yang dipilih di timeline. Benar bila siap membacakan.
    pub(super) fn pembaca_teks(&mut self, ui: &mut egui::Ui) -> bool {
        if !self.pilih_sumber(ui) {
            return self.voice_picker(ui);
        }
        if !self.ada_kunci_suara() {
            ui.label("Suara Gemini memakai API key Google Anda sendiri.");
            if wide(ui, true, "Pasang API key Gemini") {
                self.tab = Tab::Audio;
                self.sub.insert(Tab::Audio, 4);
                self.sheet = Some(Sheet::Tools);
            }
            return false;
        }
        self.pilih_gemini(ui);
        self.tempo_bicara(ui);
        true
    }

    pub(super) fn tab_bicara(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        egui::ScrollArea::vertical().id_salt("teks-jadi-suara").auto_shrink(false).show(ui, |ui| {
            let g = self.pilih_sumber(ui);
            if g {
                if !self.ada_kunci_suara() {
                    return self.pasang_kunci(ui);
                }
                self.pilih_gemini(ui);
            } else {
                ui.label(RichText::new(format!("Dibacakan oleh suara {} di {} ini.", crate::sistem::NAMA, crate::sistem::PERANGKAT)).color(c.dim).small());
            }
            // Teks panjang bergulir di kotaknya sendiri, supaya tombol di bawahnya tetap dekat.
            egui::ScrollArea::vertical().id_salt("kotak-suara").max_height(140.0).show(ui, |ui| {
                let r = ui.add(egui::TextEdit::multiline(&mut self.speech.text).desired_rows(4).desired_width(f32::INFINITY).hint_text("Tulis kalimat yang dibacakan"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Kalimat yang dibacakan"));
            });
            let ok = g || self.voice_picker(ui);
            if g {
                self.tempo_bicara(ui);
            }
            if wide(ui, ok && !self.speech.text.trim().is_empty(), "Buat suara") {
                self.speak(vec![(self.playhead, None, self.speech.text.clone())]);
            }
            let subs = self.baris_ucapan();
            if !subs.is_empty() {
                let nama = if g { format!("Bacakan semua subtitle ({} permintaan)", gemini::kelompok(&subs).len()) } else { "Bacakan semua subtitle".into() };
                if ui.add_enabled(ok, egui::Button::new(nama)).clicked() {
                    self.speak(subs);
                }
            }
            if g {
                ui.label(RichText::new("Teks dikirim ke Google memakai API key Anda. Suara yang sudah jadi disimpan di perangkat ini dan tidak diminta ulang.").color(c.dim).small());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} API key Gemini tersimpan", ic::CHECK)).color(c.ok).small());
                    if ui.small_button("Hapus kunci").clicked() {
                        match gemini::hapus_kunci() {
                            Ok(()) => self.bicara.ada_kunci = Some(false),
                            Err(e) => self.fail(format!("{e:#}")),
                        }
                    }
                });
            }
        });
    }

    /// Langkah 1 dan 2: ambil kunci di browser, lalu tempel.
    fn pasang_kunci(&mut self, ui: &mut egui::Ui) {
        let c = pal(ui.ctx());
        ui.label("Suara Gemini memakai API key Google Anda sendiri. Kunci ini terpisah dari kunci Agent AI.");
        ui.add_space(4.0);
        ui.label(bold("1. Buka Google AI Studio, buat kunci, lalu salin"));
        if ui.add_sized([ui.available_width(), 34.0], egui::Button::new(format!("{} Ambil API key gratis", ic::ARROW_SQUARE_OUT))).clicked()
            && let Err(e) = crate::sistem::browse(gemini::HALAMAN_KUNCI)
        {
            self.fail(format!("{e:#}"));
        }
        ui.add_space(4.0);
        ui.label(bold("2. Kembali ke sini, lalu tekan Tempel"));
        if self.bicara.memeriksa {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Memeriksa kunci ke Google…");
            });
        } else if wide(ui, true, "Tempel") {
            match crate::sistem::papan_klip(ui.ctx()) {
                Ok(Some(t)) => self.periksa_kunci(t),
                // Isinya datang sebagai kejadian tempel sesaat lagi.
                Ok(None) => self.bicara.tempel = Some(ui.input(|i| i.time)),
                Err(e) => self.fail(format!("{e:#}")),
            }
        }
        if let Some(t) = self.bicara.tempel {
            let isi = ui.input_mut(|i| {
                let n = i.events.iter().position(|e| matches!(e, egui::Event::Paste(_)))?;
                match i.events.remove(n) {
                    egui::Event::Paste(s) => Some(s),
                    _ => None,
                }
            });
            if let Some(s) = isi {
                self.bicara.tempel = None;
                self.periksa_kunci(s);
            } else if ui.input(|i| i.time) - t > TUNGGU {
                self.bicara.tempel = None;
                self.fail("Tidak ada teks di papan klip. Salin dulu kuncinya di Google AI Studio.");
            } else {
                ui.ctx().request_repaint();
            }
        }
        ui.label(RichText::new(format!("Papan klip hanya dibaca saat Tempel ditekan. Kunci disimpan terenkripsi oleh {}, bukan di file proyek.", crate::sistem::NAMA)).color(c.dim).small());
        self.syarat(ui);
    }
    fn periksa_kunci(&mut self, s: String) {
        self.bicara.memeriksa = true;
        self.background("Memeriksa API key".into(), move |_, j| Gemini::pasang(&s, &j.cancel), Msg::KunciSuara);
    }
    pub(crate) fn kunci_diperiksa(&mut self, r: Result<(), String>) {
        self.bicara.memeriksa = false;
        match r {
            Ok(()) => {
                self.bicara.ada_kunci = Some(true);
                self.say("API key diterima");
            }
            Err(e) => self.fail(e),
        }
    }

    /// Langkah 3 dan 4: suara, contohnya, dan gaya.
    fn pilih_gemini(&mut self, ui: &mut egui::Ui) {
        let (mut suara, mut gaya) = (self.suara_gemini(), self.gaya_gemini().0);
        let (dulu, kunci) = ((suara, gaya), self.kunci_contoh());
        let tampil = |s: &(&str, &str)| format!("{} ({})", s.0, s.1);
        ui.horizontal(|ui| {
            let r = egui::ComboBox::from_id_salt("suara-gemini").width(ui.available_width() - 52.0).selected_text(tampil(gemini::SUARA.iter().find(|s| s.0 == suara).unwrap())).show_ui(ui, |ui| {
                for s in &gemini::SUARA {
                    ui.selectable_value(&mut suara, s.0, tampil(s));
                }
            });
            r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Pilihan suara"));
            match self.sounds.now.as_ref().filter(|n| n.0 == kunci).map(|n| n.1.is_some()) {
                Some(false) => {
                    ui.add_sized(super::theme::finger(ui), egui::Spinner::new().size(16.0));
                }
                bunyi => {
                    let (ikon, nama) = if bunyi.is_some() { (ic::STOP, "Hentikan contoh") } else { (ic::PLAY, "Dengar contoh") };
                    if icon_btn(ui, true, ikon, nama, "") {
                        self.contoh_gemini();
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Gaya");
            let r = egui::ComboBox::from_id_salt("gaya-gemini").width(ui.available_width() - 10.0).selected_text(gaya).show_ui(ui, |ui| {
                for g in &gemini::GAYA {
                    ui.selectable_value(&mut gaya, g.0, g.0);
                }
            });
            r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Gaya bicara"));
        });
        if (suara, gaya) != dulu {
            (self.settings.gemini_suara, self.settings.gemini_gaya) = (suara.into(), gaya.into());
            self.save_settings();
        }
    }

    fn syarat(&mut self, ui: &mut egui::Ui) {
        ui.label("Teks yang dibacakan dikirim ke Google. Video, gambar, dan nama file tidak ikut.");
        ui.label("Di paket gratis, Google boleh memakai teksnya untuk mengembangkan produknya, dan bisa dibaca orang. Jangan kirim hal rahasia.");
        ui.label("Hanya untuk 18 tahun ke atas. Paket gratis tidak berlaku di Wilayah Ekonomi Eropa, Inggris, dan Swiss.");
        if ui.link("Baca ketentuan Google").clicked()
            && let Err(e) = crate::sistem::browse(KETENTUAN)
        {
            self.fail(format!("{e:#}"));
        }
    }
    /// Ditampilkan sekali, sebelum teks pertama dikirim.
    pub(crate) fn izin_gemini(&mut self, ctx: &egui::Context) {
        let Some(tunda) = self.bicara.tunda.clone() else { return };
        modal(ctx, "izin-gemini").show(ctx, |ui| {
            super::theme::fit(ui, 420.0);
            ui.heading("Kirim teks ke Google?");
            self.syarat(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let c = pal(ui.ctx());
                if ui.add(egui::Button::new(bold("Setuju dan lanjutkan").color(c.on_accent)).fill(c.accent)).clicked() {
                    self.bicara.tunda = None;
                    self.settings.gemini_setuju = true;
                    self.save_settings();
                    match tunda {
                        Tunda::Ucap(v) => self.speak(v),
                        Tunda::Contoh => self.contoh_gemini(),
                    }
                } else if ui.button("Batal").clicked() {
                    self.bicara.tunda = None;
                }
            });
        });
    }
}

/// Bacakan semua bagian. Yang sudah jadi tetap tersimpan bila berhenti di tengah.
pub(super) fn bacakan(dir: &std::path::Path, items: Vec<(Ticks, Option<Ticks>, String)>, by: &Sumber, rate: f32, batal: &AtomicBool, maju: impl Fn(f32)) -> anyhow::Result<Vec<(Ticks, crate::model::Media)>> {
    let items = if matches!(by, Sumber::Gemini { .. }) { gemini::kelompok(&items) } else { items };
    let n = items.len();
    let mut out = vec![];
    for (i, (at, room, text)) in items.into_iter().enumerate() {
        if batal.load(std::sync::atomic::Ordering::Relaxed) {
            anyhow::bail!("Dibatalkan");
        }
        let ucap = |rate| {
            crate::tts::speak(dir, &text, by, rate, batal).map_err(|e| match by {
                Sumber::Gemini { .. } if i > 0 => anyhow::anyhow!("{e:#} {i} dari {n} bagian sudah jadi; tekan lagi nanti untuk melanjutkan."),
                _ => e,
            })
        };
        let mut m = ucap(rate)?;
        // Kalau lebih panjang dari baris subtitle-nya, dipercepat secukupnya.
        if let Some(r) = room.filter(|r| m.duration > *r) {
            m = ucap(rate * (m.duration as f32 / r as f32).min(1.6))?;
        }
        out.push((at, m));
        maju((i + 1) as f32 / n as f32);
    }
    Ok(out)
}
