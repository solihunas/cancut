//! Warna, huruf, dan ukuran untuk tema gelap dan terang.
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Theme, ThemePreference};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub video: Color32,
    pub audio: Color32,
    pub title: Color32,
    /// Lapisan penyesuaian di timeline.
    pub fx: Color32,
    /// Garis klip terpilih.
    pub chosen: Color32,
    pub danger: Color32,
    pub ok: Color32,
    pub stage: Color32,
}

const fn c(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const DARK: Palette = Palette {
    bg: c(0x0B0C0E),
    panel: c(0x1A1B1E),
    raised: c(0x292B2F),
    hover: c(0x36393E),
    line: c(0x2D2F34),
    text: c(0xEDEEF0),
    dim: c(0x9A9EA6),
    accent: c(0x2CC6D4),
    on_accent: c(0x03191C),
    video: c(0x1D5E6A),
    audio: c(0x2A4C8C),
    title: c(0x99562F),
    fx: c(0x69489C),
    chosen: c(0xFFFFFF),
    danger: c(0xFF6B6B),
    ok: c(0x5CCB95),
    stage: c(0x101113),
};
pub const LIGHT: Palette = Palette {
    bg: c(0xDDE0E4),
    panel: c(0xFBFBFC),
    raised: c(0xECEEF1),
    hover: c(0xDDE1E6),
    line: c(0xD3D7DC),
    text: c(0x1B1D20),
    dim: c(0x5C626B),
    accent: c(0x0A7480),
    on_accent: c(0xFFFFFF),
    video: c(0x9CD2DA),
    audio: c(0xA9C0EC),
    title: c(0xF0C4A3),
    fx: c(0xCFBBEE),
    chosen: c(0x073A40),
    danger: c(0xC22F2F),
    ok: c(0x1C7D50),
    stage: c(0xEDEFF2),
};

/// Warna aksen siap pakai. Yang pertama adalah bawaan CanCut dan disimpan sebagai teks kosong.
pub const AKSEN: [(&str, &str); 8] = [
    ("Toska", ""),
    ("Biru", "#4C8DFF"),
    ("Nila", "#7C83FF"),
    ("Ungu", "#B06CF5"),
    ("Merah muda", "#F0609E"),
    ("Jingga", "#F58A3C"),
    ("Kuning", "#EBC02F"),
    ("Hijau", "#4CC26A"),
];
/// Kontras terkecil supaya tulisan terbaca (WCAG AA).
const TERBACA: f32 = 4.5;

/// Kontras dua warna, 1 sampai 21.
pub fn kontras(a: Color32, b: Color32) -> f32 {
    let terang = |c: Color32| {
        let [r, g, b, _] = egui::Rgba::from(c).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (terang(a), terang(b));
    a.max(b) / a.min(b)
}
fn campur(a: Color32, b: Color32, k: f32) -> Color32 {
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
/// "#RRGGBB"; selain itu tidak dikenal.
pub fn urai_aksen(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
/// Palet dengan aksen pilihan. Warnanya dicerahkan atau digelapkan seperlunya supaya tetap terbaca;
/// teks kosong atau tidak dikenal = aksen bawaan.
pub fn palet(tema: Theme, aksen: &str) -> Palette {
    let mut p = if tema == Theme::Dark { DARK } else { LIGHT };
    let Some([r, g, b]) = urai_aksen(aksen) else { return p };
    let (asal, tuju) = (Color32::from_rgb(r, g, b), if tema == Theme::Dark { Color32::WHITE } else { Color32::BLACK });
    // Aksen juga dipakai sebagai warna tulisan di atas panel dan tombol.
    p.accent = (0..=100).map(|k| campur(asal, tuju, k as f32 / 100.0)).find(|a| kontras(*a, p.panel) >= TERBACA && kontras(*a, p.raised) >= TERBACA).unwrap_or(tuju);
    p.on_accent = if kontras(p.accent, Color32::BLACK) >= kontras(p.accent, Color32::WHITE) { Color32::BLACK } else { Color32::WHITE };
    p
}
/// Latar pilihan: seterlihat mungkin selama tulisan di atasnya masih terbaca.
pub fn latar_pilihan(p: &Palette, tema: Theme) -> Color32 {
    let penuh = if tema == Theme::Dark { 0.45 } else { 0.28 };
    let k = (0..=45).map(|i| penuh - i as f32 * 0.01).find(|k| *k <= 0.05 || [p.panel, p.raised, p.bg].iter().all(|d| kontras(p.text, d.blend(p.accent.gamma_multiply(*k))) >= TERBACA));
    p.accent.gamma_multiply(k.unwrap_or(0.05))
}

fn kunci_palet() -> egui::Id {
    egui::Id::unique("palet-aksen")
}
pub fn pal(ctx: &egui::Context) -> Palette {
    let gelap = ctx.theme() == Theme::Dark;
    match ctx.data(|d| d.get_temp::<[Palette; 2]>(kunci_palet())) {
        Some([g, t]) => if gelap { g } else { t },
        None => if gelap { DARK } else { LIGHT },
    }
}
/// Layar Warna selalu abu-abu gelap netral, juga saat aplikasi bertema terang, supaya mata tidak salah menilai warna.
pub const NETRAL: Palette = Palette {
    bg: c(0x18191D),
    panel: c(0x29282E),
    raised: c(0x222127),
    hover: c(0x3A3940),
    line: c(0x18181C),
    text: c(0xD6D6DA),
    dim: c(0x9C9BA4),
    accent: c(0xF0764A),
    on_accent: c(0x1B0D07),
    stage: c(0x202025),
    ..DARK
};
pub fn pasang_netral(ctx: &egui::Context) {
    ctx.set_theme(ThemePreference::Dark);
    ctx.data_mut(|d| d.insert_temp(kunci_palet(), [NETRAL, LIGHT]));
    ctx.style_mut_of(Theme::Dark, |s| {
        rupa(s, Theme::Dark, &NETRAL);
        let v = &mut s.visuals;
        v.hyperlink_color = NETRAL.accent;
        v.selection.bg_fill = latar_pilihan(&NETRAL, Theme::Dark);
        v.selection.stroke = Stroke::new(1.0, NETRAL.accent);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, NETRAL.accent.gamma_multiply(0.6));
        v.widgets.active.bg_stroke = Stroke::new(1.5, NETRAL.accent);
    });
}
/// Kembali ke tema dan aksen pilihan pengguna.
pub fn lepas_netral(ctx: &egui::Context, tema: &str, aksen: &str) {
    ctx.style_mut_of(Theme::Dark, |s| rupa(s, Theme::Dark, &DARK));
    pasang_aksen(ctx, aksen);
    apply(ctx, tema);
}
fn rupa(s: &mut egui::Style, theme: Theme, p: &Palette) {
    let v = &mut s.visuals;
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.raised;
    v.override_text_color = Some(p.text);
    v.window_corner_radius = CornerRadius::same(12);
    let w = &mut v.widgets;
    for (x, fill) in [(&mut w.noninteractive, p.panel), (&mut w.inactive, p.raised), (&mut w.hovered, p.hover), (&mut w.active, p.hover), (&mut w.open, p.hover)] {
        x.bg_fill = fill;
        x.weak_bg_fill = fill;
        x.corner_radius = CornerRadius::same(6);
        x.bg_stroke = Stroke::NONE;
        x.fg_stroke = Stroke::new(1.0, p.text);
        x.expansion = 0.0;
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    // Kotak centang dan rel slider: lebih kontras daripada tombol.
    w.inactive.bg_fill = if theme == Theme::Dark { c(0x4A4E56) } else { c(0xBFC5CD) };
}
/// Pasang warna aksen di kedua tema.
pub fn pasang_aksen(ctx: &egui::Context, aksen: &str) {
    let dua = [Theme::Dark, Theme::Light].map(|t| palet(t, aksen));
    ctx.data_mut(|d| d.insert_temp(kunci_palet(), dua));
    for (theme, p) in [Theme::Dark, Theme::Light].into_iter().zip(dua) {
        ctx.style_mut_of(theme, |s| {
            let v = &mut s.visuals;
            v.hyperlink_color = p.accent;
            v.selection.bg_fill = latar_pilihan(&p, theme);
            v.selection.stroke = Stroke::new(1.0, p.accent);
            // Fokus papan ketik harus selalu terlihat.
            v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.6));
            v.widgets.active.bg_stroke = Stroke::new(1.5, p.accent);
        });
    }
    #[cfg(target_os = "android")]
    crate::sistem::aksen(dua.map(|p| [p.accent, p.on_accent].map(|c| u32::from_be_bytes([255, c.r(), c.g(), c.b()]))));
}

pub fn apply(ctx: &egui::Context, name: &str) {
    #[cfg(target_os = "android")]
    crate::sistem::light_bars(name == "light");
    ctx.set_theme(match name {
        "light" => ThemePreference::Light,
        "system" => ThemePreference::System,
        _ => ThemePreference::Dark,
    });
}

pub fn setup(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    for (name, font) in ["ui", "ui-bold"].into_iter().zip(crate::sistem::ui_fonts()) {
        if let Some((b, weight)) = font {
            let mut d = FontData::from_owned(b);
            if weight > 0.0 {
                d.tweak.coords.push(b"wght", weight);
            }
            f.font_data.insert(name.into(), Arc::new(d));
        }
    }
    egui_phosphor::add_to_fonts(&mut f, egui_phosphor::Variant::Regular);
    if f.font_data.contains_key("ui") {
        f.families.entry(FontFamily::Proportional).or_default().insert(0, "ui".into());
    }
    let mut bold = f.families[&FontFamily::Proportional].clone();
    if f.font_data.contains_key("ui-bold") {
        bold.insert(0, "ui-bold".into());
    }
    f.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(f);

    for (theme, p) in [(Theme::Dark, DARK), (Theme::Light, LIGHT)] {
        ctx.style_mut_of(theme, |s| {
            s.text_styles = [
                (TextStyle::Small, FontId::proportional(11.5)),
                (TextStyle::Body, FontId::proportional(13.5)),
                (TextStyle::Button, FontId::proportional(13.5)),
                (TextStyle::Heading, FontId::new(18.0, FontFamily::Name("bold".into()))),
                (TextStyle::Monospace, FontId::monospace(12.5)),
            ]
            .into();
            s.spacing.item_spacing = egui::vec2(8.0, 7.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.spacing.interact_size.y = 26.0;
            s.spacing.slider_width = 130.0;
            s.spacing.combo_width = 90.0;
            rupa(s, theme, &p);
        });
    }
    pasang_aksen(ctx, "");
}

/// Dialog di tengah layar dengan jarak tepi yang lega.
pub fn modal(ctx: &egui::Context, id: &str) -> egui::Modal {
    egui::Modal::new(egui::Id::unique(id)).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(20).corner_radius(12))
}

/// Lebar dialog, tidak pernah melebihi layar HP.
pub fn fit(ui: &mut egui::Ui, w: f32) {
    ui.set_width(w.min(ui.ctx().content_rect().width() - 56.0));
}

/// Tombol utama selebar panel.
pub fn wide(ui: &mut egui::Ui, on: bool, text: &str) -> bool {
    let c = pal(ui.ctx());
    let size = egui::vec2(ui.available_width(), 34.0);
    ui.add_enabled_ui(on, |ui| ui.add_sized(size, egui::Button::new(bold(text).color(c.on_accent)).fill(c.accent)).clicked()).inner
}

/// Panel bersudut bulat dengan celah tipis di sekelilingnya.
pub fn card(c: &Palette, inner: i8) -> egui::Frame {
    egui::Frame::new().fill(c.panel).corner_radius(8).outer_margin(2).inner_margin(inner)
}

/// Deretan tab teks dengan garis bawah pada yang aktif. Mengembalikan benar bila pilihan berubah.
pub fn tabs<T: PartialEq + Copy>(ui: &mut egui::Ui, items: &[(T, &str)], cur: &mut T, size: f32) -> bool {
    let c = pal(ui.ctx());
    let old = *cur;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(size * 0.9, 2.0);
        for (v, l) in items {
            let on = *cur == *v;
            let f = FontId::new(size, FontFamily::Name("bold".into()));
            let g = ui.painter().layout_no_wrap((*l).into(), f, Color32::PLACEHOLDER);
            let (r, resp) = ui.allocate_exact_size(g.size() + egui::vec2(0.0, 12.0), egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, *l));
            let hot = on || resp.hovered() || resp.has_focus();
            ui.painter().galley(egui::pos2(r.left(), r.top() + 4.0), g, if hot { c.text } else { c.dim });
            if on || resp.has_focus() {
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 2.0), r.max), 1, c.accent);
            }
            if resp.clicked() {
                *cur = *v;
            }
        }
    });
    old != *cur
}
/// Pilihan bersegmen di dalam satu kotak, untuk sub-halaman.
pub fn segments<T: PartialEq + Copy>(ui: &mut egui::Ui, items: &[(T, &str)], cur: &mut T) -> bool {
    let c = pal(ui.ctx());
    let old = *cur;
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 28.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 6, c.raised);
    let one = w / items.len() as f32;
    for (i, (v, l)) in items.iter().enumerate() {
        let b = egui::Rect::from_min_size(r.min + egui::vec2(one * i as f32, 0.0), egui::vec2(one, 28.0)).shrink(2.0);
        let resp = ui.interact(b, ui.scope_id().with(("segmen", *l)), egui::Sense::click());
        let on = *cur == *v;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, *l));
        if on || resp.hovered() {
            ui.painter().rect_filled(b, 5, if on { c.panel } else { c.hover });
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(b, 5, Stroke::new(1.5, c.accent), egui::StrokeKind::Inside);
        }
        ui.painter().text(b.center(), egui::Align2::CENTER_CENTER, *l, FontId::proportional(12.0), if on { c.text } else { c.dim });
        if resp.clicked() {
            *cur = *v;
        }
    }
    old != *cur
}
/// Ukuran tombol ikon: lebih besar di layar sentuh.
pub fn finger(ui: &egui::Ui) -> egui::Vec2 {
    if ui.spacing().interact_size.y > 30.0 { egui::vec2(38.0, 36.0) } else { egui::vec2(28.0, 26.0) }
}
/// Tombol ikon tanpa bingkai.
pub fn icon_btn(ui: &mut egui::Ui, on: bool, icon: &str, name: &str, tip: &str) -> bool {
    let r = ui.add_enabled(on, egui::Button::new(egui::RichText::new(icon).size(17.0)).fill(Color32::TRANSPARENT).min_size(finger(ui)));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, name));
    r.on_hover_text(if tip.is_empty() { name.to_string() } else { format!("{name} ({tip})") }).clicked()
}

pub fn bold(t: impl Into<String>) -> egui::RichText {
    egui::RichText::new(t).family(FontFamily::Name("bold".into()))
}

/// Di dalam area gulir: saat papan ketik HP muncul, kolom yang sedang diisi digulir ke tempat yang terlihat.
pub fn reveal(ui: &egui::Ui) {
    if !crate::sistem::PONSEL {
        return;
    }
    let ctx = ui.ctx();
    let id = egui::Id::unique("tinggi-layar");
    let (h, now) = (ctx.content_rect().height(), ctx.input(|i| i.time));
    let (old, at) = ctx.data(|d| d.get_temp::<(f32, f64)>(id)).unwrap_or((h, -9.0));
    let at = if old == h { at } else { now };
    ctx.data_mut(|d| d.insert_temp(id, (h, at)));
    if now - at < 0.6
        && let Some(r) = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f))
    {
        ui.scroll_to_rect(r.rect.expand(10.0), None);
        ctx.request_repaint();
    }
}
