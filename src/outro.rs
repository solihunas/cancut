//! Outro logo CanCut. Mati sampai pengguna menyalakannya sendiri di proyek itu.
//! Klipnya tidak pernah masuk ke proyek yang disunting: ditambahkan ke salinan yang diputar dan diekspor saja.
use crate::media::Library;
use crate::model::*;
use crate::style::{Anim, AnimKind};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Letak {
    Atas,
    #[default]
    Tengah,
    Bawah,
}
impl Letak {
    pub const ALL: [(Letak, &str); 3] = [(Letak::Atas, "Atas"), (Letak::Tengah, "Tengah"), (Letak::Bawah, "Bawah")];
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Outro {
    /// Lama tampil.
    pub lama: Ticks,
    pub letak: Letak,
    pub gerak: AnimKind,
}
impl Default for Outro {
    fn default() -> Self {
        Outro { lama: TPS * 5 / 2, letak: Letak::Tengah, gerak: AnimKind::ZoomIn }
    }
}
impl Outro {
    /// Lama terpendek dan terpanjang, dalam detik.
    pub const DETIK: (f32, f32) = (1.0, 5.0);
    pub const GERAK: [AnimKind; 5] = [AnimKind::ZoomIn, AnimKind::Fade, AnimKind::SlideUp, AnimKind::Bounce, AnimKind::Spin];
    pub fn sanitized(self) -> Outro {
        let gerak = if Self::GERAK.contains(&self.gerak) { self.gerak } else { AnimKind::ZoomIn };
        Outro { lama: self.lama.clamp(ticks(Self::DETIK.0 as f64), ticks(Self::DETIK.1 as f64)), gerak, ..self }
    }
}

const LOGO: &[u8] = include_bytes!("../assets/logo.png");
/// Warna latar logonya sendiri, supaya kotaknya menyatu.
const LATAR: [u8; 3] = [8, 16, 25];

/// Gambar bawaan sebagai media biasa. Filenya ditulis ulang bila hilang atau berubah.
fn gambar(p: &mut Project, dir: &Path, nama: &str, isi: &[u8], sisi: u32) -> Option<u64> {
    let f = dir.join(nama);
    if f.metadata().map_or(0, |m| m.len()) != isi.len() as u64 {
        crate::store::write_atomic(&f, isi).ok()?;
    }
    let id = p.new_id();
    p.media.push(Media { id, path: f.to_string_lossy().into_owned(), name: "Outro CanCut".into(), kind: MediaKind::Image, duration: 0, width: sisi, height: sisi, fps: 0.0, has_audio: false, hdr: false, size: isi.len() as u64, mtime: 0, credit: String::new() });
    Some(id)
}

/// Proyek seperti yang dilihat penonton, bila outronya menyala. `None` = proyeknya dipakai apa adanya.
pub fn tambah(p: &Project, lib: &Library) -> Option<Project> {
    let (o, awal) = (p.outro?.sanitized(), p.duration());
    if awal == 0 {
        return None;
    }
    let mut polos = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(16, 16, image::Rgb(LATAR)).write_to(&mut polos, image::ImageFormat::Png).ok()?;
    let mut q = p.clone();
    q.outro = None;
    let latar = gambar(&mut q, &lib.dir, "outro-latar.png", polos.get_ref(), 16)?;
    let logo = gambar(&mut q, &lib.dir, "outro-logo.png", LOGO, 256)?;
    let a = q.ratio.aspect() as f32;
    // Ukuran dihitung dari sisi terpendek, supaya sama enak dilihat di video tegak dan mendatar.
    let k = a.min(1.0);
    let geser = match o.letak {
        Letak::Atas => -0.25,
        Letak::Tengah => 0.0,
        Letak::Bawah => 0.25,
    };
    let keluar = (o.lama / 5).min(TPS * 2 / 5);
    let klip = |q: &mut Project, isi: Content| Clip::new(q.new_id(), isi, awal, 0, o.lama);
    let mut dasar = klip(&mut q, Content::Media(latar));
    dasar.transform.scale = a.max(1.0 / a) * 1.1;
    let mut tanda = klip(&mut q, Content::Media(logo));
    // Gambar persegi yang dipaskan ke kanvas sudah selebar sisi terpendeknya.
    (tanda.transform.scale, tanda.transform.y) = (0.28, geser - 0.06 * k);
    (tanda.anim_in, tanda.video_fade_out) = (Some(Anim { kind: o.gerak, duration: 0.5 }), keluar);
    let gaya = TextStyle { text: "Dibuat dengan CanCut".into(), size: 0.05 * k, shadow: false, outline: 0.0, color: [236, 240, 244], ..Default::default() };
    let mut tulisan = klip(&mut q, Content::Text(gaya));
    tulisan.transform.y = geser + 0.15 * k;
    (tulisan.anim_in, tulisan.video_fade_out) = (Some(Anim { kind: AnimKind::Fade, duration: 0.7 }), keluar);
    for (jenis, c) in [(TrackKind::Video, dasar), (TrackKind::Video, tanda), (TrackKind::Text, tulisan)] {
        let t = q.add_track(jenis);
        q.track_mut(t)?.clips.push(c);
    }
    Some(q)
}
