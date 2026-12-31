//! Rangkaian node: beberapa koreksi warna yang berurutan atau sejajar di satu klip.
//! Isi node pertama tetap `Grade` klip itu sendiri, jadi proyek lama adalah rangkaian berisi satu node.
use crate::look::isi_grade;
use crate::style::Grade;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;

/// Gambar sebelum koreksi, node pertama, dan hasil akhirnya.
pub const MASUK: u32 = 0;
pub const POKOK: u32 = 1;
pub const KELUAR: u32 = 255;
/// Banyaknya node koreksi per klip, supaya tabel warnanya cepat dihitung di HP.
pub const MAKS: usize = 12;

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub off: bool,
    /// Letak di panel node, dalam kolom dan baris.
    pub x: f32,
    pub y: f32,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Simpul {
    pub id: u32,
    pub info: Info,
    /// Penggabung cabang sejajar; tidak punya koreksi sendiri.
    pub mixer: bool,
    pub grade: Grade,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rangkaian {
    pub first: Info,
    pub nodes: Vec<Simpul>,
    /// Sambungan dari, ke.
    pub links: Vec<(u32, u32)>,
}
impl Rangkaian {
    fn baru() -> Rangkaian {
        Rangkaian { links: vec![(MASUK, POKOK), (POKOK, KELUAR)], ..Default::default() }
    }
    fn simpul(&self, id: u32) -> Option<&Simpul> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn info(&self, id: u32) -> Option<&Info> {
        if id == POKOK { Some(&self.first) } else { self.simpul(id).map(|n| &n.info) }
    }
    fn info_mut(&mut self, id: u32) -> Option<&mut Info> {
        if id == POKOK { Some(&mut self.first) } else { self.nodes.iter_mut().find(|n| n.id == id).map(|n| &mut n.info) }
    }
    fn mixer(&self, id: u32) -> bool {
        self.simpul(id).is_some_and(|n| n.mixer)
    }
    fn ada(&self, id: u32) -> bool {
        matches!(id, MASUK | POKOK | KELUAR) || self.simpul(id).is_some()
    }
    fn sumber(&self, id: u32) -> Option<u32> {
        self.links.iter().find(|l| l.1 == id).map(|l| l.0)
    }
    fn tujuan(&self, id: u32) -> Vec<u32> {
        self.links.iter().filter(|l| l.0 == id).map(|l| l.1).collect()
    }
    /// Bisa sampai ke `b` dari `a`.
    fn sampai(&self, a: u32, b: u32) -> bool {
        let (mut antre, mut sudah) = (vec![a], vec![]);
        while let Some(k) = antre.pop() {
            if k == b {
                return true;
            }
            if !sudah.contains(&k) {
                sudah.push(k);
                antre.extend(self.tujuan(k));
            }
        }
        false
    }
    fn sambung(&mut self, dari: u32, ke: u32) -> Result<()> {
        if dari == KELUAR || ke == MASUK || dari == ke || !self.ada(dari) || !self.ada(ke) {
            bail!("Sambungan ini tidak bisa dibuat");
        }
        if self.sampai(ke, dari) {
            bail!("Sambungan ini akan membentuk lingkaran");
        }
        if !self.mixer(ke) {
            self.links.retain(|l| l.1 != ke);
        }
        if !self.links.contains(&(dari, ke)) {
            self.links.push((dari, ke));
        }
        Ok(())
    }
    /// Urutan hulu dari sebuah node sampai gambar masuk. Cabang sejajar dilewati ke titik pecahnya.
    fn hulu(&self, id: u32, simpan: &mut HashMap<u32, Vec<u32>>) -> Vec<u32> {
        if let Some(v) = simpan.get(&id) {
            return v.clone();
        }
        // Selama dihitung dianggap buntu, supaya rangkaian melingkar tidak berputar tanpa henti.
        simpan.insert(id, vec![]);
        let mut v = vec![id];
        if id != MASUK {
            match if self.mixer(id) { self.pangkal(id, simpan) } else { self.sumber(id) } {
                Some(s) => {
                    let h = self.hulu(s, simpan);
                    if h.is_empty() { v.clear() } else { v.extend(h) }
                }
                None => v.clear(),
            }
        }
        simpan.insert(id, v.clone());
        v
    }
    /// Titik tempat cabang-cabang sebuah penggabung mulai berpisah.
    fn pangkal(&self, id: u32, simpan: &mut HashMap<u32, Vec<u32>>) -> Option<u32> {
        let v: Vec<Vec<u32>> = self.links.iter().filter(|l| l.1 == id).map(|l| self.hulu(l.0, simpan)).filter(|h| !h.is_empty()).collect();
        v.first()?.iter().copied().find(|k| v.iter().all(|h| h.contains(k)))
    }
    /// Penggabung yang tinggal satu cabang tidak dibutuhkan lagi.
    fn rapikan_penggabung(&mut self) {
        while let Some(id) = self.nodes.iter().find(|n| n.mixer && self.links.iter().filter(|l| l.1 == n.id).count() < 2).map(|n| n.id) {
            let s = self.sumber(id);
            let t = self.tujuan(id);
            self.buang(id);
            if let Some(s) = s {
                for t in t {
                    let _ = self.sambung(s, t);
                }
            }
        }
    }
    fn buang(&mut self, id: u32) {
        self.nodes.retain(|n| n.id != id);
        self.links.retain(|l| l.0 != id && l.1 != id);
    }
    fn banyak(&self) -> usize {
        1 + self.nodes.iter().filter(|n| !n.mixer).count()
    }
    fn nomor(&self) -> u32 {
        (POKOK + 1..KELUAR).find(|i| self.simpul(*i).is_none()).unwrap()
    }
    /// Beri ruang satu kolom di sebelah kanan `x`.
    fn geser(&mut self, x: f32) {
        for i in std::iter::once(&mut self.first).chain(self.nodes.iter_mut().map(|n| &mut n.info)) {
            if i.x > x + 0.5 {
                i.x += 1.0;
            }
        }
    }
    /// Buang yang tidak masuk akal. None = sama saja dengan satu node biasa.
    pub(crate) fn sanitized(&self) -> Option<Rangkaian> {
        let info = |i: &Info| {
            let k = |v: f32| if v.is_finite() { v.clamp(-50.0, 50.0) } else { 0.0 };
            Info { name: i.name.trim().chars().take(24).collect::<String>().trim_end().into(), off: i.off, x: k(i.x), y: k(i.y) }
        };
        let mut r = Rangkaian { first: info(&self.first), ..Default::default() };
        for n in &self.nodes {
            if n.id > POKOK && n.id < KELUAR && !r.ada(n.id) && if n.mixer { r.nodes.iter().filter(|n| n.mixer).count() < MAKS } else { r.banyak() < MAKS } {
                let grade = if n.mixer { Grade::default() } else { Grade { graph: None, ..n.grade.clone() }.sanitized() };
                r.nodes.push(Simpul { id: n.id, info: info(&n.info), mixer: n.mixer, grade });
            }
        }
        for (a, b) in &self.links {
            let _ = r.sambung(*a, *b);
        }
        let satu = r.nodes.is_empty() && r.first.name.is_empty() && !r.first.off;
        let utuh = r.links.is_empty() || r.links == Rangkaian::baru().links || r.links == [(POKOK, KELUAR), (MASUK, POKOK)];
        (!(satu && utuh)).then_some(r)
    }
}

/// Koreksi yang sama, tetapi berhenti di node `id`. MASUK = belum dikoreksi.
pub fn potong(g: &Grade, id: u32) -> Grade {
    let mut g = g.clone();
    let r = buka(&mut g);
    r.links.retain(|l| l.1 != KELUAR);
    r.links.push((id, KELUAR));
    g
}

/// Satu node untuk ditampilkan.
#[derive(Clone, PartialEq, Debug)]
pub struct Tampil {
    pub id: u32,
    pub info: Info,
    pub mixer: bool,
}
/// Semua node koreksi, node pertama di depan. Penggabung tidak ikut.
pub fn semua(g: &Grade) -> Vec<Tampil> {
    tampil(g).into_iter().filter(|n| !n.mixer).collect()
}
/// Semua node termasuk penggabung.
pub fn tampil(g: &Grade) -> Vec<Tampil> {
    let r = rangkaian(g);
    let mut v = vec![Tampil { id: POKOK, info: r.first.clone(), mixer: false }];
    v.extend(r.nodes.iter().map(|n| Tampil { id: n.id, info: n.info.clone(), mixer: n.mixer }));
    v
}
pub fn rangkaian(g: &Grade) -> Rangkaian {
    g.graph.as_deref().cloned().unwrap_or_else(Rangkaian::baru)
}
fn buka(g: &mut Grade) -> &mut Rangkaian {
    g.graph.get_or_insert_with(|| Box::new(Rangkaian::baru()))
}
/// Koreksi milik satu node.
pub fn isi(g: &Grade, id: u32) -> Option<&Grade> {
    if id == POKOK { Some(g) } else { g.graph.as_ref()?.simpul(id).filter(|n| !n.mixer).map(|n| &n.grade) }
}
pub fn isi_mut(g: &mut Grade, id: u32) -> Option<&mut Grade> {
    if id == POKOK {
        return Some(g);
    }
    g.graph.as_mut()?.nodes.iter_mut().find(|n| n.id == id && !n.mixer).map(|n| &mut n.grade)
}
/// Node baru sesudah `dari`, atau sejajar dengannya. Hasilnya nomor node itu.
pub fn tambah(g: &mut Grade, dari: u32, sejajar: bool) -> Result<u32> {
    let r = buka(g);
    if r.banyak() >= MAKS {
        bail!("Paling banyak {MAKS} node untuk satu klip");
    }
    let Some(i) = r.info(dari).cloned().filter(|_| !r.mixer(dari)) else { bail!("Pilih satu node dulu") };
    let id = r.nomor();
    let t = r.tujuan(dari);
    if !sejajar {
        r.geser(i.x);
        r.nodes.push(Simpul { id, info: Info { x: i.x + 1.0, y: i.y, ..Default::default() }, ..Default::default() });
        r.links.retain(|l| l.0 != dari);
        r.links.push((dari, id));
        r.links.extend(t.into_iter().map(|t| (id, t)));
        return Ok(id);
    }
    let s = r.sumber(dari).unwrap_or(MASUK);
    let y = std::iter::once(&r.first).chain(r.nodes.iter().map(|n| &n.info)).filter(|n| (n.x - i.x).abs() < 0.6).map(|n| n.y).fold(i.y, f32::max) + 1.0;
    r.nodes.push(Simpul { id, info: Info { x: i.x, y, ..Default::default() }, ..Default::default() });
    let m = match t[..] {
        [m] if r.mixer(m) => m,
        _ => {
            r.geser(i.x);
            let m = r.nomor();
            r.nodes.push(Simpul { id: m, info: Info { x: i.x + 1.0, y: i.y, ..Default::default() }, mixer: true, ..Default::default() });
            r.links.retain(|l| l.0 != dari);
            r.links.push((dari, m));
            r.links.extend(t.into_iter().map(|t| (m, t)));
            m
        }
    };
    r.links.push((s, id));
    r.links.push((id, m));
    Ok(id)
}
/// Hapus sebuah node; yang di kiri dan kanannya disambung lagi.
pub fn hapus(g: &mut Grade, id: u32) -> Result<()> {
    let r = buka(g);
    if r.mixer(id) || r.info(id).is_none() {
        bail!("Penggabung hilang sendiri saat cabangnya tinggal satu");
    }
    if r.banyak() < 2 {
        bail!("Node terakhir tidak bisa dihapus. Pakai atur ulang.");
    }
    let (s, t) = (r.sumber(id), r.tujuan(id));
    let pangkal: Vec<Option<u32>> = t.iter().map(|t| if r.mixer(*t) { r.pangkal(*t, &mut HashMap::new()) } else { None }).collect();
    r.links.retain(|l| l.0 != id && l.1 != id);
    for (t, p) in t.into_iter().zip(pangkal) {
        // Cabang yang isinya hanya node ini ikut hilang.
        if let Some(s) = s.filter(|s| p != Some(*s)) {
            let _ = r.sambung(s, t);
        }
    }
    if id == POKOK {
        // Isi node pertama tersimpan di klipnya, jadi node lain pindah ke sana.
        let k = r.nodes.iter().position(|n| !n.mixer).unwrap();
        let n = r.nodes.remove(k);
        r.first = n.info;
        for l in &mut r.links {
            for e in [&mut l.0, &mut l.1] {
                if *e == n.id {
                    *e = POKOK;
                }
            }
        }
        r.rapikan_penggabung();
        *g = Grade { graph: g.graph.take(), ..n.grade };
    } else {
        r.buang(id);
        r.rapikan_penggabung();
    }
    Ok(())
}
/// Kembalikan koreksi sebuah node ke netral; sambungannya tetap.
pub fn kosongkan(g: &mut Grade, id: u32) {
    let r = g.graph.clone();
    if let Some(x) = isi_mut(g, id) {
        *x = Grade { graph: if id == POKOK { r } else { None }, ..Default::default() };
    }
}
pub fn matikan(g: &mut Grade, id: u32, off: bool) {
    if let Some(i) = buka(g).info_mut(id) {
        i.off = off;
    }
}
pub fn namai(g: &mut Grade, id: u32, nama: &str) {
    if let Some(i) = buka(g).info_mut(id) {
        i.name = nama.into();
    }
}
pub fn pindah(g: &mut Grade, id: u32, x: f32, y: f32) {
    if let Some(i) = buka(g).info_mut(id) {
        (i.x, i.y) = (x, y);
    }
}
pub fn sambung(g: &mut Grade, dari: u32, ke: u32) -> Result<()> {
    buka(g).sambung(dari, ke)
}
pub fn putus(g: &mut Grade, dari: u32, ke: u32) {
    buka(g).links.retain(|l| *l != (dari, ke));
}

/// Rangkaian yang sudah diurutkan, siap dihitung untuk banyak warna.
pub struct Rencana<'a> {
    langkah: Vec<Langkah<'a>>,
    akhir: usize,
}
enum Langkah<'a> {
    /// None = node dimatikan.
    Koreksi(Option<Cow<'a, Grade>>, usize),
    /// Titik pecah dan ujung tiap cabang: perubahan semua cabang dijumlahkan.
    Gabung(usize, Vec<usize>),
}
impl<'a> Rencana<'a> {
    pub fn baru(g: &'a Grade) -> Rencana<'a> {
        let Some(r) = g.graph.as_deref() else { return Rencana { langkah: vec![Langkah::Koreksi(Some(Cow::Borrowed(g)), 0)], akhir: 1 } };
        // Hitungan di bawah hanya berlaku untuk rangkaian yang rapi: tanpa lingkaran dan paling banyak MAKS node.
        if r.sanitized().as_ref() != Some(r) {
            return Rencana::baru(&g.sanitized()).milik();
        }
        let mut o = Rencana { langkah: vec![], akhir: 0 };
        let (mut letak, mut simpan) = (HashMap::from([(MASUK, 0)]), HashMap::new());
        if let Some(s) = r.sumber(KELUAR).filter(|s| !r.hulu(*s, &mut simpan).is_empty()) {
            o.akhir = o.susun(g, r, s, &mut letak, &mut simpan);
        }
        o
    }
    /// Salin isinya supaya tidak bergantung pada koreksi asalnya.
    fn milik(self) -> Rencana<'static> {
        let langkah = self.langkah.into_iter().map(|l| match l {
            Langkah::Koreksi(g, s) => Langkah::Koreksi(g.map(|g| Cow::Owned(g.into_owned())), s),
            Langkah::Gabung(p, v) => Langkah::Gabung(p, v),
        });
        Rencana { langkah: langkah.collect(), akhir: self.akhir }
    }
    fn susun(&mut self, g: &'a Grade, r: &'a Rangkaian, id: u32, letak: &mut HashMap<u32, usize>, simpan: &mut HashMap<u32, Vec<u32>>) -> usize {
        if let Some(k) = letak.get(&id) {
            return *k;
        }
        let l = if r.mixer(id) {
            let p = r.pangkal(id, simpan).unwrap();
            let p = self.susun(g, r, p, letak, simpan);
            let v: Vec<u32> = r.links.iter().filter(|l| l.1 == id && simpan.get(&l.0).is_some_and(|h| !h.is_empty())).map(|l| l.0).collect();
            Langkah::Gabung(p, v.into_iter().map(|s| self.susun(g, r, s, letak, simpan)).collect())
        } else {
            let s = self.susun(g, r, r.sumber(id).unwrap(), letak, simpan);
            Langkah::Koreksi(r.info(id).filter(|i| !i.off).and_then(|_| isi(g, id)).map(Cow::Borrowed), s)
        };
        self.langkah.push(l);
        letak.insert(id, self.langkah.len());
        self.langkah.len()
    }
    pub fn warna(&self, c: [f32; 3]) -> [f32; 3] {
        let mut n = [[0.0; 3]; MAKS * 2 + 1];
        n[0] = c;
        for (i, l) in self.langkah.iter().enumerate() {
            n[i + 1] = match l {
                Langkah::Koreksi(None, s) => n[*s],
                Langkah::Koreksi(Some(g), s) => isi_grade(g, n[*s]),
                Langkah::Gabung(p, v) => std::array::from_fn(|k| (n[*p][k] + v.iter().map(|s| n[*s][k] - n[*p][k]).sum::<f32>()).clamp(0.0, 1.0)),
            };
        }
        n[self.akhir]
    }
}
