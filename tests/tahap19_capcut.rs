//! Kirim ke CapCut (percobaan). Semuanya di folder CapCut tiruan di dalam target/; folder CapCut sungguhan tidak dibuka.
#![cfg(windows)]
mod common;
use cancut::capcut;
use cancut::commands::{ClipPatch, Command, Editor, NoServices, SubtitleItem, TextPatch};
use cancut::export::Progress;
use cancut::model::*;
use common::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const VERSI: &str = "10.1.0.4336";

/// Folder yang bentuknya seperti %LOCALAPPDATA%\CapCut, berisi satu proyek lama.
fn tiruan(nama: &str, versi: &str) -> PathBuf {
    let d = dir("capcut").join(nama);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Apps").join(versi)).unwrap();
    let r = capcut::folder_draft(&d);
    std::fs::create_dir_all(r.join("Lama/Timelines")).unwrap();
    std::fs::write(r.join("root_meta_info.json"), r#"{"all_draft_store":[],"draft_ids":1}"#).unwrap();
    std::fs::write(r.join("Lama/draft_content.json"), json!({"version": 360000, "new_version": "199.0.0", "last_modified_platform": {"app_version": "10.1.0"}, "tracks": []}).to_string()).unwrap();
    d
}
fn isi(d: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut v = BTreeMap::new();
    for e in std::fs::read_dir(d).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() { v.extend(isi(&p)) } else { v.insert(p.clone(), std::fs::read(&p).unwrap()); }
    }
    v
}
fn baca(p: impl AsRef<Path>) -> Value {
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}
fn terapkan(e: &mut Editor, c: Command) -> Value {
    e.apply(&c, &NoServices).unwrap()
}
fn atur(e: &mut Editor, clip: u64, set: Value) {
    let set: ClipPatch = serde_json::from_value(set).unwrap();
    terapkan(e, Command::SetClip { clip, set });
}
/// Dua potongan video, lapisan kecil, judul, subtitle, dan musik.
fn proyek() -> (Editor, [u64; 5]) {
    let mut e = editor();
    let v = import(&mut e, &sync_clip(320, 180, 30, 6));
    let musik = import(&mut e, &speech_wav());
    let a = add(&mut e, v, 0.0, 1.0, 3.0);
    let b = add(&mut e, v, 2.0, 0.0, 4.0);
    atur(&mut e, b, json!({"speed": 2.0, "volume": 0.5}));
    let t = terapkan(&mut e, Command::AddTrack { kind: TrackKind::Video })["track"].as_u64().unwrap();
    let k = terapkan(&mut e, Command::AddClip { media: v, track: Some(t), start: Some(1.0), src_in: Some(0.0), src_out: Some(2.0) })["clip"].as_u64().unwrap();
    atur(&mut e, k, json!({"x": 0.25, "y": 0.3, "scale": 0.4, "rotation": 15.0, "opacity": 0.8, "muted": true}));
    let j = terapkan(&mut e, Command::AddText { text: "Halo 😀".into(), start: 0.0, duration: 1.5, track: None, style: TextPatch { color: Some([255, 0, 0]), ..Default::default() }, x: 0.0, y: -0.3 })["clip"].as_u64().unwrap();
    terapkan(&mut e, Command::AddSubtitles { items: vec![SubtitleItem { start: 2.0, end: 3.0, text: "Apa kabar".into() }], style: Default::default() });
    let m = terapkan(&mut e, Command::AddClip { media: musik, track: None, start: Some(0.0), src_in: Some(0.0), src_out: Some(1.0) })["clip"].as_u64().unwrap();
    (e, [a, b, k, j, m])
}
fn kirim(d: &Path, p: &Project) -> (PathBuf, Value) {
    let out = capcut::kirim(p, &capcut::siap(d).unwrap(), &[]).unwrap();
    let j = baca(out.join("draft_content.json"));
    (out, j)
}
fn trek<'a>(j: &'a Value, jenis: &str) -> Vec<&'a Value> {
    j["tracks"].as_array().unwrap().iter().filter(|t| t["type"] == jenis).collect()
}
fn bahan<'a>(j: &'a Value, jenis: &str, id: &Value) -> &'a Value {
    j["materials"][jenis].as_array().unwrap().iter().find(|m| m["id"] == *id).unwrap()
}

#[test]
fn isi_proyek_terbawa() {
    let d = tiruan("isi", VERSI);
    let (e, _) = proyek();
    let (out, j) = kirim(&d, e.project());
    assert_eq!((j["new_version"].as_str(), j["version"].as_i64(), j["duration"].as_i64(), j["fps"].as_f64()), (Some("199.0.0"), Some(360000), Some(4_000_000), Some(30.0)));
    assert_eq!((j["canvas_config"]["width"].as_i64(), j["canvas_config"]["height"].as_i64()), (Some(1920), Some(1080)));
    let v = trek(&j, "video");
    assert_eq!(v.len(), 2);
    // Potongan, urutan, kecepatan, dan volume; waktunya mikrodetik.
    let s = v[0]["segments"].as_array().unwrap();
    let w = |x: &Value| (x["start"].as_i64().unwrap(), x["duration"].as_i64().unwrap());
    assert_eq!((w(&s[0]["source_timerange"]), w(&s[0]["target_timerange"])), ((1_000_000, 2_000_000), (0, 2_000_000)));
    assert_eq!((w(&s[1]["source_timerange"]), w(&s[1]["target_timerange"])), ((0, 4_000_000), (2_000_000, 2_000_000)));
    assert_eq!((s[0]["volume"].as_f64(), s[1]["volume"].as_f64(), s[1]["speed"].as_f64()), (Some(1.0), Some(0.5), Some(2.0)));
    assert_eq!(bahan(&j, "speeds", &s[1]["extra_material_refs"][0])["speed"], 2.0);
    let m = bahan(&j, "videos", &s[0]["material_id"]);
    assert_eq!((m["type"].as_str(), m["width"].as_i64(), m["material_id"].clone()), (Some("video"), Some(320), m["id"].clone()));
    assert!(Path::new(m["path"].as_str().unwrap()).is_file() && !m["path"].as_str().unwrap().contains('\\'));
    // Letak: CapCut memakai setengah kanvas dan sumbu y ke atas.
    let c = &v[1]["segments"][0];
    let f = |x: &Value| (x.as_f64().unwrap() * 1000.0).round() / 1000.0;
    assert_eq!((f(&c["clip"]["transform"]["x"]), f(&c["clip"]["transform"]["y"]), f(&c["clip"]["scale"]["x"]), f(&c["clip"]["rotation"]), f(&c["clip"]["alpha"])), (0.5, -0.6, 0.4, 15.0, 0.8));
    assert_eq!(c["volume"], 0.0, "klip yang dibisukan tetap bisu");
    assert!(c["render_index"].as_i64() > s[0]["render_index"].as_i64());
    // Teks dan subtitle; rentangnya dihitung dalam satuan UTF-16.
    let t: Vec<&Value> = trek(&j, "text").into_iter().flat_map(|t| t["segments"].as_array().unwrap()).collect();
    assert_eq!(t.len(), 2);
    let judul = t.iter().map(|s| bahan(&j, "texts", &s["material_id"])).find(|m| m["type"] == "text").unwrap();
    let isi: Value = serde_json::from_str(judul["content"].as_str().unwrap()).unwrap();
    assert_eq!((isi["text"].as_str(), isi["styles"][0]["range"].clone(), isi["styles"][0]["fill"]["content"]["solid"]["color"].clone()), (Some("Halo 😀"), json!([0, 7]), json!([1.0, 0.0, 0.0])));
    assert!(j["materials"]["texts"].as_array().unwrap().iter().any(|m| m["type"] == "subtitle" && m["content"].as_str().unwrap().contains("Apa kabar")));
    let a = trek(&j, "audio");
    assert_eq!((a.len(), w(&a[0]["segments"][0]["target_timerange"])), (1, (0, 1_000_000)));
    assert!(a[0]["segments"][0]["clip"].is_null() && bahan(&j, "audios", &a[0]["segments"][0]["material_id"])["path"].is_string());
    // Berkas pendampingnya saling cocok.
    let pj = baca(out.join("Timelines/project.json"));
    let id = pj["main_timeline_id"].as_str().unwrap();
    assert_eq!((j["id"].as_str(), pj["timelines"][0]["id"].as_str(), baca(out.join("timeline_layout.json"))["dockItems"][0]["timelineIds"][0].as_str()), (Some(id), Some(id), Some(id)));
    assert_eq!(baca(out.join("Timelines").join(id).join("draft_content.json")), j);
    let meta = baca(out.join("draft_meta_info.json"));
    assert_eq!((meta["draft_name"].as_str(), meta["draft_fold_path"].as_str().map(PathBuf::from)), (out.file_name().unwrap().to_str(), Some(out.clone())));
    // Tanda pengenal perangkat tidak dikarang dan tidak disalin.
    assert_eq!((j["platform"]["device_id"].as_str(), j["platform"]["mac_address"].as_str()), (Some(""), Some("")));
}
#[test]
fn proyek_lama_tidak_tersentuh() {
    let d = tiruan("aman", VERSI);
    let sebelum = isi(&d);
    let (e, _) = proyek();
    let mut p = e.project().clone();
    p.name = "Lama".into();
    let (a, _) = kirim(&d, &p);
    let (b, _) = kirim(&d, &p);
    p.name = "../..\\Lama/:*?".into();
    let (c, _) = kirim(&d, &p);
    let r = capcut::folder_draft(&d);
    assert!(a != b && [&a, &b, &c].iter().all(|x| x.parent() == Some(&r) && x.file_name().unwrap() != "Lama"));
    let sesudah = isi(&d);
    for (f, b) in &sebelum {
        assert_eq!(sesudah.get(f), Some(b), "{f:?} berubah");
    }
    assert!(sesudah.keys().filter(|f| !sebelum.contains_key(*f)).all(|f| [&a, &b, &c].iter().any(|x| f.starts_with(x))), "tidak ada sisa di luar proyek baru");
    // Media hilang: ditolak sebelum menulis apa pun.
    p.media[0].path = "Z:/tidak/ada.mp4".into();
    let e = capcut::kirim(&p, &capcut::siap(&d).unwrap(), &[]).unwrap_err().to_string();
    assert!(e.contains("Hubungkan ulang"), "{e}");
    assert_eq!(isi(&d), sesudah);
}
#[test]
fn versi_tidak_dikenal_ditolak() {
    let tolak = |d: &Path, kata: &str| {
        let e = format!("{:#}", capcut::siap(d).unwrap_err());
        assert!(e.contains(kata) && e.contains("paket cadangan"), "{e}");
    };
    tolak(&tiruan("baru", "11.0.0.1"), "11.0.0");
    tolak(&tiruan("lawas", "9.5.0.4050"), "9.5.0");
    // Versi yang dipakai adalah yang tertinggi menurut angkanya, bukan hurufnya.
    let d = tiruan("dua", VERSI);
    std::fs::create_dir_all(d.join("Apps/9.9.0.1")).unwrap();
    assert!(capcut::siap(&d).is_ok());
    tolak(&dir("capcut").join("tidak-ada"), "tidak ditemukan");
    // Proyek terbarunya terkunci atau memakai format lain, walaupun nomor aplikasinya dikenal.
    let d = tiruan("enkripsi", VERSI);
    std::fs::write(capcut::folder_draft(&d).join("Lama/draft_content.json"), "Zm9ybWF0IGxhaW4=").unwrap();
    tolak(&d, "format");
    let d = tiruan("nomor", VERSI);
    std::fs::write(capcut::folder_draft(&d).join("Lama/draft_content.json"), json!({"new_version": "210.0.0", "last_modified_platform": {"app_version": "10.10.0"}}).to_string()).unwrap();
    tolak(&d, "format");
    let d = tiruan("format", VERSI);
    std::fs::write(capcut::folder_draft(&d).join("Lama/draft_content.json"), json!({"new_version": "200.0.0", "last_modified_platform": {"app_version": "10.1.0"}}).to_string()).unwrap();
    tolak(&d, "format");
}
#[test]
fn yang_tidak_terbawa_disebutkan() {
    let (mut e, [a, b, k, j, _]) = proyek();
    let ada = |e: &Editor, kata: &str| capcut::ringkas(e.project()).1.iter().any(|x| x.to_lowercase().contains(kata));
    assert!(!ada(&e, "filter") && !ada(&e, "transisi"));
    atur(&mut e, a, json!({"filter": {"name": "film_hangat", "amount": 0.6}, "fx": [{"kind": "blur", "amount": 0.4}], "fade_in": 0.3, "color": {"contrast": 0.2}, "anim_in": {"kind": "fade", "duration": 0.3}, "crop": {"left": 0.1}}));
    terapkan(&mut e, Command::SetTransition { clip: b, kind: Some(TransitionKind::Dissolve), duration: Some(0.4) });
    terapkan(&mut e, Command::SetKeyframe { clip: k, prop: Prop::X, at: 1.0, value: 0.0, ease: Default::default(), bezier: None });
    terapkan(&mut e, Command::SetText { clip: j, set: TextPatch { glow: Some(Some([0, 255, 0])), ..Default::default() } });
    terapkan(&mut e, Command::AddAdjustment { start: 0.0, duration: 1.0, set: Default::default() });
    for kata in ["filter", "transisi", "efek", "fade", "warna", "animasi", "keyframe", "jenis huruf", "neon", "lapisan penyesuaian"] {
        assert!(ada(&e, kata), "{kata}: {:?}", capcut::ringkas(e.project()).1);
    }
    let (ya, _) = capcut::ringkas(e.project());
    assert!(ya.iter().any(|x| x.contains("3 klip")) && ya.iter().any(|x| x.contains("2 teks")), "{ya:?}");
    // Klip gabungan diurai; proyek CanCut sendiri tidak berubah.
    let g = terapkan(&mut e, Command::GroupClips { clips: vec![a, b] });
    assert!(g["clip"].is_u64());
    let awal = e.snapshot();
    let d = tiruan("gabungan", VERSI);
    let (_, j) = kirim(&d, &awal);
    assert_eq!(trek(&j, "video").iter().map(|t| t["segments"].as_array().unwrap().len()).sum::<usize>(), 3);
    assert_eq!(*e.project(), *awal);
}
#[test]
fn media_olahan_cancut_ikut_disalin() {
    // Rekaman dan suara buatan CanCut bisa dibersihkan dari cache, jadi proyek CapCut mendapat salinannya.
    let d = tiruan("salin", VERSI);
    let milik = dir("capcut").join("data-cancut");
    std::fs::create_dir_all(&milik).unwrap();
    let f = milik.join("suara buatan.wav");
    std::fs::copy(speech_wav(), &f).unwrap();
    let mut e = editor();
    let m = import(&mut e, &f);
    terapkan(&mut e, Command::AddClip { media: m, track: None, start: Some(0.0), src_in: None, src_out: None });
    let out = capcut::kirim(e.project(), &capcut::siap(&d).unwrap(), &[milik]).unwrap();
    let j = baca(out.join("draft_content.json"));
    let p = PathBuf::from(j["materials"]["audios"][0]["path"].as_str().unwrap());
    assert!(p.starts_with(&out) && p.is_file(), "{p:?}");
}
#[test]
fn paket_cadangan_lengkap() {
    let (e, _) = proyek();
    let tujuan = dir("capcut").join("paket");
    let _ = std::fs::remove_dir_all(&tujuan);
    let l = lib("capcut-paket");
    wait(&l, e.project());
    let pr = Progress::default();
    let out = capcut::paket(e.project(), &l, &tujuan, &pr).unwrap();
    let nama = |d: &str| { let mut v: Vec<String> = std::fs::read_dir(out.join(d)).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v };
    let k = nama("klip");
    assert_eq!(k.len(), 3, "{k:?}");
    // Urut menurut waktu, sudah dipotong dan sudah dipercepat.
    let lama = |f: &str| info(&out.join("klip").join(f))["format"]["duration"].as_str().unwrap().parse::<f64>().unwrap();
    assert!(k[0].starts_with("01") && (lama(&k[0]) - 2.0).abs() < 0.1 && (lama(&k[2]) - 2.0).abs() < 0.1, "{k:?}");
    assert!((info(&out.join("suara.wav"))["format"]["duration"].as_str().unwrap().parse::<f64>().unwrap() - 4.0).abs() < 0.1);
    let srt = std::fs::read_to_string(out.join("subtitle.srt")).unwrap();
    assert!(srt.contains("00:00:02,000 --> 00:00:03,000") && srt.contains("Apa kabar") && !srt.contains("Halo"));
    assert!(std::fs::read_to_string(out.join("judul.srt")).unwrap().contains("Halo"));
    assert!(std::fs::read_to_string(out.join("BACA SAYA.txt")).unwrap().contains("CapCut"));
    // Paket kedua tidak menimpa yang pertama, dan pembatalan tidak menyisakan folder.
    assert_ne!(capcut::paket(e.project(), &l, &tujuan, &pr).unwrap(), out);
    let n = std::fs::read_dir(&tujuan).unwrap().count();
    pr.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(capcut::paket(e.project(), &l, &tujuan, &pr).is_err());
    assert_eq!(std::fs::read_dir(&tujuan).unwrap().count(), n);
}
#[test]
fn hanya_di_versi_beta_dan_tidak_menyentuh_capcut_sungguhan() {
    assert!(capcut::versi_beta("0.5.4-beta2") && !capcut::versi_beta("0.5.4") && !capcut::versi_beta("0.5.0"));
    // Tanpa folder uji, versi pengembangan tidak punya tujuan sama sekali.
    unsafe { std::env::remove_var(capcut::UJI) };
    assert!(capcut::pangkal().is_none() && !capcut::boleh());
    unsafe { std::env::set_var(capcut::UJI, dir("capcut")) };
    assert!(capcut::pangkal() == Some(dir("capcut")) && capcut::boleh());
    unsafe { std::env::remove_var(capcut::UJI) };
}
