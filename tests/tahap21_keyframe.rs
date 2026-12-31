//! Kurva bebas untuk keyframe, dan proyek lama yang geraknya tidak boleh berubah.
mod common;
use cancut::commands::*;
use cancut::model::*;
use common::*;
use serde_json::{Value, json};

fn go(e: &mut Editor, j: Value) -> Value {
    e.apply(&serde_json::from_value(j).unwrap(), &NoServices).unwrap()
}
/// Rumus gerak dari versi 0.5.3, disalin apa adanya sebagai pembanding.
fn rumus_lama(nama: &str, k: f32) -> f32 {
    match nama {
        "linear" => k,
        "smooth" => k * k * (3.0 - 2.0 * k),
        "hold" => 0.0,
        "in" => k * k * k,
        "out" => 1.0 - (1.0 - k).powi(3),
        "cubic" if k < 0.5 => 4.0 * k * k * k,
        "cubic" => 1.0 - (2.0 - 2.0 * k).powi(3) / 2.0,
        "bounce" => {
            let q = |a: f32, b: f32| 7.5625 * (k - a) * (k - a) + b;
            match k * 2.75 {
                x if x < 1.0 => q(0.0, 0.0),
                x if x < 2.0 => q(1.5 / 2.75, 0.75),
                x if x < 2.5 => q(2.25 / 2.75, 0.9375),
                _ => q(2.625 / 2.75, 0.984375),
            }
        }
        "back" => 1.0 + 2.70158 * (k - 1.0).powi(3) + 1.70158 * (k - 1.0).powi(2),
        "elastic" if k <= 0.0 || k >= 1.0 => k,
        "elastic" => 2f32.powf(-10.0 * k) * ((k * 10.0 - 0.75) * std::f32::consts::TAU / 3.0).sin() + 1.0,
        n => panic!("{n}"),
    }
}
const LAMA: [&str; 9] = ["linear", "smooth", "hold", "in", "out", "cubic", "bounce", "back", "elastic"];

#[test]
fn proyek_lama_geraknya_sama_persis() {
    let mut e = editor();
    let g = import(&mut e, &color_clip("0x00FF00", 640, 360, 2.0));
    add(&mut e, g, 0.0, 0.0, 2.0);
    // Bentuk file versi lama: titik keyframe hanya punya t, v, dan ease (atau tanpa ease).
    let mut j = serde_json::to_value(e.project()).unwrap();
    let titik: Vec<Value> = LAMA.iter().enumerate().map(|(i, n)| json!({"t": ticks(i as f64 * 0.2), "v": if i % 2 == 0 { -0.7 } else { 0.9 }, "ease": n})).chain([json!({"t": ticks(1.8), "v": 0.25})]).collect();
    let lama: Vec<(Ticks, f32)> = titik.iter().map(|t| (t["t"].as_i64().unwrap(), t["v"].as_f64().unwrap() as f32)).collect();
    let klip = j["tracks"].as_array_mut().unwrap().iter_mut().flat_map(|t| t["clips"].as_array_mut().unwrap()).next().unwrap();
    klip["keys"] = json!({"x": titik.clone(), "opacity": titik});
    let p: Project = serde_json::from_value(j.clone()).unwrap();
    let c = p.clips().next().unwrap();
    assert!(c.keys[&Prop::X].iter().all(|k| k.bezier.is_none()));
    assert_eq!(c.keys[&Prop::X][9].ease, Ease::Smooth);
    let mut n = 0;
    for t in (0..ticks(2.0)).step_by(997) {
        let i = lama.iter().rposition(|k| k.0 <= t).unwrap();
        let benar = match lama.get(i + 1) {
            None => lama[i].1,
            _ if t == lama[i].0 && i == 0 => lama[0].1,
            Some(b) => {
                let k = (t - lama[i].0) as f32 / (b.0 - lama[i].0) as f32;
                lama[i].1 + (b.1 - lama[i].1) * rumus_lama(LAMA[i], k)
            }
        };
        // Sama sampai bit terakhir, termasuk opasitas yang melewati batas.
        assert_eq!(c.value(Prop::X, t).to_bits(), benar.to_bits(), "t={t}");
        assert_eq!(c.value(Prop::Opacity, t).to_bits(), benar.to_bits(), "t={t}");
        n += 1;
    }
    assert!(n > 200);
    // Disimpan lagi tanpa kolom baru, jadi versi lama tetap bisa membacanya.
    assert!(!serde_json::to_string(&p).unwrap().contains("bezier"));
}

#[test]
fn bentuk_kurva_bebas() {
    // Lurus, Halus, Pelan, dan Ancang-ancang bisa diganti kurva bebas tanpa mengubah geraknya.
    for e in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Back] {
        for i in 0..=200 {
            let k = i as f32 / 200.0;
            assert!((e.bezier().curve(k) - e.curve(k)).abs() < 1e-5, "{} {k}", e.label());
        }
    }
    // Waktu tidak pernah mundur, juga di pegangan paling ekstrem.
    for b in [[1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0]] {
        let v: Vec<f32> = (0..=500).map(|i| Bezier(b).curve(i as f32 / 500.0)).collect();
        assert_eq!((v[0], v[500]), (0.0, 1.0));
        assert!(v.windows(2).all(|w| w[1] >= w[0] - 1e-6), "{b:?}");
    }
    // Nilai pembanding dari kurva "ease" CSS, cubic-bezier(0.25, 0.1, 0.25, 1) di 0,5.
    assert!((Bezier([0.25, 0.1, 0.25, 1.0]).curve(0.5) - 0.802_403).abs() < 1e-4);
    assert!(Bezier([0.3, 1.8, 0.6, 1.0]).curve(0.4) > 1.0, "boleh melewati tujuan");
    let s = Bezier([f32::NAN, 9.0, -3.0, -9.0]).sanitized();
    assert_eq!(s.0, [0.5, 2.0, 0.0, -1.0]);
    assert!(Bezier([f32::INFINITY, f32::NAN, 0.2, 1.0]).curve(0.3).is_finite());
}

#[test]
fn perintah_potong_dan_batas_nilai() {
    let mut e = editor();
    let g = import(&mut e, &color_clip("0x00FF00", 640, 360, 2.0));
    let k = add(&mut e, g, 0.0, 0.0, 2.0);
    go(&mut e, json!({"cmd":"set_keyframe","clip":k,"prop":"x","at":0.0,"value":-0.3,"bezier":[0.8,0.0,0.9,0.4]}));
    go(&mut e, json!({"cmd":"set_keyframe","clip":k,"prop":"x","at":2.0,"value":0.3}));
    let nilai = |e: &Editor| -> Vec<f32> {
        (0..60).map(|i| {
            let t = ticks(i as f64 / 30.0);
            e.project().clips().find(|c| (c.start..c.end()).contains(&t)).unwrap().value(Prop::X, t)
        }).collect()
    };
    let utuh = nilai(&e);
    assert!(utuh[30] < -0.15, "pelan di awal: {}", utuh[30]);
    // Dipotong di tengah kurva: geraknya tetap.
    let kanan = go(&mut e, json!({"cmd":"split_clip","clip":k,"at":1.2}));
    assert!(!kanan.is_null());
    assert!(nilai(&e).iter().zip(&utuh).all(|(a, b)| (a - b).abs() < 1e-4));
    e.undo();
    // Gerak bernama menghapus kurva bebasnya.
    go(&mut e, json!({"cmd":"set_keyframe","clip":k,"prop":"x","at":0.0,"value":-0.3,"ease":"linear"}));
    assert_eq!(e.project().clip(k).unwrap().keys[&Prop::X][0].bezier, None);
    assert!((nilai(&e)[30]).abs() < 1e-5);
    // Opasitas dan skala tidak keluar dari rentangnya walau kurvanya melewati tujuan.
    for (p, a, b) in [("opacity", 0.0, 1.0), ("scale", 1.0, 0.05)] {
        go(&mut e, json!({"cmd":"set_keyframe","clip":k,"prop":p,"at":0.0,"value":a,"bezier":[0.2,2.0,0.5,2.0]}));
        go(&mut e, json!({"cmd":"set_keyframe","clip":k,"prop":p,"at":2.0,"value":b}));
    }
    let c = e.project().clip(k).unwrap();
    for i in 0..=60 {
        let t = ticks(i as f64 / 30.0);
        assert!((0.0..=1.0).contains(&c.value(Prop::Opacity, t)) && c.value(Prop::Scale, t) >= 0.01);
    }
    assert_eq!(c.key_times(), [0, ticks(2.0)]);
}
