//! Scopes: histogram, waveform, dan vectorscope dari satu gambar RGBA. Murni hitungan, tanpa GPU dan tanpa layar.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Jenis {
    Histogram,
    Waveform,
    Vektor,
}
impl Jenis {
    pub const ALL: [(Jenis, &'static str, &'static str); 3] = [(Jenis::Histogram, "histogram", "Histogram"), (Jenis::Waveform, "waveform", "Waveform"), (Jenis::Vektor, "vectorscope", "Vectorscope")];
    /// Nama di pengaturan; kosong atau tidak dikenal = mati.
    pub fn dari(s: &str) -> Option<Jenis> {
        Jenis::ALL.iter().find(|j| j.1 == s).map(|j| j.0)
    }
}

/// Ukuran gambar grafiknya (lebar, tinggi).
pub fn ukuran(j: Jenis) -> (usize, usize) {
    match j {
        Jenis::Histogram | Jenis::Waveform => (256, 128),
        Jenis::Vektor => (160, 160),
    }
}

pub struct Hasil {
    pub jenis: Jenis,
    /// RGBA, `ukuran(jenis)`.
    pub gambar: Vec<u8>,
    /// Bagian titik yang mentok hitam dan mentok putih (0..1).
    pub mentok: (f32, f32),
}

/// Titik yang diperiksa paling banyak kira-kira segini, supaya tetap ringan di HP.
const TITIK: usize = 60_000;

/// Letak sebuah warna di vectorscope: Cb ke kanan dan Cr ke atas, masing-masing -0,5..0,5 (Rec.709).
pub fn krominan(r: f32, g: f32, b: f32) -> (f32, f32) {
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    ((b - y) / 1.8556, (r - y) / 1.5748)
}

/// `data` = piksel RGBA 8-bit, `stride` = byte per baris.
pub fn hitung(jenis: Jenis, data: &[u8], w: usize, h: usize, stride: usize) -> Hasil {
    let (gw, gh) = ukuran(jenis);
    let mut n = vec![[0u32; 3]; gw * gh.max(1)];
    let mut batang = vec![[0u32; 3]; 256];
    // Untuk vectorscope: jumlah warna aslinya, supaya titiknya berwarna sesuai gambar.
    let langkah = (((w * h) as f64 / TITIK as f64).sqrt().ceil() as usize).max(1);
    let (mut total, mut hitam, mut putih) = (0u32, 0u32, 0u32);
    for y in (langkah / 2..h).step_by(langkah) {
        let baris = &data[y * stride..y * stride + w * 4];
        for x in (langkah / 2..w).step_by(langkah) {
            let p = &baris[x * 4..x * 4 + 3];
            total += 1;
            hitam += (p.iter().all(|v| *v == 0)) as u32;
            putih += (p.iter().all(|v| *v == 255)) as u32;
            match jenis {
                Jenis::Histogram => (0..3).for_each(|c| batang[p[c] as usize][c] += 1),
                Jenis::Waveform => {
                    let kolom = x * gw / w;
                    for c in 0..3 {
                        n[(gh - 1 - p[c] as usize * (gh - 1) / 255) * gw + kolom][c] += 1;
                    }
                }
                Jenis::Vektor => {
                    let (u, v) = krominan(p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
                    let (px, py) = (((0.5 + u) * (gw - 1) as f32).round() as usize, ((0.5 - v) * (gh - 1) as f32).round() as usize);
                    let q = &mut n[py.min(gh - 1) * gw + px.min(gw - 1)];
                    (0..3).for_each(|c| q[c] += p[c] as u32 + 1);
                }
            }
        }
    }
    let mut gambar = vec![0u8; gw * gh * 4];
    match jenis {
        Jenis::Histogram => {
            // Ujung hitam dan putih sering menumpuk; tidak dipakai untuk menentukan tinggi grafik.
            let puncak = batang[1..255].iter().flatten().copied().max().unwrap_or(0).max(total / 200).max(1);
            for (x, b) in batang.iter().enumerate() {
                for c in 0..3 {
                    // Akar kuadrat: bagian yang jarang tetap terlihat.
                    let t = ((b[c] as f32 / puncak as f32).min(1.0).sqrt() * gh as f32).ceil() as usize;
                    for y in gh - t.min(gh)..gh {
                        gambar[(y * gw + x) * 4 + c] = 215;
                    }
                }
            }
        }
        Jenis::Waveform | Jenis::Vektor => {
            // Terangnya mengikuti kepadatan titik.
            let rata = if jenis == Jenis::Waveform { (total as f32 / gw as f32 / 24.0).max(0.5) } else { (total as f32 / 2500.0).max(1.0) };
            for (q, a) in n.iter().zip(gambar.chunks_exact_mut(4)) {
                if *q == [0; 3] {
                    continue;
                }
                if jenis == Jenis::Waveform {
                    (0..3).for_each(|c| a[c] = if q[c] == 0 { 0 } else { (70.0 + 185.0 * (1.0 - (-(q[c] as f32) / rata).exp())) as u8 });
                } else {
                    let besar = q.iter().copied().max().unwrap() as f32;
                    let k = 90.0 + 165.0 * (1.0 - (-besar / 255.0 / rata).exp());
                    (0..3).for_each(|c| a[c] = (k * (0.25 + 0.75 * q[c] as f32 / besar)) as u8);
                }
            }
        }
    }
    gambar.chunks_exact_mut(4).for_each(|a| a[3] = 255);
    let bagi = total.max(1) as f32;
    Hasil { jenis, gambar, mentok: (hitam as f32 / bagi, putih as f32 / bagi) }
}
