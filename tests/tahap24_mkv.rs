//! Isi MKV yang umum: berbagai jenis suara, beberapa jalur suara, dan subtitle di dalamnya.
mod common;
use cancut::media::{Library, probe, tool};
use cancut::model::*;
use cancut::takarir;
use common::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Encoder FFmpeg di Android tidak lengkap, jadi file ujinya bisa dibawa dari Windows lewat `CANCUT_TES`.
fn mkv(nama: &str, args: &[&str]) -> PathBuf {
    let p = dir("mkv").join(format!("{nama}.mkv"));
    let mut a = vec!["-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=4"];
    a.extend(args);
    a.extend(["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p"]);
    ff(&a, &p);
    p
}
/// Kekuatan nada `hz` di suara pratinjau, antara detik 1 dan 2 (0 sampai 1).
fn nada(l: &Arc<Library>, m: &Media, hz: f64) -> f64 {
    let a = l.asset(m);
    l.wait_ready(&a, &AtomicBool::new(false)).unwrap();
    let pcm = a.pcm.read().unwrap().clone().expect("suara tidak terbaca");
    assert!((pcm.len() as f64 / 48000.0 - 4.0).abs() < 0.2, "panjang suara {} sampel", pcm.len());
    let (mut x, mut y) = (0.0, 0.0);
    for i in 48000..96000i64 {
        let (v, t) = (pcm.get(i)[0] as f64, std::f64::consts::TAU * hz * i as f64 / 48000.0);
        (x, y) = (x + v * t.cos(), y + v * t.sin());
    }
    2.0 * (x * x + y * y).sqrt() / 48000.0
}

#[test]
fn semua_jenis_suara_mkv_terbaca() {
    let l = lib("mkv");
    let nada_uji = ["-f", "lavfi", "-i", "sine=f=500:r=48000:d=4,volume=4"];
    for (nama, codec) in [
        ("aac", &["-c:a", "aac"][..]),
        ("ac3-51", &["-c:a", "ac3", "-ac", "6"]),
        ("eac3-51", &["-c:a", "eac3", "-ac", "6"]),
        ("dts-51", &["-c:a", "dca", "-strict", "-2", "-ac", "6"]),
        ("truehd", &["-c:a", "truehd", "-strict", "-2"]),
        ("opus", &["-c:a", "libopus"]),
        ("flac", &["-c:a", "flac"]),
        ("mp3", &["-c:a", "libmp3lame"]),
        ("vorbis", &["-c:a", "libvorbis"]),
        ("pcm24", &["-c:a", "pcm_s24le"]),
    ] {
        let mut a = nada_uji.to_vec();
        a.extend(codec);
        let m = probe(&mkv(nama, &a)).unwrap();
        assert!(m.has_audio && m.kind == MediaKind::Video, "{nama}");
        let k = nada(&l, &m, 500.0);
        println!("  {nama}: nada 500 Hz {k:.2}");
        // 5.1 menjadi stereo diturunkan FFmpeg supaya tidak pecah: 0,35 menjadi 0,14.
        assert!(k > 0.1, "{nama}: nadanya tidak terdengar ({k:.3})");
    }
}

#[test]
fn jalur_suara_pertama_yang_dipakai() {
    let l = lib("mkv");
    let f = mkv("dua-suara", &["-f", "lavfi", "-i", "sine=f=500:r=48000:d=4,volume=4", "-f", "lavfi", "-i", "sine=f=1500:r=48000:d=4,volume=4", "-map", "0:v", "-map", "1:a", "-map", "2:a", "-c:a:0", "ac3", "-c:a:1", "aac"]);
    let m = probe(&f).unwrap();
    let (a, b) = (nada(&l, &m, 500.0), nada(&l, &m, 1500.0));
    println!("  jalur 1: {a:.2}, jalur 2: {b:.3}");
    assert!(a > 0.15 && b < 0.01);
}

const SRT: &str = "1\n00:00:00,500 --> 00:00:01,500\nHalo <i>semua</i>\n\n2\n00:00:02,000 --> 00:00:03,250\nBaris dua\nsambungannya\n";
const ASS: &str = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, Alignment\nStyle: Default,Arial,20,&H00FFFFFF,2\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\an8\\b1}Judul\\NAnime\n";
/// Satu subtitle PGS kosong (gambar), cukup supaya jalurnya ada.
fn pgs() -> Vec<u8> {
    let mut v = vec![];
    let mut bagian = |jenis: u8, isi: &[u8]| {
        v.extend(b"PG");
        v.extend(90_000u32.to_be_bytes());
        v.extend(0u32.to_be_bytes());
        v.push(jenis);
        v.extend((isi.len() as u16).to_be_bytes());
        v.extend(isi);
    };
    bagian(0x16, &[1, 64, 0, 180, 0x10, 0, 0, 0x80, 0, 0, 0]);
    bagian(0x17, &[1, 0, 0, 0, 0, 0, 1, 64, 0, 180]);
    bagian(0x80, &[]);
    v
}
fn tulis(nama: &str, isi: &[u8]) -> String {
    let p = dir("mkv").join(nama);
    std::fs::write(&p, isi).unwrap();
    p.to_string_lossy().into_owned()
}
fn film() -> PathBuf {
    let (s, a, g) = (tulis("a.srt", SRT.as_bytes()), tulis("b.ass", ASS.as_bytes()), tulis("c.sup", &pgs()));
    mkv("subtitle", &["-i", &s, "-i", &a, "-i", &g, "-map", "0:v", "-map", "1", "-map", "2", "-map", "3", "-c:s:0", "srt", "-c:s:1", "ass", "-c:s:2", "copy", "-metadata:s:s:0", "language=ind", "-metadata:s:s:1", "language=jpn", "-metadata:s:s:1", "title=Tanda"])
}

#[test]
fn file_uji_benar_berisi_tiga_subtitle() {
    let o = tool("ffprobe").unwrap().args(["-v", "error", "-select_streams", "s", "-show_entries", "stream=codec_name", "-of", "csv=p=0"]).arg(film()).output().unwrap();
    let t = String::from_utf8_lossy(&o.stdout).replace('\r', "");
    assert_eq!(t.trim().lines().collect::<Vec<_>>(), ["subrip", "ass", "hdmv_pgs_subtitle"]);
}

#[test]
fn subtitle_teks_di_dalam_video_bisa_diambil() {
    let j = takarir::dalam(&film()).unwrap();
    println!("  {:?}", j.iter().map(|j| j.label()).collect::<Vec<_>>());
    assert_eq!(j.iter().map(|j| (j.ke, j.teks)).collect::<Vec<_>>(), [(0, true), (1, true), (2, false)]);
    assert!(j[0].label().contains("Indonesia") && j[1].label().contains("Jepang") && j[1].label().contains("Tanda"));
    let ambil = |ke| takarir::ambil(&film(), ke, &AtomicBool::new(false)).unwrap();
    assert_eq!(ambil(0), [(ticks(0.5), ticks(1.5), "Halo semua".into()), (ticks(2.0), ticks(3.25), "Baris dua\nsambungannya".into())]);
    // Penanda gaya ASS tidak ikut menjadi teks.
    assert_eq!(ambil(1), [(ticks(1.0), ticks(2.0), "Judul\nAnime".into())]);
    // Video tanpa subtitle bukan galat.
    assert!(takarir::dalam(&sync_clip(320, 180, 30, 4)).unwrap().is_empty());
}
/// Klip yang dipotong, digeser, dan dipercepat: subtitle mengikuti gambarnya, dan yang terpotong tidak ikut.
#[test]
fn waktu_subtitle_mengikuti_potongan_klip() {
    let mut e = editor();
    let m = import(&mut e, &film());
    let a = add(&mut e, m, 10.0, 1.8, 4.0);
    let v = takarir::ambil(&film(), 0, &AtomicBool::new(false)).unwrap();
    let p = e.project().clone();
    let c = p.clip(a).unwrap();
    assert_eq!(takarir::ke_timeline(&v, &[c]), [(ticks(10.2), ticks(11.45), "Baris dua\nsambungannya".into())]);
    let mut cepat = c.clone();
    cepat.speed = Speed::Constant(2.0);
    assert_eq!(takarir::ke_timeline(&v, &[&cepat])[0].0, ticks(10.1));
}
