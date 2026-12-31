//! Hitungan scopes, dibandingkan dengan gambar yang isinya diketahui persis.
use cancut::skop::{Jenis, hitung, krominan, ukuran};
use cancut::store::Settings;

/// Gambar dengan sisa byte sampah di ujung tiap baris, seperti salinan dari GPU.
fn gambar(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 3]) -> (Vec<u8>, usize) {
    let stride = (w * 4).div_ceil(256) * 256;
    let mut v = vec![200u8; stride * h];
    for y in 0..h {
        for x in 0..w {
            let c = f(x, y);
            v[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    (v, stride)
}
/// Tempat yang menyala: (x, y) dari kiri atas, untuk satu saluran.
fn nyala(j: Jenis, g: &[u8], c: usize) -> Vec<(usize, usize)> {
    let (w, h) = ukuran(j);
    (0..w * h).filter(|i| g[i * 4 + c] > 0).map(|i| (i % w, i / w)).collect()
}

#[test]
fn histogram_menunjuk_tingkat_yang_benar() {
    let (d, s) = gambar(320, 180, |_, _| [40, 128, 220]);
    let r = hitung(Jenis::Histogram, &d, 320, 180, s);
    for (c, v) in [(0, 40), (1, 128), (2, 220)] {
        let n = nyala(Jenis::Histogram, &r.gambar, c);
        assert!(n.len() == 128 && n.iter().all(|p| p.0 == v), "saluran {c}");
    }
    assert_eq!(r.mentok, (0.0, 0.0));
    // Separuh hitam pekat, seperempat putih penuh.
    let (d, s) = gambar(400, 100, |x, _| if x < 200 { [0; 3] } else if x < 300 { [255; 3] } else { [90; 3] });
    let r = hitung(Jenis::Histogram, &d, 400, 100, s);
    assert!((r.mentok.0 - 0.5).abs() < 0.01 && (r.mentok.1 - 0.25).abs() < 0.01, "{:?}", r.mentok);
}

#[test]
fn waveform_mengikuti_kiri_ke_kanan() {
    // Landai dari hitam ke putih: garisnya naik dari kiri bawah ke kanan atas.
    let (d, s) = gambar(1280, 720, |x, _| [(x * 255 / 1279) as u8; 3]);
    let r = hitung(Jenis::Waveform, &d, 1280, 720, s);
    let n = nyala(Jenis::Waveform, &r.gambar, 1);
    assert!(n.iter().map(|p| p.0).collect::<std::collections::HashSet<_>>().len() > 200);
    for (x, y) in n {
        assert!((y as i32 - (127 - x as i32 / 2)).abs() <= 2, "({x},{y})");
    }
}

#[test]
fn vectorscope_menunjuk_warna() {
    let titik = |c: [u8; 3]| {
        let (d, s) = gambar(64, 64, |_, _| c);
        let n = nyala(Jenis::Vektor, &hitung(Jenis::Vektor, &d, 64, 64, s).gambar, 0);
        assert_eq!(n.len(), 1, "{c:?}");
        n[0]
    };
    // Abu-abu tepat di tengah; merah di atas agak kiri, biru di kanan agak bawah.
    for v in [0, 90, 255] {
        let p = titik([v; 3]);
        assert!(p.0.abs_diff(80) <= 1 && p.1.abs_diff(80) <= 1, "{p:?}");
    }
    let (m, b) = (titik([255, 0, 0]), titik([0, 0, 255]));
    assert!(m.1 < 3 && (55..70).contains(&m.0), "{m:?}");
    assert!(b.0 > 156 && (82..92).contains(&b.1), "{b:?}");
    // Angka baku Rec.709.
    let (u, v) = krominan(1.0, 0.0, 0.0);
    assert!((u + 0.1146).abs() < 1e-3 && (v - 0.5).abs() < 1e-3);
}

#[test]
fn ukuran_aneh_tidak_gagal() {
    for (w, h) in [(2, 2), (3, 700), (1279, 1), (1, 1)] {
        for j in Jenis::ALL {
            let (d, s) = gambar(w, h, |x, y| [(x * 7) as u8, (y * 3) as u8, 200]);
            assert_eq!(hitung(j.0, &d, w, h, s).gambar.len(), ukuran(j.0).0 * ukuran(j.0).1 * 4);
        }
    }
}

#[test]
fn mati_secara_bawaan_dan_pengaturan_lama_terbuka() {
    assert_eq!(Jenis::dari(&Settings::default().scopes), None);
    let s: Settings = serde_json::from_str(r#"{"theme":"dark","moving_cards":false}"#).unwrap();
    assert!(s.scopes.is_empty() && !s.moving_cards);
    assert_eq!(Jenis::dari("nama dari versi lain"), None);
    for j in Jenis::ALL {
        assert_eq!(Jenis::dari(j.1), Some(j.0));
    }
}
