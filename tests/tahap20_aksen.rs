//! Warna aksen: bawaannya tidak berubah, dan warna apa pun tetap terbaca di kedua tema.
use cancut::store::Settings;
use cancut::ui::theme::{AKSEN, DARK, LIGHT, kontras, latar_pilihan, pal, palet, pasang_aksen, setup, urai_aksen};
use eframe::egui::{self, Color32, Theme};

const TEMA: [Theme; 2] = [Theme::Dark, Theme::Light];

#[test]
fn bawaan_sama_dengan_sebelumnya() {
    for (t, p) in [(Theme::Dark, DARK), (Theme::Light, LIGHT)] {
        for s in ["", "biru", "#12", "#GGGGGG", "#é1234", "2CC6D4"] {
            let q = palet(t, s);
            assert_eq!((q.accent, q.on_accent), (p.accent, p.on_accent), "{s}");
        }
        // Latar pilihan yang dipakai sejak versi pertama.
        assert_eq!(latar_pilihan(&p, t), p.accent.gamma_multiply(if t == Theme::Dark { 0.45 } else { 0.28 }));
    }
    assert_eq!(AKSEN[0].1, "");
}

#[test]
fn semua_warna_terbaca_di_kedua_tema() {
    let mut n = 0;
    for r in (0..=255u32).step_by(17) {
        for g in (0..=255u32).step_by(17) {
            for b in (0..=255u32).step_by(17) {
                let s = format!("#{r:02X}{g:02X}{b:02X}");
                for t in TEMA {
                    let p = palet(t, &s);
                    assert!(kontras(p.accent, p.panel) >= 4.5 && kontras(p.accent, p.raised) >= 4.5, "tulisan aksen {s} {t:?}");
                    assert!(kontras(p.on_accent, p.accent) >= 4.5, "tulisan di atas aksen {s} {t:?}");
                    for d in [p.panel, p.raised, p.bg] {
                        assert!(kontras(p.text, d.blend(latar_pilihan(&p, t))) >= 4.5, "tulisan di pilihan {s} {t:?}");
                    }
                    n += 1;
                }
            }
        }
    }
    assert_eq!(n, 8192);
    // Warna yang sudah terbaca tidak diubah.
    assert_eq!(palet(Theme::Dark, "#F58A3C").accent, Color32::from_rgb(0xF5, 0x8A, 0x3C));
    for (nama, kode) in &AKSEN[1..] {
        assert!(urai_aksen(kode).is_some(), "{nama}");
    }
}

#[test]
fn terpasang_di_kedua_tema() {
    let ctx = egui::Context::default();
    assert_eq!(pal(&ctx).accent, DARK.accent);
    setup(&ctx);
    let lama = TEMA.map(|t| ctx.style_of(t));
    pasang_aksen(&ctx, "#B06CF5");
    for t in TEMA {
        ctx.set_theme(t);
        assert_eq!(pal(&ctx).accent, palet(t, "#B06CF5").accent);
        assert_eq!(ctx.style_of(t).visuals.hyperlink_color, palet(t, "#B06CF5").accent);
    }
    // Kembali ke bawaan memulihkan gayanya persis.
    pasang_aksen(&ctx, "");
    for (t, l) in TEMA.into_iter().zip(lama) {
        assert_eq!(ctx.style_of(t).visuals, l.visuals);
    }
}

#[test]
fn pengaturan_lama_tanpa_aksen_tetap_terbuka() {
    let s: Settings = serde_json::from_str(r#"{"theme":"light","snap":false,"agent_laju":"pelan"}"#).unwrap();
    assert_eq!((s.aksen.as_str(), s.theme.as_str(), s.snap, s.agent_laju.as_str()), ("", "light", false, "pelan"));
    let baru = Settings { aksen: "#4CC26A".into(), ..s };
    let j = serde_json::to_string(&baru).unwrap();
    assert_eq!(serde_json::from_str::<Settings>(&j).unwrap().aksen, "#4CC26A");
}
