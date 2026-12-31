//! Roda Lift/Gamma/Gain/Offset, kurva, Soft Clip, node, dan Parade.
mod common;
use cancut::commands::NoServices;
use cancut::look::{bake, warnai};
use cancut::model::*;
use cancut::simpul::{self, KELUAR, MASUK, MAKS};
use cancut::skop::{Jenis, hitung, ukuran};
use common::*;

fn abu(v: f32) -> [f32; 3] {
    [v; 3]
}
fn utama(f: impl Fn(&mut Utama)) -> Grade {
    let mut g = Grade::default();
    f(&mut g.primaries);
    g
}
fn dekat(a: [f32; 3], b: [f32; 3], e: f32) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= e)
}
/// Beberapa warna yang mewakili seluruh kubus.
fn contoh() -> Vec<[f32; 3]> {
    (0..6 * 6 * 6).map(|i| [(i % 6) as f32 / 5.0, (i / 6 % 6) as f32 / 5.0, (i / 36) as f32 / 5.0]).collect()
}

/// Isi lama dibaca, diolah, dan ditulis persis seperti sebelumnya.
#[test]
fn proyek_lama_tidak_berubah() {
    let lama = r#"{"hsl":[[0.2,0.0,0.0],[0.0,0.0,0.0],[0.0,0.0,0.0],[0.0,0.0,0.0],[0.0,0.0,0.0],[0.0,0.0,0.0],[0.0,0.0,0.0],[0.0,0.0,0.0]],"curves":[[[0.0,0.0],[0.4,0.55],[1.0,1.0]],[],[],[[0.0,0.1],[1.0,0.9]]],"wheels":[[0.3,-0.2,0.1],[0.0,0.0,0.0],[0.1,0.4,-0.2]]}"#;
    let g: Grade = serde_json::from_str(lama).unwrap();
    assert_eq!(serde_json::to_string(&g).unwrap(), lama);
    assert_eq!(serde_json::to_string(&g.sanitized()).unwrap(), lama);
    // Sidik jari tabel warna, dihitung dari kode sebelum tugas ini.
    let t = bake(None, Some(&g), None);
    let mut h = 0xcbf29ce484222325u64;
    for b in t.data.iter().flatten().flat_map(|v| v.to_bits().to_le_bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    println!("  sidik {h:#x} ukuran {}", t.size);
    assert_eq!((t.size, h), (33, SIDIK_LAMA));
}
const SIDIK_LAMA: u64 = 0xcf6dc5d3311a6192;

#[test]
fn nilai_netral_tidak_mengubah_gambar() {
    let g = Grade::default();
    assert!(g.is_empty());
    for c in contoh() {
        assert_eq!(warnai(&g, c), c);
    }
}
#[test]
fn lift_untuk_gelap_gain_untuk_terang_offset_untuk_semua() {
    let geser = |g: &Grade| [0.05, 0.5, 0.95].map(|v| warnai(g, abu(v))[1] - v);
    let l = geser(&utama(|u| u.lift[0] = 0.2));
    assert!(l[0] > 0.15 && l[1] > 0.05 && l[2] < 0.02, "lift {l:?}");
    let g = geser(&utama(|u| u.gain[0] = 0.8));
    assert!(g[2] < -0.15 && g[1] < -0.05 && g[0] > -0.02, "gain {g:?}");
    let m = geser(&utama(|u| u.gamma[0] = 0.4));
    assert!(m[1] > 0.08 && m[1] > m[0] && m[1] > m[2] && m[2] < 0.03, "gamma {m:?}");
    let o = geser(&utama(|u| u.offset = [0.04; 3]));
    assert!(o.iter().all(|v| (v - 0.04).abs() < 1e-5), "offset {o:?}");
}
/// Roda warna menambah warna tanpa mengubah terang; campuran terang 0 membiarkan terangnya ikut berubah.
#[test]
fn campuran_terang_menjaga_terang() {
    let luma = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let mut g = utama(|u| u.gain[1] = 1.3);
    let a = warnai(&g, abu(0.5));
    assert!((luma(a) - 0.5).abs() < 1e-4 && a[0] > a[1] + 0.1, "{a:?}");
    g.primaries.lum_mix = 0.0;
    let b = warnai(&g, abu(0.5));
    assert!(dekat(b, [0.65, 0.5, 0.5], 1e-4), "{b:?}");
}
#[test]
fn kontras_memakai_pivot_dan_saturasi_nol_menjadi_abu() {
    let g = utama(|u| (u.contrast, u.pivot) = (1.5, 0.3));
    assert!(dekat(warnai(&g, abu(0.3)), abu(0.3), 1e-5));
    assert!(warnai(&g, abu(0.6))[0] > 0.7 && warnai(&g, abu(0.2))[0] < 0.18);
    let k = warnai(&utama(|u| u.saturation = 0.0), [0.8, 0.3, 0.1]);
    assert!(dekat(k, abu(k[0]), 1e-5));
    // Rona diputar penuh kembali ke awal.
    let c = [0.7, 0.4, 0.3];
    assert!(dekat(warnai(&utama(|u| u.hue = 1.0), c), warnai(&utama(|u| u.hue = -1.0), c), 0.01));
}
#[test]
fn kekuatan_kurva_dan_soft_clip() {
    let mut g = Grade::default();
    g.curves[0] = vec![[0.0, 0.0], [0.5, 0.8], [1.0, 1.0]];
    let penuh = warnai(&g, abu(0.5))[0];
    g.curve_mix[0] = 0.5;
    assert!((warnai(&g, abu(0.5))[0] - (0.5 + penuh) / 2.0).abs() < 1e-5);
    let mut s = Grade::default();
    s.soft_clip = [SoftClip { low: 0.1, high: 0.8, ..Default::default() }; 3];
    assert!(dekat(warnai(&s, abu(0.02)), abu(0.1), 1e-5) && dekat(warnai(&s, abu(0.95)), abu(0.8), 1e-5) && dekat(warnai(&s, abu(0.5)), abu(0.5), 1e-5));
    // Dengan pelunak, garisnya tetap naik dan tidak melewati batas.
    s.soft_clip = [SoftClip { low: 0.1, low_soft: 0.6, high: 0.8, high_soft: 0.6 }; 3];
    let v: Vec<f32> = (0..=100).map(|i| warnai(&s, abu(i as f32 / 100.0))[0]).collect();
    assert!(v.windows(2).all(|w| w[1] >= w[0] - 1e-6) && v[0] >= 0.1 - 1e-6 && v[100] <= 0.8 + 1e-6);
    assert!(v[80] < 0.8 - 0.01, "pelunak tidak terasa: {}", v[80]);
}

fn gelapkan() -> Grade {
    utama(|u| u.gain[0] = 0.5)
}
/// Node pertama menggelapkan, node kedua menambah offset.
#[test]
fn node_berurutan_dan_sejajar() {
    let mut g = gelapkan();
    let a = simpul::POKOK;
    let b = simpul::tambah(&mut g, a, false).unwrap();
    // Node kosong tidak mengubah apa pun.
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.3), 1e-5));
    simpul::isi_mut(&mut g, b).unwrap().primaries.offset = [0.1; 3];
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.4), 1e-5), "berurutan {:?}", warnai(&g, abu(0.6)));
    // Dimatikan: hanya node pertama yang bekerja.
    simpul::matikan(&mut g, b, true);
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.3), 1e-5));

    // Sejajar: perubahan kedua cabang dijumlahkan, jadi node kosong di samping tidak melemahkan apa pun.
    let mut g = gelapkan();
    let b = simpul::tambah(&mut g, a, true).unwrap();
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.3), 1e-5));
    simpul::isi_mut(&mut g, b).unwrap().primaries.offset = [0.1; 3];
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.4), 1e-5), "sejajar {:?}", warnai(&g, abu(0.6)));
    let r = g.graph.as_ref().unwrap();
    assert_eq!(r.nodes.iter().filter(|n| n.mixer).count(), 1);
    // Cabang ketiga memakai penggabung yang sama.
    let c = simpul::tambah(&mut g, b, true).unwrap();
    assert_eq!(g.graph.as_ref().unwrap().nodes.iter().filter(|n| n.mixer).count(), 1);
    // Menghapus cabang sampai tinggal satu membuang penggabungnya, dan gambarnya kembali.
    simpul::hapus(&mut g, c).unwrap();
    simpul::hapus(&mut g, b).unwrap();
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.3), 1e-5));
    assert!(g.sanitized().graph.is_none());
}
#[test]
fn sambungan_melingkar_ditolak_dan_jumlah_dibatasi() {
    let mut g = Grade::default();
    let a = simpul::POKOK;
    let b = simpul::tambah(&mut g, a, false).unwrap();
    let c = simpul::tambah(&mut g, b, false).unwrap();
    let e = simpul::sambung(&mut g, c, a).unwrap_err().to_string();
    assert!(e.contains("lingkaran"), "{e}");
    assert!(simpul::sambung(&mut g, a, a).is_err() && simpul::sambung(&mut g, KELUAR, a).is_err() && simpul::sambung(&mut g, a, MASUK).is_err());
    // Lewati node tengah: sambungan lama ke tujuan diganti.
    simpul::isi_mut(&mut g, b).unwrap().primaries.gain[0] = 0.0;
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.0), 1e-5));
    simpul::sambung(&mut g, a, c).unwrap();
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.6), 1e-5));
    // Tanpa jalan dari masuk ke keluar, gambar tampil apa adanya.
    simpul::putus(&mut g, c, KELUAR);
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.6), 1e-5));
    let mut g = Grade::default();
    while simpul::tambah(&mut g, a, false).is_ok() {}
    assert_eq!(simpul::semua(&g).len(), MAKS);
    assert!(simpul::tambah(&mut g, a, true).is_err());
}
/// Node pertama pun boleh dihapus; isi node berikutnya tetap bekerja.
#[test]
fn node_pertama_bisa_dihapus() {
    let mut g = gelapkan();
    let b = simpul::tambah(&mut g, simpul::POKOK, false).unwrap();
    simpul::isi_mut(&mut g, b).unwrap().primaries.offset = [0.1; 3];
    simpul::hapus(&mut g, simpul::POKOK).unwrap();
    assert!(dekat(warnai(&g, abu(0.6)), abu(0.7), 1e-5), "{:?}", warnai(&g, abu(0.6)));
    assert!(simpul::hapus(&mut g, simpul::POKOK).is_err(), "node terakhir harus tetap ada");
}
/// File proyek yang rusak atau dibuat AI: sambungan aneh dibuang, tidak macet, dan tidak bersarang.
#[test]
fn rangkaian_rusak_dirapikan() {
    let mut g: Grade = serde_json::from_str(r#"{"graph":{"nodes":[{"id":2,"grade":{"primaries":{"gain":[9e9,1,1,1]},"graph":{"nodes":[{"id":5}],"links":[]}}},{"id":2},{"id":3}],"links":[[0,2],[2,3],[3,2],[7,8],[3,255],[2,255],[1,1]]}}"#).unwrap();
    g = g.sanitized();
    let r = g.graph.as_ref().unwrap();
    assert_eq!(r.nodes.iter().map(|n| n.id).collect::<Vec<_>>(), [2, 3]);
    assert!(r.nodes.iter().all(|n| n.grade.graph.is_none()));
    assert!(warnai(&g, abu(0.5)).iter().all(|v| v.is_finite()));
    assert_eq!(g.sanitized(), g);
}
/// Tabel warna yang dipakai GPU sama dengan hitungan langsung, untuk rangkaian penuh sekalipun.
#[test]
fn seluruh_rangkaian_menjadi_satu_tabel() {
    let mut g = utama(|u| {
        u.lift = [0.03, 0.02, 0.0, -0.03];
        u.gamma = [0.15, 0.0, 0.0, 0.1];
        u.gain = [1.1, 1.05, 1.0, 0.9];
        u.contrast = 1.15;
    });
    for i in 1..MAKS {
        let n = simpul::tambah(&mut g, simpul::POKOK, i % 3 == 0).ok();
        if let Some(n) = n {
            simpul::isi_mut(&mut g, n).unwrap().primaries.offset = [0.01, 0.0, -0.01];
        }
    }
    let t = std::time::Instant::now();
    let l = bake(None, Some(&g), None);
    println!("  {} node, tabel {}: {:.1} ms", simpul::semua(&g).len(), l.size, t.elapsed().as_secs_f64() * 1000.0);
    let n = l.size as usize;
    for i in (0..l.data.len()).step_by(97) {
        let c = [i % n, i / n % n, i / n / n].map(|v| v as f32 / (n - 1) as f32);
        assert!(dekat(l.data[i], warnai(&g, c), 1e-6));
    }
}
/// Parade: merah, hijau, dan biru di sepertiga masing-masing, pada tinggi yang benar.
#[test]
fn parade_benar_pada_warna_yang_diketahui() {
    let (w, h) = (60, 20);
    let data: Vec<u8> = (0..w * h).flat_map(|_| [255u8, 128, 0, 255]).collect();
    let r = hitung(Jenis::Parade, &data, w, h, w * 4);
    let (gw, gh) = ukuran(Jenis::Parade);
    let tinggi = |c: usize| (0..gh).find(|y| r.gambar[(y * gw + gw / 6 + c * gw / 3) * 4 + c] > 60).map(|y| 1.0 - y as f32 / (gh - 1) as f32);
    let v: Vec<f32> = (0..3).map(|c| tinggi(c).unwrap()).collect();
    assert!((v[0] - 1.0).abs() < 0.02 && (v[1] - 0.502).abs() < 0.02 && v[2] < 0.02, "{v:?}");
    // Tidak ada warna lain di sepertiga merah.
    assert!((0..gh).all(|y| r.gambar[(y * gw + gw / 6) * 4 + 1] < 60));
}
/// Perintah biasa membawa rangkaian, bisa diurungkan, dan lolos simpan-buka.
#[test]
fn rangkaian_lewat_perintah_dan_proyek() {
    let mut e = editor();
    let m = import(&mut e, &sync_clip(320, 180, 30, 4));
    let a = add(&mut e, m, 0.0, 0.0, 2.0);
    let mut g = gelapkan();
    simpul::tambah(&mut g, simpul::POKOK, true).unwrap();
    let sebelum = serde_json::to_string(e.project()).unwrap();
    e.apply(&cancut::commands::Command::SetClip { clip: a, set: cancut::commands::ClipPatch { grade: Some(Some(g.clone())), ..Default::default() } }, &NoServices).unwrap();
    let p: Project = serde_json::from_str(&serde_json::to_string(e.project()).unwrap()).unwrap();
    assert_eq!(p.clip(a).unwrap().grade.as_ref(), Some(&g));
    e.undo();
    assert_eq!(serde_json::to_string(e.project()).unwrap(), sebelum);
}
