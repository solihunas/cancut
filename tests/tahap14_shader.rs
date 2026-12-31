//! Shader yang dipecah: gambarnya harus sama dengan shader utuh, dan saat dibuka hanya yang dasar yang disusun.
mod common;
use cancut::compositor::Compositor;
use cancut::export::{Renderer, ensure_effects};
use cancut::commands::*;
use cancut::figure::{Beauty, Body, Figure, Paint, Push};
use cancut::model::*;
use cancut::susun::{self, Perlu};
use common::*;
use eframe::wgpu;
use std::sync::Arc;

const W: u32 = 320;
const H: u32 = 180;

/// Setiap fitur yang punya kode sendiri di shader, satu per satu dan digabung.
fn adegan() -> Vec<(String, Project, f64)> {
    let mut e = editor();
    let muka = import(&mut e, &face_png());
    let video = import(&mut e, &sync_clip(640, 360, 30, 6));
    let a = add(&mut e, muka, 0.0, 0.0, 2.0);
    let dasar = Project::clone(e.project());
    let mut v: Vec<(String, Project, f64)> = vec![];
    let mut tambah = |n: &str, f: &dyn Fn(&mut Clip)| {
        let mut p = dasar.clone();
        f(p.clip_mut(a).unwrap());
        v.push((n.into(), p, 1.03));
    };
    tambah("polos", &|_| {});
    tambah("letak", &|c| {
        (c.transform.scale, c.transform.rotation, c.transform.x, c.transform.opacity) = (0.7, 17.0, 0.1, 0.6);
        (c.transform.flip_h, c.transform.flip_v) = (true, true);
        c.crop = Crop { left: 0.1, top: 0.2, right: 0.05, bottom: 0.1 };
    });
    type Warna = (&'static str, fn(&mut ColorAdj));
    let warna: [Warna; 17] = [
        ("exposure", |c| c.exposure = 0.4),
        ("contrast", |c| c.contrast = -0.4),
        ("saturation", |c| c.saturation = 0.5),
        ("temperature", |c| c.temperature = 0.5),
        ("tint", |c| c.tint = 0.5),
        ("highlights", |c| c.highlights = 0.6),
        ("shadows", |c| c.shadows = 0.6),
        ("vignette", |c| c.vignette = 0.6),
        ("sharpen", |c| c.sharpen = 0.6),
        ("brightness", |c| c.brightness = 0.4),
        ("brilliance", |c| c.brilliance = 0.5),
        ("hue", |c| c.hue = 0.3),
        ("fade", |c| c.fade = 0.5),
        ("grain", |c| c.grain = 0.5),
        ("hdr", |c| c.hdr = 0.6),
        ("gelap", |c| c.highlights = -0.6),
        ("terang tepi", |c| c.vignette = -0.6),
    ];
    for (n, f) in warna {
        tambah(&format!("warna {n}"), &|c| f(&mut c.color));
    }
    tambah("filter", &|c| c.filter = Some(Filter { name: cancut::look::FILTERS[0].id.into(), amount: 0.8 }));
    tambah("cahaya", &|c| c.relight = Some(Relight { amount: 0.8, dim: 0.4, ..Default::default() }));
    tambah("bintik", &|c| c.denoise_video = 0.6);
    tambah("kulit", &|c| (c.skin, c.skin_bright, c.skin_tone) = (0.7, 0.4, 0.3));
    tambah("layar hijau", &|c| c.chroma = Some(Chroma::default()));
    tambah("hapus latar", &|c| c.remove_bg = true);
    tambah("buram latar", &|c| c.bg_blur = 0.6);
    tambah("garis tepi orang", &|c| (c.remove_bg, c.cutout) = (true, Some(Outline { color: [255, 0, 0], width: 0.02 })));
    for shape in [MaskShape::Ellipse, MaskShape::Rectangle, MaskShape::Linear, MaskShape::Mirror, MaskShape::Heart, MaskShape::Star] {
        tambah(&format!("masker {shape:?}"), &|c| c.mask = Some(Mask { shape, ..Default::default() }));
    }
    for k in FxKind::ALL {
        tambah(&format!("efek {k:?}"), &|c| c.fx = vec![Fx { kind: *k, amount: 0.7, speed: 1.0 }]);
    }
    type Wajah = (&'static str, fn(&mut Beauty));
    let wajah: [Wajah; 7] = [
        ("tirus", |b| b.slim = 0.8),
        ("halus", |b| b.smooth = 0.8),
        ("noda", |b| b.blemish = 0.8),
        ("mata", |b| b.dark = 0.8),
        ("gigi", |b| b.teeth = 0.8),
        ("sensor", |b| b.hide = 0.8),
        ("mosaik", |b| (b.hide, b.mosaic) = (0.8, true)),
    ];
    for (n, f) in wajah {
        let mut b = Beauty::default();
        f(&mut b);
        tambah(&format!("wajah {n}"), &|c| c.figure.faces = vec![b.clone()]);
    }
    tambah("otot", &|c| c.figure.body = Body { muscle: 0.9, ..Default::default() });
    tambah("dorong", &|c| c.figure.pushes = vec![Push { x: 0.4, y: 0.45, dx: 0.05, r: 0.15, ..Default::default() }]);
    for (n, isi) in [("pertahankan", 1i8), ("hapus", -1)] {
        let (w, h) = cancut::figure::grid(1280, 720);
        let mut k = Paint::default();
        k.set_cells(w, h, &(0..w * h).map(|i| if i % w < w / 2 { isi } else { 0 }).collect::<Vec<_>>());
        tambah(&format!("kuas {n}"), &|c| c.figure = Figure { paint: Some(k.clone()), ..Default::default() });
    }
    tambah("buram gerak", &|c| {
        c.motion_blur = 0.8;
        c.keys.insert(Prop::X, vec![Key { t: 0, v: -0.4, ease: Default::default(), bezier: None }, Key { t: ticks(2.0), v: 0.4, ease: Default::default(), bezier: None }]);
    });
    tambah("latar kecil", &|c| c.transform.scale = 0.5);
    {
        let (n, mut p, t) = v.pop().unwrap();
        (p.ratio, p.background_blur) = (Ratio::Tall, 0.7);
        v.push((n, p, t));
    }
    let mut tambah = |n: &str, f: &dyn Fn(&mut Clip)| {
        let mut p = dasar.clone();
        f(p.clip_mut(a).unwrap());
        v.push((n.into(), p, 1.03));
    };
    tambah("gabungan", &|c| {
        (c.color.exposure, c.color.grain, c.skin) = (0.2, 0.3, 0.5);
        c.mask = Some(Mask { shape: MaskShape::Heart, ..Default::default() });
        c.fx = vec![Fx { kind: FxKind::Blur, amount: 0.4, speed: 1.0 }, Fx { kind: FxKind::Swirl, amount: 0.5, speed: 1.0 }, Fx { kind: FxKind::Grain, amount: 0.5, speed: 1.0 }];
    });
    // Video memakai jalur warna lain (NV12), lapisan kedua memakai mode campuran.
    let b = add(&mut e, video, 2.0, 0.0, 2.0);
    let dua = Project::clone(e.project());
    v.push(("video".into(), dua.clone(), 3.0));
    let mut p = dua.clone();
    p.clip_mut(b).unwrap().color.contrast = 0.4;
    v.push(("video warna".into(), p, 3.0));
    for &k in TransitionKind::ALL {
        let mut p = dua.clone();
        p.clip_mut(b).unwrap().transition = Some(Transition { kind: k, duration: ticks(0.8) });
        v.push((format!("transisi {k:?} awal"), p.clone(), 2.1));
        v.push((format!("transisi {k:?}"), p, 2.45));
    }
    // Lapisan di atas video: tiap mode campuran, lapisan penyesuaian, dan teks yang diburamkan.
    let mut go = |j: serde_json::Value| e.apply(&serde_json::from_value(j).unwrap(), &NoServices).unwrap();
    go(serde_json::json!({"cmd":"add_text","text":"Judul CanCut","start":2.0,"duration":2.0,"style":{"size":0.2,"bold":true}}));
    let teks = Project::clone(e.project());
    let id = teks.clips().find(|c| matches!(c.content, Content::Text(_))).unwrap().id;
    v.push(("teks".into(), teks.clone(), 3.0));
    for k in [FxKind::Blur, FxKind::Glow, FxKind::Shatter] {
        let mut p = teks.clone();
        p.clip_mut(id).unwrap().fx = vec![Fx { kind: k, amount: 0.5, speed: 1.0 }];
        v.push((format!("teks {k:?}"), p, 3.0));
    }
    for &blend in Blend::ALL {
        let mut p = teks.clone();
        p.clip_mut(id).unwrap().blend = blend;
        v.push((format!("campuran {blend:?}"), p, 3.0));
    }
    let mut go = |j: serde_json::Value| e.apply(&serde_json::from_value(j).unwrap(), &NoServices).unwrap();
    go(serde_json::json!({"cmd":"add_adjustment","start":0,"duration":4,"set":{"color":{"contrast":0.4},"fx":[{"kind":"blur","amount":0.3}]}}));
    v.push(("penyesuaian".into(), Project::clone(e.project()), 3.0));
    v
}

/// GPU untuk tes. `UJI_GPU` = vulkan, dx12, atau gl; kosong = pilihan ekspor.
fn gpu() -> Compositor {
    let mut c = match std::env::var("UJI_GPU").as_deref() {
        Ok("vulkan") => gpu_di(wgpu::Backends::VULKAN),
        Ok("dx12") => gpu_di(wgpu::Backends::DX12),
        Ok("gl") => gpu_di(wgpu::Backends::GL),
        _ => Compositor::headless().unwrap(),
    };
    c.rapuh = std::env::var_os("UJI_RINCI").is_some();
    c
}
fn gpu_di(b: wgpu::Backends) -> Compositor {
    let i = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: b, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let a = pollster::block_on(i.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).unwrap();
    println!("  {:?}", a.get_info().name);
    let (d, q) = pollster::block_on(a.request_device(&wgpu::DeviceDescriptor { required_limits: a.limits(), ..Default::default() })).unwrap();
    let mut c = Compositor::new(d, q);
    c.wait = true;
    c
}
fn gambar(l: &Arc<cancut::media::Library>, comp: &mut Option<Compositor>, p: &Project, t: f64) -> Vec<u8> {
    ensure_effects(p, l, &Default::default()).unwrap();
    let mut r = Renderer::with(p, l, W, H, comp.take().unwrap());
    let i = r.still(ticks(t)).unwrap();
    *comp = Some(r.comp);
    i
}

/// Bukan tes: menyimpan gambar semua adegan ke `CANCUT_ACUAN`, untuk dibandingkan dengan versi lain.
#[test]
#[ignore]
fn simpan_acuan() {
    let Some(d) = std::env::var_os("CANCUT_ACUAN").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&d).unwrap();
    let l = lib("shader");
    let mut k = Some(gpu());
    let v = adegan();
    for (n, p, t) in &v {
        std::fs::write(d.join(format!("{}.rgba", n.replace(' ', "_"))), gambar(&l, &mut k, p, *t)).unwrap();
    }
    println!("  {} adegan", v.len());
    // Satu proyek panjang untuk membandingkan hasil ekspor: `cancut ekspor semua.json hasil.mp4 --mesin cpu`.
    let ambil = |n: &str| v.iter().find(|a| a.0 == n).unwrap().1.clone();
    let mut p = ambil("polos");
    let asal = p.clips().next().unwrap().clone();
    let trek = p.tracks.iter().position(|t| t.clips.iter().any(|c| c.id == asal.id)).unwrap();
    p.tracks[trek].clips.clear();
    for (i, (_, q, _)) in v.iter().filter(|a| a.1.clips().count() == 1 && a.1.ratio == p.ratio).enumerate() {
        let mut c = q.clips().next().unwrap().clone();
        (c.id, c.start, c.src_in, c.src_out) = (9000 + i as u64, ticks(i as f64 * 0.2), 0, ticks(0.2));
        c.transition = None;
        p.tracks[trek].clips.push(c);
    }
    std::fs::write(d.join("semua.json"), serde_json::to_vec(&p).unwrap()).unwrap();
}

/// Gambar tiap adegan dengan shader yang dipecah sekecil mungkin dan dengan satu shader utuh, lalu bandingkan.
fn bandingkan(pecah: Compositor, utuh: Compositor, ambil: impl Fn(usize) -> bool, folder: &str) {
    bandingkan_dengan(Perlu::LENGKAP, pecah, utuh, ambil, folder);
}
/// Seperti `bandingkan`. Adegan yang tidak tercakup shader `besar` tidak ikut dibandingkan.
fn bandingkan_dengan(besar: Perlu, mut pecah: Compositor, mut utuh: Compositor, ambil: impl Fn(usize) -> bool, folder: &str) {
    pecah.rapuh = true;
    assert!(utuh.warm(besar).wait().is_some(), "shader pembandingnya ditolak driver");
    let mut lewat = 0;
    let (l, mut pecah, mut utuh) = (lib(folder), Some(pecah), Some(utuh));
    let (mut n, mut beda, mut kosong) = (0, vec![], 0);
    for (_, (nama, p, t)) in adegan().into_iter().enumerate().filter(|a| ambil(a.0)) {
        let a = gambar(&l, &mut pecah, &p, t);
        // Penyesuaian warna yang tidak terlihat: klip polos pun digambar shader utuh.
        let mut q = p.clone();
        for c in q.tracks.iter_mut().flat_map(|t| &mut t.clips) {
            c.color.exposure += 1e-9;
        }
        let sebelum = utuh.as_ref().unwrap().tersusun();
        let b = gambar(&l, &mut utuh, &q, t);
        if utuh.as_ref().unwrap().tersusun() > sebelum {
            // Digambar shader pecah juga, jadi bukan pembanding.
            lewat += 1;
            continue;
        }
        let (most, many) = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).filter(|d| *d > 0).fold((0, 0), |(m, n), d| (m.max(d), n + 1));
        // Pembulatan pecahan boleh meleset satu tingkat di sedikit titik.
        if most > 1 || many > a.len() / 200 {
            beda.push(format!("{nama}: paling besar {most}, {many} nilai"));
        }
        kosong += a.chunks_exact(4).all(|p| p[..3] == a[..3]) as u32;
        n += 1;
    }
    println!("  {n} adegan, {kosong} satu warna, {lewat} tidak tercakup");
    assert!(besar != Perlu::LENGKAP || lewat == 0, "ada adegan yang tidak digambar shader utuh");
    assert!(n > 25 && kosong < n / 10, "adegannya tidak menguji apa pun");
    assert!(beda.is_empty(), "{beda:#?}");
}
#[test]
fn gambar_pecah_sama_dengan_utuh_1() {
    bandingkan(Compositor::headless().unwrap(), Compositor::headless().unwrap(), |i| i % 2 == 0, "shader-1");
}
#[test]
fn gambar_pecah_sama_dengan_utuh_2() {
    bandingkan(Compositor::headless().unwrap(), Compositor::headless().unwrap(), |i| i % 2 == 1, "shader-2");
}
#[test]
fn gambar_pecah_sama_dengan_utuh_opengl() {
    bandingkan(gpu_di(wgpu::Backends::GL), gpu_di(wgpu::Backends::GL), |i| i % 6 == 0, "shader-gl");
}
/// Pustaka efek utuh ditolak compiler DirectX 12 ("no storage type for block output"), jadi pembandingnya shader besar
/// tanpa pustaka itu. Efek dari pustaka itu hanya diperiksa ada gambarnya.
#[test]
#[cfg(windows)]
fn gambar_pecah_sama_dengan_utuh_dx12() {
    bandingkan_dengan(Perlu::RINGAN, gpu_di(wgpu::Backends::DX12), gpu_di(wgpu::Backends::DX12), |i| i % 4 == 0, "shader-dx12");
}

/// Saat dibuka hanya shader dasar yang disusun, dan ukurannya jauh lebih kecil.
#[test]
fn saat_dibuka_hanya_shader_dasar() {
    let kode = |p| susun::rakit(p).lines().filter(|l| !l.trim_start().starts_with("//") && !l.trim().is_empty()).count();
    let (dasar, ringan, lengkap) = (kode(Perlu::DASAR), kode(Perlu::RINGAN), kode(Perlu::LENGKAP));
    println!("  baris: dasar {dasar}, ringan {ringan}, lengkap {lengkap}");
    assert!(dasar * 4 < ringan && ringan < lengkap, "{dasar} {ringan} {lengkap}");
    let c = Compositor::headless().unwrap();
    assert!(c.ready());
    // Setiap gabungan bagian harus tetap shader yang sah.
    for grup in 0..64u8 {
        let mut p = Perlu { grup, jenis: 0 };
        if grup & susun::EFEK != 0 && grup & susun::FX == 0 || grup & susun::USAP != 0 && grup & susun::BENTUK == 0 {
            continue;
        }
        if grup & susun::FX != 0 {
            p.efek(1);
        }
        if grup & susun::EFEK != 0 {
            p.efek(115);
        }
        let _sah = c.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(susun::rakit(p).into()) });
    }
}

/// Pustaka efek utuh terlalu lama disusun DirectX 12, jadi di sana shader disusun persis sebesar kebutuhan.
/// Itu bukan karena drivernya rapuh: contoh efek di panel kiri tetap tampil, bergantian satu per satu.
#[test]
#[cfg(windows)]
fn dx12_menyusun_persis_tanpa_mode_hemat() {
    let (l, v) = (lib("shader-dx12"), adegan());
    let ambil = |n: &str| v.iter().find(|a| a.0 == n).unwrap();
    let mut c = gpu_di(wgpu::Backends::DX12);
    assert!(c.rinci() && !c.rawan(), "DX12 belum menyusun persis, atau dianggap rapuh");
    let mut k = Some(gpu_di(wgpu::Backends::DX12));
    let mulai = std::time::Instant::now();
    let (_, p, t) = ambil("efek VBlur");
    let persis = gambar(&l, &mut k, p, *t);
    println!("  VBlur siap dalam {:?}", mulai.elapsed());
    assert!(persis != gambar(&l, &mut k, &ambil("polos").1, *t));

    // Kartu: yang kedua menunggu yang pertama, tetapi efek yang dipakai pengguna tidak ikut antre.
    let item = |n: &str| {
        let (_, p, t) = ambil(n);
        cancut::scene::evaluate(p, ticks(*t), None).into_iter().map(|l| cancut::compositor::Item { layer: l, tex: cancut::compositor::Tex::Backdrop, matte: None, lut: None, maps: None }).collect::<Vec<_>>()
    };
    c.wait = false;
    let t = c.target(64, 64);
    let sedang = |c: &Compositor| c.antrean();
    c.kartu = true;
    for n in ["efek Swirl", "efek Shatter", "efek Grain"] {
        c.render_small(&item(n), [0; 3], &t);
        assert!(c.pending);
    }
    assert_eq!(sedang(&c), 1, "kartu harus bergantian");
    c.kartu = false;
    c.render_small(&item("efek VBlur"), [0; 3], &t);
    assert_eq!(sedang(&c), 2, "efek yang dipakai ikut mengantre di belakang kartu");
}
