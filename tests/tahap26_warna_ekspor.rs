//! Koreksi warna lanjutan: ekspor sama dengan pratinjau, tahan simpan-buka, dan bisa dipakai Agent AI.
mod common;
use cancut::agent::{Consent, describe_timeline};
use cancut::commands::*;
use cancut::export::*;
use cancut::model::*;
use cancut::export::Renderer;
use cancut::simpul;
use common::*;
use serde_json::{Value, json};
use std::path::PathBuf;

/// 32 petak warna polos, supaya kompresi video tidak mengaburkan perbandingan.
fn petak() -> PathBuf {
    let f = dir("media").join("petak-warna.png");
    let v = [16u8, 90, 165, 240];
    image::RgbImage::from_fn(640, 360, |x, y| {
        let (a, b) = ((x / 80) as usize, (y / 90) as usize);
        image::Rgb([v[a % 4], v[b], v[if a < 4 { 1 } else { 2 }]])
    })
    .save(&f)
    .unwrap();
    f
}
fn jalankan(e: &mut Editor, v: Value) -> anyhow::Result<Value> {
    let c = parse_agent_command(&v)?;
    e.apply(&c, &NoServices)
}
/// Roda, kurva, Soft Clip, node berurutan, dan node paralel, semuanya lewat perintah Agent.
fn rangkaian(e: &mut Editor, c: u64) {
    for v in [
        json!({"cmd":"set_color_grade","clip":c,"set":{"lift":[-0.03,0,0,0.05],"gain":[1.1,1.05,1,0.9],"contrast":1.15,"saturation":1.2}}),
        json!({"cmd":"edit_node","clip":c,"action":"add_serial","node":1}),
        json!({"cmd":"set_color_grade","clip":c,"node":2,"set":{"gamma":[0.05,0.04,0,-0.04],"curves":[[[0,0],[0.5,0.6],[1,1]],[],[],[]],"curve_mix":[0.7,1,1,1]}}),
        json!({"cmd":"edit_node","clip":c,"action":"add_parallel","node":2}),
        json!({"cmd":"set_color_grade","clip":c,"node":3,"set":{"offset":[0.04,0,-0.05],"soft_clip":{"low":0.06,"low_soft":0.3,"high":0.9,"high_soft":0.5}}}),
    ] {
        jalankan(e, v).unwrap();
    }
}

#[test]
fn ekspor_sama_dengan_pratinjau() {
    let mut e = editor();
    let m = import(&mut e, &petak());
    let c = add(&mut e, m, 0.0, 0.0, 1.0);
    let l = lib("warna-ekspor");
    wait(&l, e.project());
    let gambar = |e: &Editor| Renderer::new(e.project(), &l, 640, 360).unwrap().still(ticks(0.5)).unwrap();
    let polos = gambar(&e);
    rangkaian(&mut e, c);
    assert_eq!(simpul::semua(e.project().clip(c).unwrap().grade.as_ref().unwrap()).len(), 3);
    let pratinjau = gambar(&e);
    let path = dir("ekspor").join("warna-node.mp4");
    let _ = std::fs::remove_file(&path);
    let s = Settings { path: path.clone(), short: 360, fps: 30, codec: Codec::H264, video_kbps: 12000, audio_kbps: 128, engine: Some(Engine::Cpu) };
    run(e.project(), &l, &s, &Progress::default()).unwrap();
    let raw = dir("ekspor").join("warna-node.png");
    ff(&["-ss", "0.5", "-i", path.to_str().unwrap(), "-frames:v", "1", "-vf", "scale=in_color_matrix=bt709:in_range=tv:out_range=pc,format=rgba"], &raw);
    let hasil = image::open(&raw).unwrap().to_rgba8().into_raw();
    let (mut beda, mut geser) = (0, 0);
    for i in 0..32 {
        let (x, y) = (i % 8 * 80 + 40, i / 8 * 90 + 45);
        let (a, b, o) = (px(&pratinjau, 640, x, y), px(&hasil, 640, x, y), px(&polos, 640, x, y));
        for k in 0..3 {
            beda = beda.max((a[k] - b[k]).abs());
            geser = geser.max((a[k] - o[k]).abs());
        }
    }
    println!("selisih terbesar pratinjau dan ekspor {beda}/255, pergeseran oleh koreksi {geser}/255");
    assert!(beda <= 4, "ekspor berbeda dari pratinjau: {beda}");
    assert!(geser > 25, "koreksinya tidak terasa: {geser}");
}

#[test]
fn proyek_bernode_utuh_setelah_disimpan_dan_dibuka() {
    let mut e = editor();
    let m = import(&mut e, &petak());
    let c = add(&mut e, m, 0.0, 0.0, 1.0);
    rangkaian(&mut e, c);
    jalankan(&mut e, json!({"cmd":"edit_node","clip":c,"action":"rename","node":3,"name":"Kulit"})).unwrap();
    jalankan(&mut e, json!({"cmd":"edit_node","clip":c,"action":"off","node":2})).unwrap();
    let f = dir("proyek-node").join("proyek.json");
    cancut::store::write_atomic(&f, &serde_json::to_vec(e.project()).unwrap()).unwrap();
    let p = cancut::store::load_file(&f).unwrap();
    assert_eq!(p.clip(c).unwrap().grade, e.project().clip(c).unwrap().grade);
    let l = lib("proyek-node");
    wait(&l, &p);
    let g = |p: &Project| Renderer::new(p, &l, 320, 180).unwrap().still(ticks(0.5)).unwrap();
    assert!(g(&p) == g(e.project()), "gambarnya berubah setelah dibuka lagi");
}

#[test]
fn perintah_warna_agent_berbatas_dan_bisa_diurungkan() {
    let mut e = editor();
    let m = import(&mut e, &petak());
    let c = add(&mut e, m, 0.0, 0.0, 1.0);
    let awal = serde_json::to_string(e.project()).unwrap();
    // Angka berlebihan dijepit, yang tidak disebut tetap.
    jalankan(&mut e, json!({"cmd":"set_color_grade","clip":c,"set":{"gain":[99,1,1,1],"contrast":1.3}})).unwrap();
    jalankan(&mut e, json!({"cmd":"set_color_grade","clip":c,"set":{"lift":[-9,0,0,0]}})).unwrap();
    let u = e.project().clip(c).unwrap().grade.as_ref().unwrap().primaries;
    assert_eq!((u.gain[0], u.lift[0], u.contrast), (4.0, -1.0, 1.3));
    e.undo();
    e.undo();
    assert_eq!(serde_json::to_string(e.project()).unwrap(), awal);
    // Yang tidak masuk akal ditolak dan proyeknya tidak berubah.
    for v in [
        json!({"cmd":"set_color_grade","clip":c,"node":7,"set":{"contrast":1.1}}),
        json!({"cmd":"set_color_grade","clip":c,"set":{"kontras":1.1}}),
        json!({"cmd":"set_color_grade","clip":999,"set":{"contrast":1.1}}),
        json!({"cmd":"edit_node","clip":c,"action":"connect","node":1,"to":1}),
        json!({"cmd":"edit_node","clip":c,"action":"connect","node":1}),
        json!({"cmd":"edit_node","clip":c,"action":"add_serial","node":0}),
        json!({"cmd":"edit_node","clip":c,"action":"meledak"}),
    ] {
        assert!(jalankan(&mut e, v.clone()).is_err(), "harus ditolak: {v}");
        assert_eq!(serde_json::to_string(e.project()).unwrap(), awal, "{v}");
    }
    let mut n = 1;
    while jalankan(&mut e, json!({"cmd":"edit_node","clip":c,"action":"add_serial","node":1})).is_ok() {
        n += 1;
        assert!(n <= simpul::MAKS, "jumlah node tidak dibatasi");
    }
    assert_eq!(n, simpul::MAKS);
    for _ in 1..n {
        e.undo();
    }
    // Agent melihat isi koreksi dan nomor nodenya.
    rangkaian(&mut e, c);
    let j = describe_timeline(e.project(), Consent::default());
    let g = j["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap()).find(|x| x["grade"].is_object()).expect("grade tidak terlihat")["grade"].clone();
    println!("{g}");
    let node = |i: u64| g["nodes"].as_array().unwrap().iter().find(|x| x["node"] == i).unwrap().clone();
    assert_eq!(node(1)["set"]["primaries"]["contrast"], 1.15);
    assert!(node(3)["set"]["soft_clip"].is_array() && g["links"].is_array());
}

/// Tabel warna 33 titik dibandingkan dengan rumus aslinya. Batasnya hasil ukur 1 Januari 2027, supaya
/// ketelitiannya tidak turun diam-diam. Yang paling meleset adalah bagian hampir hitam.
#[test]
fn ketelitian_tabel_warna() {
    let f = dir("media").join("landai.png");
    image::RgbImage::from_fn(1024, 64, |x, _| image::Rgb([(x / 4) as u8; 3])).save(&f).unwrap();
    let mut e = editor();
    let m = import(&mut e, &f);
    let c = add(&mut e, m, 0.0, 0.0, 1.0);
    e.apply(&serde_json::from_value(json!({"cmd":"set_clip","clip":c,"set":{"scale":1.0}})).unwrap(), &NoServices).unwrap();
    let l = lib("warna-tabel");
    wait(&l, e.project());
    let polos = Renderer::new(e.project(), &l, 640, 360).unwrap().still(ticks(0.5)).unwrap();
    let mut gagal: Vec<String> = vec![];
    for (apa, set, batas) in [
        ("wajar", json!({"lift":[-0.05,0,0,0],"gamma":[0.1,0,0,0],"gain":[1.1,1,1,1],"contrast":1.1}), 3.0),
        ("kuat", json!({"lift":[-0.15,0,0,0],"gamma":[0.3,0,0,0],"gain":[1.4,1,1,1],"contrast":1.4}), 6.0),
        ("ekstrem", json!({"gamma":[1.0,0,0,0]}), 27.0),
    ] {
        e.apply(&parse_agent_command(&json!({"cmd":"set_clip","clip":c,"set":{"grade":null}})).unwrap(), &NoServices).unwrap();
        jalankan(&mut e, json!({"cmd":"set_color_grade","clip":c,"set":set})).unwrap();
        let g = e.project().clip(c).unwrap().grade.clone().unwrap();
        let a = Renderer::new(e.project(), &l, 640, 360).unwrap().still(ticks(0.5)).unwrap();
        let (mut worst, mut di, mut jumlah) = (0f32, 0, 0f32);
        for x in 4..636 {
            let v = px(&polos, 640, x, 180)[0];
            let benar = cancut::look::warnai(&g, [v as f32 / 255.0; 3])[0].clamp(0.0, 1.0) * 255.0;
            let b = (px(&a, 640, x, 180)[0] as f32 - benar).abs();
            jumlah += b;
            if b > worst {
                (worst, di) = (b, v);
            }
        }
        println!("{apa}: selisih terbesar {worst:.1}/255 pada terang {di}, rata-rata {:.2}", jumlah / 632.0);
        gagal.extend((worst > batas).then(|| format!("{apa}: {worst}")));
    }
    assert!(gagal.is_empty(), "{gagal:?}");
}

/// Pengukur, dijalankan dengan sengaja: menghitung ulang tabel lalu menggambar, tiap roda bergeser sedikit.
#[test]
#[ignore]
fn ukur_geser_roda_mesin() {
    let mut e = editor();
    let m = import(&mut e, &petak());
    let c = add(&mut e, m, 0.0, 0.0, 1.0);
    rangkaian(&mut e, c);
    let l = lib("warna-ukur");
    wait(&l, e.project());
    let g = e.project().clip(c).unwrap().grade.clone().unwrap();
    let mut tabel: Vec<f64> = (0..60)
        .map(|i| {
            let mut g = g.clone();
            g.primaries.gamma[1] = i as f32 / 300.0;
            let t = std::time::Instant::now();
            std::hint::black_box(cancut::look::bake(None, Some(&g), None));
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    tabel.sort_by(f64::total_cmp);
    println!("tabel warna 3 node: tengah {:.2} ms, 95% {:.2} ms, terlama {:.2} ms", tabel[30], tabel[57], tabel[59]);
}

/// Rangkaian yang tidak mungkin dibuat lewat CanCut, tetapi bisa ada di file yang rusak atau disunting.
fn rangkaian_buruk() -> [(&'static str, Value); 5] {
    let rantai = |n: u32| json!({"nodes": (2..=n).map(|i| json!({"id": i, "grade": {"primaries": {"offset": [0.01, 0.0, 0.0]}}})).collect::<Vec<_>>(), "links": (0..n).map(|i| (i, i + 1)).chain([(n, 255)]).collect::<Vec<_>>()});
    [
        ("melingkar", json!({"nodes": [{"id": 2}, {"id": 3}], "links": [[2, 3], [3, 2], [3, 255]]})),
        ("penggabung melingkar", json!({"nodes": [{"id": 2, "mixer": true}, {"id": 3}], "links": [[0, 1], [1, 2], [3, 2], [2, 3], [2, 255]]})),
        ("40 node", rantai(40)),
        ("40 penggabung", json!({"nodes": (2..=41).map(|i| json!({"id": i, "mixer": true})).collect::<Vec<_>>(), "links": (0..41).map(|i| (i, i + 1)).chain([(41, 255)]).collect::<Vec<_>>()})),
        ("penggabung tanpa cabang", json!({"nodes": [{"id": 2, "mixer": true}], "links": [[0, 1], [2, 255]]})),
    ]
}
/// Isi file proyek dengan koreksi `grade` di klip `c`, ditulis tanpa lewat perintah CanCut.
fn isi_file(e: &Editor, c: u64, grade: &Value) -> Vec<u8> {
    fn pasang(v: &mut Value, c: u64, grade: &Value) {
        match v {
            Value::Object(o) => {
                if o.get("id") == Some(&json!(c)) && o.contains_key("src_in") {
                    o.insert("grade".into(), grade.clone());
                }
                o.values_mut().for_each(|x| pasang(x, c, grade));
            }
            Value::Array(a) => a.iter_mut().for_each(|x| pasang(x, c, grade)),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(e.project()).unwrap();
    pasang(&mut v, c, grade);
    assert!(v.to_string().contains("\"graph\"") || grade["graph"].is_null(), "koreksinya tidak terpasang");
    serde_json::to_vec(&v).unwrap()
}

/// File melingkar, terlalu panjang, atau tanpa cabang: tetap terbuka dan bisa digambar, dari jalur mana pun.
#[test]
fn file_dengan_rangkaian_rusak_tetap_terbuka() {
    let mut e = editor();
    let m = import(&mut e, &petak());
    let c = add(&mut e, m, 0.0, 0.0, 1.0);
    let l = lib("rusak-warna");
    wait(&l, e.project());
    let d = dir("rusak-warna");
    let toko = cancut::store::Store::new(d.join("data")).unwrap();
    let cek = |apa: &str, p: Project| {
        let g = p.all_clips().into_iter().find(|x| x.id == c).unwrap().grade.clone().unwrap();
        assert_eq!(g, g.sanitized(), "{apa}: belum dirapikan");
        assert!(simpul::semua(&g).len() <= simpul::MAKS, "{apa}");
        Renderer::new(&p, &l, 160, 90).unwrap().still(ticks(0.5)).unwrap();
    };
    for (nama, graph) in rangkaian_buruk() {
        println!("  {nama}");
        let isi = isi_file(&e, c, &json!({"graph": graph}));
        // Impor file, "Buka versi sebelumnya", dan `cancut ekspor`.
        let f = d.join("proyek.json");
        std::fs::write(&f, &isi).unwrap();
        cek(nama, cancut::store::load_file(&f).unwrap());
        // Dibuka dari daftar dan pemulihan.
        let f = cancut::store::project_path(&d.join("data"), "rusak");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, &isi).unwrap();
        cek(nama, toko.load("rusak").unwrap());
        // Berkas utamanya tidak terbaca, jadi cadangannya yang dipakai.
        let h = f.parent().unwrap().join("rusak.history");
        std::fs::create_dir_all(&h).unwrap();
        std::fs::write(h.join("1.json"), &isi).unwrap();
        std::fs::write(&f, b"{").unwrap();
        cek(nama, toko.load("rusak").unwrap());
    }
}
/// Klip di dalam gabungan ikut dirapikan.
#[test]
fn rangkaian_rusak_di_dalam_gabungan() {
    let mut e = editor();
    let m = import(&mut e, &petak());
    let (a, b) = (add(&mut e, m, 0.0, 0.0, 1.0), add(&mut e, m, 1.0, 0.0, 1.0));
    e.apply(&serde_json::from_value(json!({"cmd": "group_clips", "clips": [a, b]})).unwrap(), &NoServices).unwrap();
    let l = lib("rusak-gabungan");
    wait(&l, e.project());
    let f = dir("rusak-gabungan").join("proyek.json");
    std::fs::write(&f, isi_file(&e, a, &json!({"graph": rangkaian_buruk()[0].1}))).unwrap();
    let p = cancut::store::load_file(&f).unwrap();
    let g = p.all_clips().into_iter().find(|x| x.id == a).unwrap().grade.clone().unwrap();
    assert_eq!(g, g.sanitized());
    Renderer::new(&p, &l, 160, 90).unwrap().still(ticks(0.5)).unwrap();
}
/// Penghitung warna aman sendiri, walau rangkaiannya belum pernah dirapikan.
#[test]
fn penghitung_warna_aman_tanpa_dirapikan() {
    for (nama, graph) in rangkaian_buruk() {
        let g: Grade = serde_json::from_value(json!({"primaries": {"contrast": 1.2}, "graph": graph})).unwrap();
        for v in [0.1, 0.5, 0.9] {
            assert_eq!(cancut::look::warnai(&g, [v; 3]), cancut::look::warnai(&g.sanitized(), [v; 3]), "{nama}");
        }
        let _ = simpul::hapus(&mut g.clone(), 2);
        for n in [0, 1, 2, 3, 255] {
            cancut::look::warnai(&simpul::potong(&g, n), [0.5; 3]);
        }
    }
}
/// Proyek yang sah tidak berubah satu huruf pun saat dibuka lalu disimpan lagi.
#[test]
fn proyek_sah_sama_persis_setelah_dibuka() {
    let mut e = editor();
    let m = import(&mut e, &petak());
    let c = add(&mut e, m, 0.0, 0.0, 1.0);
    let f = dir("sah-warna").join("proyek.json");
    let cek = |isi: Vec<u8>| {
        std::fs::write(&f, &isi).unwrap();
        let p = cancut::store::load_file(&f).unwrap();
        assert_eq!(String::from_utf8(serde_json::to_vec(&p).unwrap()).unwrap(), String::from_utf8(isi).unwrap());
    };
    cek(serde_json::to_vec(e.project()).unwrap());
    // Proyek 0.5.x dengan HSL, kurva, dan roda lama.
    let lama = json!({"hsl":[[0.2,0,0],[0,0,0],[0,0,0],[0,0,0],[0,0,0],[0,0,0],[0,0,0],[0,0,0]],"curves":[[[0.0,0.0],[0.4,0.55],[1.0,1.0]],[],[],[[0.0,0.1],[1.0,0.9]]],"wheels":[[0.3,-0.2,0.1],[0,0,0],[0.1,0.4,-0.2]]});
    jalankan(&mut e, json!({"cmd":"set_clip","clip":c,"set":{"grade":lama}})).unwrap();
    cek(serde_json::to_vec(e.project()).unwrap());
    rangkaian(&mut e, c);
    cek(serde_json::to_vec(e.project()).unwrap());
}

/// Merapikan dua kali sama dengan sekali, juga untuk nama yang terpotong tepat di spasi dan rangkaian acak.
#[test]
fn merapikan_dua_kali_sama_saja() {
    let g: Grade = serde_json::from_value(json!({"graph": {"first": {"name": "Koreksi kulit di bagian yang gelap"}, "links": [[0, 1], [1, 255]]}})).unwrap();
    let s = g.sanitized();
    assert_eq!(s, s.sanitized(), "nama node berubah lagi saat dibuka");
    let mut x = 88172645463325252u64;
    let mut acak = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n) as u32
    };
    for i in 0..3000 {
        let n = acak(30);
        let nodes: Vec<Value> = (0..n).map(|_| json!({"id": acak(34), "mixer": acak(3) == 0, "info": {"off": acak(5) == 0}, "grade": {"primaries": {"offset": [acak(9) as f32 * 0.01, 0.0, 0.0]}}})).collect();
        let links: Vec<_> = (0..acak(60)).map(|_| (acak(34), if acak(6) == 0 { 255 } else { acak(34) })).collect();
        let g: Grade = serde_json::from_value(json!({"graph": {"nodes": nodes, "links": links}})).unwrap();
        let s = g.sanitized();
        assert_eq!(s, s.sanitized(), "acak {i}");
        let (a, b) = (cancut::look::warnai(&g, [0.4; 3]), cancut::look::warnai(&s, [0.4; 3]));
        assert!(a == b && a.iter().all(|v| v.is_finite()), "acak {i}: {a:?} {b:?}");
    }
}
