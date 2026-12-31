//! Outro logo CanCut: mati sampai pengguna menyalakannya, dan video pengguna sendiri tidak pernah tersentuh.
mod common;
use cancut::commands::*;
use cancut::export::*;
use cancut::model::*;
use cancut::outro::{Letak, Outro, tambah};
use cancut::style::AnimKind;
use common::*;
use serde_json::json;

fn proyek(rasio: &str) -> Editor {
    let mut e = editor();
    let m = import(&mut e, &sync_clip(640, 360, 30, 3));
    add(&mut e, m, 0.0, 0.0, 2.0);
    e.apply(&serde_json::from_value(json!({"cmd":"set_canvas","ratio":rasio})).unwrap(), &NoServices).unwrap();
    e
}
fn nyalakan(e: &mut Editor, o: Outro) {
    e.apply(&Command::SetOutro { outro: Some(o) }, &NoServices).unwrap();
}
fn tujuan(nama: &str) -> Settings {
    let path = dir("outro").join(nama);
    let _ = std::fs::remove_file(&path);
    Settings { path, short: 360, fps: 30, codec: Codec::H264, video_kbps: 6000, audio_kbps: 192, engine: Some(Engine::Cpu) }
}
fn frame(j: &serde_json::Value) -> u64 {
    j["streams"].as_array().unwrap().iter().find(|s| s["codec_type"] == "video").unwrap()["nb_read_packets"].as_str().unwrap().parse().unwrap()
}

#[test]
fn mati_untuk_proyek_baru_dan_lama() {
    assert!(Project::new("a", "a").outro.is_none());
    let e = proyek("16:9");
    // Selama mati tidak ada kolom baru di berkasnya, jadi isinya sama dengan proyek versi lama.
    let j = serde_json::to_value(e.project()).unwrap();
    assert!(j.get("outro").is_none());
    let p: Project = serde_json::from_value(j).unwrap();
    assert!(p.outro.is_none());
    let l = lib("outro-mati");
    assert!(tambah(&p, &l).is_none());
    assert!(!l.dir.join("outro-logo.png").exists());
    // Timeline kosong tidak mendapat outro walaupun dinyalakan.
    let mut kosong = Project::new("b", "b");
    kosong.outro = Some(Outro::default());
    assert!(tambah(&kosong, &l).is_none());
}

#[test]
fn hanya_pengguna_yang_menyalakan() {
    for j in [json!({"cmd":"set_outro","outro":{}}), json!({"cmd":"set_outro","outro":{"lama":705600}})] {
        assert!(parse_agent_command(&j).unwrap_err().to_string().contains("tidak terdaftar"));
    }
    assert!(!AGENT_COMMANDS.iter().any(|c| c.0.contains("outro") || c.1.contains("outro")));
    let mut e = proyek("16:9");
    let sebelum = e.snapshot();
    nyalakan(&mut e, Outro { lama: ticks(99.0), letak: Letak::Bawah, gerak: AnimKind::Shake });
    // Nilai di luar batas dirapikan, dan isi timeline tidak bertambah.
    assert_eq!(e.project().outro, Some(Outro { lama: ticks(5.0), letak: Letak::Bawah, gerak: AnimKind::ZoomIn }));
    assert_eq!((e.project().duration(), &e.project().tracks, &e.project().media), (sebelum.duration(), &sebelum.tracks, &sebelum.media));
    let p: Project = serde_json::from_value(serde_json::to_value(e.project()).unwrap()).unwrap();
    assert_eq!(p.outro, e.project().outro);
    e.undo().unwrap();
    assert_eq!(*e.snapshot(), *sebelum);
}

#[test]
fn ekspor_dengan_dan_tanpa_outro() {
    let l = lib("outro-ekspor");
    for (rasio, w, h) in [("16:9", 640u32, 360u32), ("9:16", 360, 640), ("21:9", 640, 274)] {
        let mut e = proyek(rasio);
        let nama = rasio.replace(':', "-");
        let mati = tujuan(&format!("{nama}-mati.mp4"));
        let r = run(e.project(), &l, &mati, &Progress::default()).unwrap();
        assert_eq!((r.frames, frame(&info(&mati.path))), (60, 60));
        let isi: Vec<Vec<u8>> = [0.4, 1.0, 1.95].iter().map(|t| Renderer::new(e.project(), &l, r.size.0, r.size.1).unwrap().still(ticks(*t)).unwrap()).collect();

        nyalakan(&mut e, Outro::default());
        let nyala = tujuan(&format!("{nama}-nyala.mp4"));
        let r = run(e.project(), &l, &nyala, &Progress::default()).unwrap();
        assert_eq!((r.frames, frame(&info(&nyala.path))), (135, 135));
        assert_eq!(r.size, (w, h));
        let q = tambah(e.project(), &l).unwrap();
        let mut g = Renderer::new(&q, &l, w, h).unwrap();
        // Gambar milik pengguna sama persis sampai titik terakhir: tidak ada tanda apa pun di atasnya.
        for (t, a) in [0.4, 1.0, 1.95].iter().zip(&isi) {
            assert!(g.still(ticks(*t)).unwrap() == *a, "{rasio} detik {t} berubah");
        }
        // Di tengah outro: latar menutup sampai sudut, dan logonya ada di tengah mendatar.
        let b = g.still(ticks(3.4)).unwrap();
        for (x, y) in [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)] {
            assert!(near(px(&b, w, x, y), [8, 16, 25], 3), "{rasio} sudut {x},{y}: {:?}", px(&b, w, x, y));
        }
        let terang: Vec<(u32, u32)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| px(&b, w, *x, *y).iter().all(|v| *v > 200)).collect();
        let (x0, x1) = (terang.iter().map(|q| q.0).min().unwrap(), terang.iter().map(|q| q.0).max().unwrap());
        assert!(terang.len() > 500 && (x0 as i32 - (w - 1 - x1) as i32).abs() <= w as i32 / 50 && x0 > w / 20, "{rasio}: {} titik, {x0}..{x1} dari {w}", terang.len());
        // Video hasil ekspor sama dengan gambar yang dihitung untuk pratinjau.
        let f = dir("outro").join(format!("{nama}.png"));
        let _ = std::fs::remove_file(&f);
        ff(&["-ss", "3.4", "-i", nyala.path.to_str().unwrap(), "-frames:v", "1"], &f);
        let v = image::open(&f).unwrap().into_rgba8();
        let beda = v.as_raw().iter().zip(&b).map(|(a, b)| (*a as f64 - *b as f64).abs()).sum::<f64>() / b.len() as f64;
        assert!(beda < 2.5, "{rasio}: rata-rata beda {beda}");
        // Menghilang dengan halus di akhir.
        let akhir = g.still(q.duration() - 1).unwrap();
        assert!(near(px(&akhir, w, w / 2, h / 2), [8, 16, 25], 12), "{:?}", px(&akhir, w, w / 2, h / 2));
        println!("{rasio}: 60 -> 135 frame, beda ekspor {beda:.2}");
    }
}

#[test]
fn suara_terpisah_tidak_ikut_memanjang() {
    let l = lib("outro-suara");
    let mut e = proyek("16:9");
    nyalakan(&mut e, Outro::default());
    let f = dir("outro").join("suara.wav");
    let _ = std::fs::remove_file(&f);
    run_audio(e.project(), &l, &f, cancut::ubah::Format::Wav, 192, &Progress::default()).unwrap();
    let d: f64 = info(&f)["streams"][0]["duration"].as_str().unwrap().parse().unwrap();
    assert!((d - 2.0).abs() < 0.05, "{d}");
}
