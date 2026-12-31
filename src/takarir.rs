//! Berkas takarir: baca dan tulis SRT, VTT, LRC, dan TXT berwaktu; cari teks; dan temukan kata pengisi.
use crate::commands::MIN_CLIP;
use crate::media::Pcm;
use crate::model::*;
use anyhow::{Result, bail};
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub type Line = (Ticks, Ticks, String);

/// Baca file teks apa pun: UTF-8, UTF-16, atau huruf Windows lama.
pub fn decode(b: &[u8]) -> String {
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    match b {
        [0xFF, 0xFE, r @ ..] => wide(r, u16::from_le_bytes),
        [0xFE, 0xFF, r @ ..] => wide(r, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        _ => String::from_utf8(b.to_vec()).unwrap_or_else(|_| b.iter().map(|c| *c as char).collect()),
    }
}

/// Satu jalur subtitle di dalam file video (MKV, MP4, WebM).
#[derive(Clone, PartialEq, Debug)]
pub struct Jalur {
    /// Urutan di antara jalur subtitle, mulai dari 0.
    pub ke: usize,
    bahasa: String,
    judul: String,
    /// Salah = subtitle berupa gambar (PGS, DVD), yang tidak bisa menjadi teks.
    pub teks: bool,
}
impl Jalur {
    pub fn label(&self) -> String {
        let b = match self.bahasa.as_str() {
            "ind" | "id" => "Indonesia",
            "eng" | "en" => "Inggris",
            "jpn" | "ja" => "Jepang",
            "kor" | "ko" => "Korea",
            "chi" | "zho" | "zh" => "Mandarin",
            "may" | "msa" | "ms" => "Melayu",
            "ara" | "ar" => "Arab",
            "" | "und" => "",
            b => b,
        };
        let v: Vec<&str> = [b, &self.judul].into_iter().filter(|s| !s.is_empty()).collect();
        format!("{}. {}", self.ke + 1, if v.is_empty() { "Subtitle".into() } else { v.join(" · ") })
    }
}
/// Jalur subtitle di dalam sebuah video. Kosong bila tidak ada.
pub fn dalam(video: &Path) -> Result<Vec<Jalur>> {
    let o = crate::media::tool("ffprobe")?.args(["-v", "error", "-select_streams", "s", "-show_streams", "-of", "json"]).arg(video).output()?;
    if !o.status.success() {
        bail!("Subtitle di video ini tidak bisa dibaca");
    }
    let j: serde_json::Value = serde_json::from_slice(&o.stdout)?;
    let isi = |s: &serde_json::Value, k: &str| s["tags"][k].as_str().unwrap_or("").trim().to_string();
    let gambar = ["hdmv_pgs_subtitle", "dvd_subtitle", "dvb_subtitle", "xsub"];
    Ok(j["streams"].as_array().into_iter().flatten().enumerate().map(|(ke, s)| Jalur { ke, bahasa: isi(s, "language").to_lowercase(), judul: isi(s, "title"), teks: !gambar.contains(&s["codec_name"].as_str().unwrap_or("")) }).collect())
}
/// Isi satu jalur subtitle teks. Seluruh video harus dibaca, jadi file besar perlu waktu.
pub fn ambil(video: &Path, ke: usize, batal: &AtomicBool) -> Result<Vec<Line>> {
    let mut c = crate::media::tool("ffmpeg")?;
    crate::media::background(&mut c).args(["-v", "error", "-i"]).arg(video).args(["-map", &format!("0:s:{ke}"), "-c:s", "srt", "-f", "srt", "-"]);
    let mut b = vec![];
    crate::media::run_stream(c, batal, |x| {
        b.extend_from_slice(x);
        Ok(())
    })?;
    if b.is_empty() {
        bail!("Subtitle ini kosong");
    }
    read(&decode(&b))
}
/// Pindahkan waktu subtitle video ke timeline, untuk klip-klip dari video itu. Yang terpotong tidak ikut.
pub fn ke_timeline(v: &[Line], clips: &[&Clip]) -> Vec<Line> {
    let mut o: Vec<Line> = vec![];
    for c in clips {
        for (s, e, t) in v {
            let mid = (s + e) / 2;
            if mid >= c.src_in && mid < c.src_out {
                let a = c.timeline_time((*s).max(c.src_in));
                o.push((a, c.timeline_time((*e).min(c.src_out)).max(a + MIN_CLIP), t.clone()));
            }
        }
    }
    o.sort_by_key(|x| x.0);
    o
}

/// Waktu di awal `s`: 1:02, 00:01:02,500, 01:02.50, atau 00:01:02:15 (frame). Mengembalikan sisa teksnya.
fn stamp(s: &str) -> Option<(f64, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit() && !matches!(c, ':' | '.' | ',' | ';')).unwrap_or(s.len());
    let t = s[..end].trim_end_matches([':', '.', ',', ';']);
    let rest = &s[t.len()..];
    let (whole, frac) = match t.rfind(['.', ',']) {
        Some(i) => (&t[..i], &t[i + 1..]),
        None => (t, ""),
    };
    let p: Vec<f64> = whole.split([':', ';']).map(|v| v.parse::<u32>().ok().map(f64::from)).collect::<Option<_>>()?;
    let sec = match p[..] {
        [m, s] => m * 60.0 + s,
        [h, m, s] => h * 3600.0 + m * 60.0 + s,
        // Empat angka: yang terakhir nomor frame.
        [h, m, s, f] => h * 3600.0 + m * 60.0 + s + f / 30.0,
        _ => return None,
    };
    let frac = if frac.is_empty() { 0.0 } else { frac.parse::<f64>().ok()? / 10f64.powi(frac.len() as i32) };
    Some((sec + frac, rest))
}
/// Baris yang dimulai dengan waktu: (mulai, selesai bila ditulis, teks sesudahnya).
fn cue(l: &str) -> Option<(f64, Option<f64>, &str)> {
    let l = l.trim();
    let open = l.trim_start_matches(['[', '(', '<']);
    let (a, r) = stamp(open)?;
    let r = r.trim_start();
    let two = ["-->", "->", "–", "—", "-", "~"].iter().find_map(|s| r.strip_prefix(s)).and_then(|r| stamp(r.trim_start_matches([' ', '[', '('])));
    let (b, r) = two.map_or((None, r), |(b, r)| (Some(b), r));
    let mut r = r.trim_start_matches([']', ')', '>', ' ', '\t']);
    // Pemisah sesudah waktu tunggal: "0:05 - Halo".
    if b.is_none() {
        r = r.trim_start_matches(['-', '–', '|', ':', ' ', '\t']);
    }
    Some((a, b, r))
}
/// Buang penanda gaya seperti <i> dan {\an8}.
fn plain(s: &str) -> String {
    let (mut o, mut deep) = (String::new(), 0);
    for c in s.chars() {
        match c {
            '<' | '{' => deep += 1,
            '>' | '}' if deep > 0 => deep -= 1,
            _ if deep == 0 => o.push(c),
            _ => {}
        }
    }
    o.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").trim().to_string()
}

/// Isi SRT, VTT, LRC, atau TXT yang tiap barisnya diawali waktu.
pub fn read(s: &str) -> Result<Vec<Line>> {
    let lines: Vec<&str> = s.lines().map(str::trim_end).collect();
    let mut v: Vec<(f64, Option<f64>, String)> = vec![];
    // Dalam SRT dan VTT, baris kosong menutup sebuah takarir.
    let mut open = false;
    let arrows = lines.iter().any(|l| l.contains("-->"));
    for (i, l) in lines.iter().enumerate() {
        if arrows && !l.contains("-->") {
            let number = l.trim().parse::<u32>().is_ok() && lines.get(i + 1).is_some_and(|n| n.contains("-->"));
            if l.trim().is_empty() {
                open = false;
            } else if open && !number {
                add(&mut v.last_mut().unwrap().2, l);
            }
            continue;
        }
        if let Some((a, b, r)) = cue(l) {
            // Pengaturan posisi VTT di belakang waktu bukan bagian dari teks.
            v.push((a, b, if arrows { String::new() } else { plain(r) }));
            open = true;
        } else if open {
            add(&mut v.last_mut().unwrap().2, l);
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let next: Vec<Option<f64>> = (0..v.len()).map(|i| v[i + 1..].iter().map(|n| n.0).find(|t| *t > v[i].0)).collect();
    let out: Vec<Line> = v
        .into_iter()
        .zip(next)
        .filter(|(x, _)| !x.2.trim().is_empty())
        .map(|((a, b, t), n)| {
            // Tanpa waktu selesai: sampai baris berikutnya, paling lama enam detik.
            let end = b.filter(|b| *b > a).unwrap_or_else(|| n.unwrap_or(a + 3.0).min(a + 6.0));
            (ticks(a), ticks(end), t.trim().to_string())
        })
        .collect();
    if out.is_empty() {
        bail!("Tidak ada baris berwaktu di file ini. Contoh isi TXT: 00:05 Halo semuanya");
    }
    Ok(out)
}
fn add(t: &mut String, l: &str) {
    let l = plain(l);
    if !l.is_empty() {
        if !t.is_empty() {
            t.push('\n');
        }
        t.push_str(&l);
    }
}

/// Semua subtitle proyek menurut waktu.
fn list(p: &Project) -> Vec<&Clip> {
    let mut v: Vec<&Clip> = p.clips().filter(|c| c.text().is_some_and(|t| t.subtitle)).collect();
    v.sort_by_key(|c| c.start);
    v
}
pub fn count(p: &Project) -> usize {
    list(p).len()
}
pub fn srt(p: &Project) -> String {
    let f = |t: Ticks| {
        let ms = t * 1000 / TPS;
        format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
    };
    list(p).iter().enumerate().map(|(i, c)| format!("{}\r\n{} --> {}\r\n{}\r\n\r\n", i + 1, f(c.start), f(c.end()), c.text().unwrap().text)).collect()
}
/// TXT berwaktu: satu baris per subtitle.
pub fn txt(p: &Project) -> String {
    list(p)
        .iter()
        .map(|c| {
            let s = c.start / TPS;
            format!("[{:02}:{:02}:{:02}] {}\r\n", s / 3600, s / 60 % 60, s % 60, c.text().unwrap().text.replace('\n', " "))
        })
        .collect()
}
/// Simpan takarir saja; akhiran file menentukan bentuknya.
pub fn save(p: &Project, f: &Path) -> Result<()> {
    if count(p) == 0 {
        bail!("Belum ada subtitle di proyek ini");
    }
    let s = if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) { txt(p) } else { srt(p) };
    crate::store::write_atomic(f, s.as_bytes())
}

// ---------- Pencarian ----------

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}
/// Jarak salah ketik, berhenti menghitung di atas `most`.
fn typo(a: &str, b: &str, most: usize) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > most {
        return false;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() {
        let mut last = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let v = (last + (a[i] != b[j]) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            last = row[j + 1];
            row[j + 1] = v;
        }
    }
    row[b.len()] <= most
}
/// Seberapa cocok kalimat `text` dengan yang dicari, 0..1. Salah ketik kecil dan awalan kata tetap ketemu.
pub fn score(text: &str, query: &str) -> f32 {
    let (t, q) = (words(text), words(query));
    if q.is_empty() || t.is_empty() {
        return 0.0;
    }
    let whole = t.join(" ").contains(&q.join(" "));
    let sum: f32 = q
        .iter()
        .map(|w| {
            let n = w.chars().count();
            t.iter()
                .map(|x| {
                    if x == w {
                        1.0
                    } else if n >= 3 && x.starts_with(w.as_str()) {
                        0.9
                    } else if n >= 4 && x.contains(w.as_str()) {
                        0.75
                    } else if n >= 4 && typo(x, w, if n >= 8 { 2 } else { 1 }) {
                        0.65
                    } else {
                        0.0
                    }
                })
                .fold(0.0, f32::max)
        })
        .sum::<f32>()
        / q.len() as f32;
    if whole { sum.max(0.95) } else { sum * 0.95 }
}

// ---------- Kata pengisi ----------

/// Benar bila kata ini hanya bunyi pengisi: eee, em, hmm, uh, um, anu, dan sejenisnya.
pub fn filler(w: &str) -> bool {
    let w: String = w.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect();
    if matches!(w.as_str(), "anu" | "er" | "erm" | "euh" | "eh" | "ehm" | "em" | "ah" | "uh" | "um" | "uhm" | "hm" | "mm" | "mh" | "äh" | "ähm" | "öh" | "えー" | "えっと" | "あの" | "음" | "어" | "嗯" | "呃") {
        return true;
    }
    // Yang dipanjangkan: eeee, ummm, hmmmm, aaah.
    let mut short = String::new();
    for c in w.chars() {
        if !short.ends_with(c) {
            short.push(c);
        }
    }
    w.chars().count() >= 2 && short.len() < w.len() && matches!(short.as_str(), "e" | "em" | "eh" | "ehm" | "um" | "uh" | "uhm" | "hm" | "ah" | "m" | "er" | "erm")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub from: Ticks,
    pub to: Ticks,
    pub label: String,
    /// Jeda kosong, bukan kata.
    pub pause: bool,
}
/// Titik paling pelan di sekitar `t`, supaya potongannya tidak terdengar.
fn quiet(p: Option<&Pcm>, t: Ticks, lo: Ticks, hi: Ticks) -> Ticks {
    let Some(p) = p else { return t };
    let step = TPS / 100;
    (-8..=8)
        .map(|k| t + k * step)
        .filter(|x| (lo..=hi).contains(x))
        .min_by(|a, b| {
            let e = |t: Ticks| (0..480).map(|i| p.get(t / TICKS_PER_SAMPLE + i - 240)).map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>();
            e(*a).total_cmp(&e(*b))
        })
        .unwrap_or(t)
}
/// Kata pengisi dan jeda kosong lebih dari `gap` detik di antara kata-kata.
pub fn clutter(w: &[Line], pcm: Option<&Pcm>, range: (Ticks, Ticks), gap: f64) -> Vec<Cut> {
    let mut v = vec![];
    let w: Vec<&Line> = w.iter().filter(|w| w.1 > range.0 && w.0 < range.1).collect();
    for (i, x) in w.iter().enumerate() {
        let before = if i > 0 { w[i - 1].1 } else { range.0 };
        let after = w.get(i + 1).map_or(range.1, |n| n.0);
        if filler(&x.2) {
            let (a, b) = (quiet(pcm, x.0, before.min(x.0), x.1), quiet(pcm, x.1, x.0, after.max(x.1)));
            if b - a > TPS / 20 {
                v.push(Cut { from: a.max(range.0), to: b.min(range.1), label: x.2.trim().to_string(), pause: false });
            }
        }
        // Sisakan sedikit jeda supaya bicaranya tetap wajar.
        let keep = TPS * 12 / 100;
        if i + 1 < w.len() && after - x.1 > ticks(gap) {
            v.push(Cut { from: x.1 + keep, to: after - keep, label: format!("Jeda {:.1} detik", secs(after - x.1)), pause: true });
        }
    }
    v
}
