//! Jalur grafis yang dipakai saat CanCut dibuka, dan cara pulih bila jalur itu membuatnya tertutup.
//!
//! Sebelum grafis dimulai, sebuah tanda ditulis ke `log/grafis.json`; tanda itu dihapus setelah CanCut
//! benar-benar tampil. Bila tandanya masih ada saat dibuka lagi, pembukaan sebelumnya gagal dan jalur
//! lain dicoba. Setiap kegagalan menukar jalurnya, dan versi baru selalu mulai lagi dari cara biasa,
//! jadi tidak ada perangkat yang terkunci di jalur cadangan.
use crate::{catatan, susun};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Jalur {
    /// Windows: wgpu memilih sendiri.
    Biasa,
    Dx12,
    Vulkan,
    Gl,
}
impl Jalur {
    pub fn label(self) -> &'static str {
        match self {
            Jalur::Biasa => "pilihan otomatis",
            Jalur::Dx12 => "DirectX 12",
            Jalur::Vulkan => "Vulkan",
            Jalur::Gl => "OpenGL",
        }
    }
    /// Jalur yang dicoba setelah jalur ini gagal. None = cara biasa.
    fn lain(self) -> Option<Jalur> {
        match self {
            Jalur::Biasa => Some(Jalur::Dx12),
            Jalur::Dx12 => None,
            Jalur::Vulkan => Some(Jalur::Gl),
            Jalur::Gl => Some(Jalur::Vulkan),
        }
    }
}

/// Jalur pembukaan berikutnya setelah `j` gagal. `paksa` = yang diminta pembukaan sebelumnya; None = cara biasa,
/// yang untuk GPU Intel di Windows sudah DX12.
fn berikut(j: Jalur, paksa: Option<Jalur>) -> Option<Jalur> {
    match (j, paksa) {
        (Jalur::Dx12, None) => Some(Jalur::Biasa),
        (Jalur::Biasa, Some(Jalur::Biasa)) => None,
        _ => j.lain(),
    }
}

/// GPU PowerVR seri Rogue (mis. GE8320 dan GM9446) di HP MediaTek lama. Seri PowerVR yang lebih baru tidak termasuk.
pub fn rogue(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("powervr") && n.contains("rogue")
}
/// Jalur Android, dari nama GPU yang ditawarkan Vulkan.
pub fn pilih(paksa: Option<Jalur>, vulkan: &[String]) -> Jalur {
    match paksa {
        _ if vulkan.is_empty() => Jalur::Gl,
        Some(Jalur::Gl) => Jalur::Gl,
        Some(Jalur::Vulkan) => Jalur::Vulkan,
        _ if vulkan.iter().any(|n| rogue(n)) => Jalur::Gl,
        _ => Jalur::Vulkan,
    }
}

/// Nomor pembuat GPU Intel di daftar kartu grafis Windows.
pub const INTEL: u32 = 0x8086;
/// Jalur Windows, dari pembuat semua GPU di komputer ini.
pub fn pilih_windows(paksa: Option<Jalur>, pembuat: &[u32]) -> Jalur {
    // Driver Vulkan Intel tertentu crash begitu dimuat (#1, #40), dan membuka Vulkan memuat driver semua GPU.
    paksa.unwrap_or(if pembuat.contains(&INTEL) { Jalur::Dx12 } else { Jalur::Biasa })
}

/// Cara CanCut berhenti terakhir kali menurut Android (`ApplicationExitInfo`, Android 11 ke atas).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Henti {
    /// Milidetik sejak 1970.
    pub waktu: i64,
    pub alasan: i32,
    pub status: i32,
}
impl Henti {
    /// Bentuk dari Java: "waktu alasan status". Kosong = tidak diketahui.
    pub fn baca(s: &str) -> Option<Henti> {
        let mut i = s.split_whitespace();
        Some(Henti { waktu: i.next()?.parse().ok()?, alasan: i.next()?.parse().ok()?, status: i.next()?.parse().ok()? })
    }
    fn label(self) -> String {
        match self.alasan {
            1 => format!("keluar sendiri dengan kode {}", self.status),
            2 => format!("dihentikan sinyal {}", self.status),
            3 => "dihentikan Android karena memori hampir habis".into(),
            4 => "crash di Java".into(),
            5 => format!("crash di kode asli, sinyal {}", self.status),
            6 => "tidak merespons".into(),
            7 => "gagal dimulai".into(),
            10 | 11 => "ditutup pengguna".into(),
            n => format!("alasan Android nomor {n}"),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Keadaan {
    versi: String,
    /// Jalur yang harus dipakai, menggantikan cara biasa.
    paksa: Option<Jalur>,
    /// Jalur yang sedang dimulai; None = sudah tampil.
    mulai: Option<Jalur>,
    gpu: String,
    /// Nama GPU itu didapat pada pembukaan ini, bukan sisa pembukaan sebelumnya.
    gpu_kini: bool,
    /// Berhenti karena panik atau galat yang sempat ditangkap.
    berhenti: bool,
    /// Pesan tentang kegagalan itu sudah dilihat pengguna, dan sudah dicatat.
    diberitahu: bool,
    /// Kabar berhenti terakhir yang sudah diolah.
    henti_ms: i64,
}

impl Keadaan {
    /// Baris log tentang pembukaan yang gagal ini. `kapan` dan `kini` menerangkan jalur sesudahnya.
    fn catatan(&self, sebab: &str, kapan: &str, kini: Option<Jalur>) -> String {
        let gpu = match (self.gpu.as_str(), self.gpu_kini) {
            ("", _) => "belum diketahui".into(),
            (g, true) => g.to_string(),
            (g, false) => format!("{g} (dari pembukaan sebelumnya)"),
        };
        let sisa = format!("{sebab}; GPU {gpu}; versi {}", self.versi);
        match self.mulai {
            Some(j) => format!("tertutup saat dibuka dengan {}{sisa}; {kapan} memakai {}", j.label(), kini.map_or("cara biasa", Jalur::label)),
            None => format!("tertutup saat dipakai{sisa}"),
        }
    }
}

/// Kegagalan sebelumnya yang perlu diketahui pengguna.
#[derive(Clone, PartialEq, Debug)]
pub struct Lapor {
    /// Gagal saat dibuka, bukan saat dipakai.
    pub saat_dibuka: bool,
    /// Jalur untuk pembukaan kali ini. None = cara biasa.
    pub kini: Option<Jalur>,
    /// Yang membuatnya tertutup adalah shader fitur ini; fiturnya sekarang dimatikan.
    pub fitur: Option<String>,
}

/// Olah keadaan pembukaan sebelumnya. Mengembalikan (keadaan baru, laporan, catatan untuk log).
fn olah(ada: Option<Keadaan>, versi: &str, henti: Option<Henti>, fitur: Option<String>) -> (Keadaan, Option<Lapor>, Option<String>) {
    let baru = |k: &Keadaan| henti.filter(|h| h.waktu > k.henti_ms);
    let Some(k) = ada else {
        // Pertama kali: crash dari versi yang belum mencatat apa pun tidak dilaporkan.
        return (Keadaan { versi: versi.into(), henti_ms: henti.map_or(0, |h| h.waktu), ..Default::default() }, None, None);
    };
    let h = baru(&k);
    let (gagal, tukar) = match (k.mulai.is_some(), h) {
        _ if k.berhenti => (true, true),
        // Tidak ada keterangan dari sistem: tandanya saja yang dipercaya.
        (true, None) => (true, true),
        (true, Some(h)) => match h.alasan {
            0 | 4..=7 => (true, true),
            1 => (h.status != 0, h.status != 0),
            2 => (h.status != 9, h.status != 9),
            3 => (true, false),
            _ => (false, false),
        },
        (false, Some(h)) => (matches!(h.alasan, 4 | 5), false),
        (false, None) => (false, false),
    };
    // Jalurnya tidak salah bila yang crash hanya shader satu fitur.
    let (gagal, tukar) = (gagal || fitur.is_some(), tukar && fitur.is_none());
    let sama = k.versi == versi;
    let paksa = match k.mulai {
        _ if !sama => None,
        Some(j) if tukar => berikut(j, k.paksa),
        _ => k.paksa,
    };
    let catatan = (!k.diberitahu && (gagal || (k.mulai.is_some() && h.is_some()))).then(|| k.catatan(&h.map_or(String::new(), |h| format!(": {}", h.label())), "kali ini", paksa));
    let lapor = (gagal && sama && !k.diberitahu).then_some(Lapor { saat_dibuka: k.mulai.is_some(), kini: paksa, fitur });
    let k = Keadaan { versi: versi.into(), paksa, henti_ms: henti.map_or(k.henti_ms, |h| h.waktu.max(k.henti_ms)), gpu: k.gpu, ..Default::default() };
    (k, lapor, catatan)
}

fn berkas(data: &Path) -> PathBuf {
    data.join("log").join("grafis.json")
}
fn baca(data: &Path) -> Option<Keadaan> {
    serde_json::from_slice(&std::fs::read(berkas(data)).ok()?).ok()
}
fn tulis(data: &Path, k: &Keadaan) {
    // Tanpa catatan ini CanCut tetap bisa dibuka; hanya pemulihan otomatisnya yang tidak ada.
    let _ = serde_json::to_vec(k).map_err(anyhow::Error::from).and_then(|b| crate::store::write_atomic(&berkas(data), &b));
}

/// Satu pembukaan CanCut.
pub struct Sesi {
    data: PathBuf,
    k: Keadaan,
    /// Terkunci selama pembukaan; dilepas sistem bila CanCut mati.
    _kunci: File,
    sejak: Instant,
    gambar: u32,
}
impl Sesi {
    /// Periksa pembukaan sebelumnya. None bila CanCut lain sedang dibuka: tandanya milik CanCut itu.
    pub fn buka(data: &Path, versi: &str, henti: Option<Henti>) -> Option<(Sesi, Option<Lapor>)> {
        std::fs::create_dir_all(data.join("log")).ok()?;
        let kunci = File::options().create(true).truncate(false).write(true).open(data.join("log").join("grafis.lock")).ok()?;
        kunci.try_lock().ok()?;
        let ada = baca(data);
        let baru = henti.filter(|h| ada.as_ref().is_some_and(|k| h.waktu > k.henti_ms));
        let fitur = susun::periksa(data, versi, baru).and_then(|h| h.fitur);
        let (k, lapor, catatan) = olah(ada, versi, henti, fitur);
        if let Some(t) = catatan {
            catatan::gagal(&t);
        }
        tulis(data, &k);
        Some((Sesi { data: data.into(), k, _kunci: kunci, sejak: Instant::now(), gambar: 0 }, lapor))
    }
    pub fn paksa(&self) -> Option<Jalur> {
        self.k.paksa
    }
    /// Grafis akan dimulai lewat jalur ini.
    pub fn mulai(&mut self, j: Jalur) {
        (self.k.mulai, self.sejak) = (Some(j), Instant::now());
        tulis(&self.data, &self.k);
    }
    pub fn gpu(&mut self, nama: &str) {
        (self.k.gpu, self.k.gpu_kini) = (catatan::polos(nama, 120), true);
        tulis(&self.data, &self.k);
    }
    /// Berhenti karena galat yang tertangkap; pesannya langsung ditampilkan.
    pub fn berhenti(&mut self) {
        catatan::gagal(&self.k.catatan("", "berikutnya", self.k.mulai.and_then(|j| berikut(j, self.k.paksa))));
        (self.k.berhenti, self.k.diberitahu) = (true, true);
        tulis(&self.data, &self.k);
    }
    pub fn selesai(&mut self) {
        self.k.mulai = None;
        tulis(&self.data, &self.k);
    }
}

// ---------- Pembukaan yang sedang berjalan ----------

static KINI: Mutex<Option<Sesi>> = Mutex::new(None);
/// CanCut belum pasti tampil. Dibaca tiap gambar, jadi tidak memakai kunci.
static MENUNGGU: AtomicBool = AtomicBool::new(false);
static PAKSA: Mutex<Option<Jalur>> = Mutex::new(None);

fn kini<T>(f: impl FnOnce(&mut Sesi) -> T) -> Option<T> {
    KINI.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(f)
}
/// Dipanggil sekali sebelum grafis dimulai.
pub fn buka(data: &Path, versi: &str, henti: Option<Henti>) -> Option<Lapor> {
    let sesi = Sesi::buka(data, versi, henti);
    susun::pasang(data, versi);
    let Some((s, lapor)) = sesi else {
        // CanCut kedua ikut jalur yang sudah dipilih, tanpa mengubah tandanya.
        *PAKSA.lock().unwrap() = baca(data).filter(|k| k.versi == versi).and_then(|k| k.paksa);
        return None;
    };
    *PAKSA.lock().unwrap() = s.paksa();
    *KINI.lock().unwrap() = Some(s);
    lapor
}
pub fn paksa() -> Option<Jalur> {
    *PAKSA.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn mulai(j: Jalur) {
    if kini(|s| s.mulai(j)).is_some() {
        MENUNGGU.store(true, Relaxed);
    }
}
pub fn gpu(nama: &str) {
    kini(|s| s.gpu(nama));
}
/// Catat bila GPU hilang. Tanpa ini hanya akibatnya yang terlihat, misalnya panik saat gambar berikutnya dikirim.
/// `hilang` menjadi benar supaya GPU itu tidak dipakai lagi.
pub fn awasi(gpu: &eframe::wgpu::Device, hilang: Arc<AtomicBool>) {
    gpu.set_device_lost_callback(move |sebab, pesan| {
        hilang.store(true, Relaxed);
        catatan::catat(&format!("GPU hilang ({sebab:?}): {}", catatan::bersih(&pesan)));
    });
}
/// Berhenti karena galat yang pesannya langsung ditampilkan. Bila terjadi saat dibuka, kembalikan
/// keterangan tentang jalur untuk pembukaan berikutnya.
pub fn berhenti() -> Option<String> {
    susun::lepas();
    MENUNGGU.store(false, Relaxed);
    let Some(mut s) = KINI.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        // Sudah lama tampil, atau tandanya dipegang CanCut lain.
        catatan::gagal("tertutup saat dipakai");
        return None;
    };
    s.berhenti();
    s.k.mulai.map(|j| pesan_jalur(berikut(j, s.k.paksa)))
}
pub fn selesai() {
    MENUNGGU.store(false, Relaxed);
    if let Some(mut s) = KINI.lock().unwrap_or_else(|e| e.into_inner()).take() {
        s.selesai();
    }
}
/// Dipanggil tiap gambar. Pembukaan dianggap berhasil setelah beberapa gambar tampil dan pustaka efek
/// selesai disiapkan. Benar selama belum pasti.
pub fn gambar(siap: bool) -> bool {
    if !MENUNGGU.load(Relaxed) {
        return false;
    }
    let cukup = kini(|s| {
        s.gambar += 1;
        let t = s.sejak.elapsed();
        s.gambar >= 5 && (siap && t > Duration::from_secs(3) || t > Duration::from_secs(60))
    });
    if cukup != Some(false) {
        selesai();
        return false;
    }
    true
}

/// Pesan untuk crash yang terjadi di luar Rust, dari proses `--laporan-crash`. Menandai pesannya sudah dilihat.
pub fn pesan_crash(data: &Path) -> String {
    let mut t = String::from("CanCut berhenti mendadak karena crash di luar kodenya, biasanya di driver kartu grafis.");
    let ada = baca(data);
    let fitur = susun::intip(data);
    if let Some(k) = &ada {
        catatan::gagal(&k.catatan("", "berikutnya", if fitur.is_some() { k.paksa } else { k.mulai.and_then(|j| berikut(j, k.paksa)) }));
    }
    match ada {
        Some(mut k) if fitur.is_some() => {
            t = pesan_fitur(&fitur.unwrap());
            k.diberitahu = true;
            tulis(data, &k);
        }
        Some(mut k) if k.mulai.is_some() => {
            t += &pesan_jalur(k.mulai.and_then(|j| berikut(j, k.paksa)));
            k.diberitahu = true;
            tulis(data, &k);
        }
        _ => t += "\n\nProyek disimpan otomatis. Buka CanCut lagi untuk melanjutkan.",
    }
    t
}
/// Pesan bila crash terjadi saat driver menyusun shader satu fitur.
pub fn pesan_fitur(fitur: &str) -> String {
    format!("CanCut tertutup saat kartu grafis menyiapkan {fitur}.\n\nFitur itu sekarang dimatikan supaya proyek Anda tetap bisa dibuka. Untuk mencobanya lagi, buka Pengaturan. Proyek disimpan otomatis.")
}
/// Yang akan dilakukan CanCut pada pembukaan berikutnya.
pub fn pesan_jalur(kini: Option<Jalur>) -> String {
    match kini {
        Some(Jalur::Biasa) => "\n\nBuka CanCut lagi: kali ini cara menggambarnya dipilih otomatis.".into(),
        Some(j) => format!("\n\nBuka CanCut lagi: kali ini hanya memakai {}.", j.label()),
        None => "\n\nCara lain juga sudah dicoba, jadi CanCut kembali memakai cara biasa. Perbarui driver kartu grafis, lalu buka CanCut lagi.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Jalur::*;

    fn data(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cancut-grafis-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }
    fn henti(waktu: i64, alasan: i32, status: i32) -> Option<Henti> {
        Some(Henti { waktu, alasan, status })
    }
    /// Satu pembukaan yang mati di tengah jalan.
    fn mati(d: &Path, versi: &str, h: Option<Henti>, j: Jalur) -> (Option<Jalur>, Option<Lapor>) {
        let (mut s, l) = Sesi::buka(d, versi, h).unwrap();
        s.mulai(j);
        (s.paksa(), l)
    }

    #[test]
    fn hanya_powervr_rogue_yang_dialihkan() {
        let v = |n: &str| pilih(None, &[n.to_string()]);
        assert_eq!((v("PowerVR Rogue GE8320"), v("PowerVR Rogue GM9446")), (Gl, Gl));
        for n in ["PowerVR D-Series DXT-48-1536 MC1", "PowerVR B-Series BXM-8-256", "Mali-G52 MC2", "Adreno (TM) 618", "Rogue"] {
            assert_eq!(v(n), Vulkan, "{n}");
        }
        assert_eq!(pilih(None, &[]), Gl);
        // Setelah satu jalur gagal, jalur lain dicoba selama tersedia.
        assert_eq!(pilih(Some(Vulkan), &["PowerVR Rogue GE8320".into()]), Vulkan);
        assert_eq!(pilih(Some(Vulkan), &[]), Gl);
        assert_eq!(pilih(Some(Gl), &["Mali-G52 MC2".into()]), Gl);
    }

    #[test]
    fn intel_di_windows_langsung_dx12() {
        const NVIDIA: u32 = 0x10DE;
        const AMD: u32 = 0x1002;
        const MICROSOFT: u32 = 0x1414;
        assert_eq!(pilih_windows(None, &[INTEL, MICROSOFT]), Dx12);
        // Membuka Vulkan memuat driver semua GPU, jadi laptop dua GPU ikut terkena. Di DX12 GPU terkuat tetap yang dipilih.
        assert_eq!(pilih_windows(None, &[NVIDIA, INTEL]), Dx12);
        for v in [&[NVIDIA][..], &[AMD], &[AMD, NVIDIA, MICROSOFT], &[MICROSOFT], &[]] {
            assert_eq!(pilih_windows(None, v), Biasa, "{v:x?}");
        }
        // Jalur cadangan setelah kegagalan tetap didahulukan.
        assert_eq!((pilih_windows(Some(Biasa), &[INTEL]), pilih_windows(Some(Dx12), &[AMD])), (Biasa, Dx12));
    }

    /// DX12 yang dipilih sendiri untuk Intel juga harus punya jalan keluar, bukan mengulang DX12 terus.
    #[test]
    fn intel_gagal_di_dx12_pindah_jalur() {
        let d = data("intel");
        let buka = |d: &Path| {
            let (mut s, l) = Sesi::buka(d, "1", None).unwrap();
            let j = pilih_windows(s.paksa(), &[INTEL]);
            s.mulai(j);
            (j, l.map(|l| l.kini))
        };
        assert_eq!(buka(&d), (Dx12, None));
        assert_eq!(buka(&d), (Biasa, Some(Some(Biasa))));
        assert_eq!(buka(&d), (Dx12, Some(None)));
        assert_eq!(buka(&d), (Biasa, Some(Some(Biasa))));
        std::fs::remove_dir_all(&d).unwrap();
        // Galat yang tertangkap dan crash di driver menyebut jalur berikutnya dengan benar.
        let (mut s, _) = Sesi::buka(&d, "1", None).unwrap();
        s.mulai(pilih_windows(s.paksa(), &[INTEL]));
        drop(s);
        let t = pesan_crash(&d);
        assert!(t.contains("dipilih otomatis"), "{t}");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn windows_crash_lalu_dx12_lalu_kembali() {
        let d = data("dx12");
        assert_eq!(mati(&d, "1", None, Biasa), (None, None));
        let (j, l) = mati(&d, "1", None, Dx12);
        assert_eq!((j, l), (Some(Dx12), Some(Lapor { saat_dibuka: true, kini: Some(Dx12), fitur: None })));
        // DX12 juga gagal: kembali ke cara biasa, dengan pesan.
        let (mut s, l) = Sesi::buka(&d, "1", None).unwrap();
        assert_eq!((s.paksa(), l), (None, Some(Lapor { saat_dibuka: true, kini: None, fitur: None })));
        s.mulai(Biasa);
        s.selesai();
        drop(s);
        // Pembukaan normal tidak berubah dan tidak bersuara.
        let (s, l) = Sesi::buka(&d, "1", None).unwrap();
        assert_eq!((s.paksa(), l), (None, None));
        drop(s);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn versi_baru_mencoba_cara_biasa_lagi() {
        let d = data("versi");
        mati(&d, "1", None, Biasa);
        let (mut s, _) = Sesi::buka(&d, "1", None).unwrap();
        s.mulai(Dx12);
        s.selesai();
        drop(s);
        // Berhasil: tetap dipakai selama versinya sama.
        let (s, l) = Sesi::buka(&d, "1", None).unwrap();
        assert_eq!((s.paksa(), l), (Some(Dx12), None));
        drop(s);
        let (s, l) = Sesi::buka(&d, "2", None).unwrap();
        assert_eq!((s.paksa(), l), (None, None));
        drop(s);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn android_membedakan_crash_dan_ditutup() {
        let kali = |h: Option<Henti>, j: Jalur| {
            let d = data(&format!("henti-{}-{}", h.map_or(-1, |h| h.alasan), h.map_or(-1, |h| h.status)));
            mati(&d, "1", henti(5, 5, 11), j);
            let (s, l) = Sesi::buka(&d, "1", h).unwrap();
            let r = (s.paksa(), l.is_some());
            drop(s);
            std::fs::remove_dir_all(&d).unwrap();
            r
        };
        assert_eq!(kali(henti(9, 5, 11), Vulkan), (Some(Gl), true));
        assert_eq!(kali(henti(9, 6, 0), Vulkan), (Some(Gl), true));
        assert_eq!(kali(henti(9, 5, 6), Gl), (Some(Vulkan), true));
        // Ditutup pengguna atau dihentikan paksa bukan crash.
        assert_eq!(kali(henti(9, 10, 0), Vulkan), (None, false));
        assert_eq!(kali(henti(9, 2, 9), Vulkan), (None, false));
        // Kehabisan memori dilaporkan, tetapi bukan salah jalur grafisnya.
        assert_eq!(kali(henti(9, 3, 0), Vulkan), (None, true));
        // Android 10 tidak memberi keterangan, dan kabar lama tidak dihitung lagi.
        assert_eq!(kali(None, Vulkan), (Some(Gl), true));
    }

    #[test]
    fn crash_shader_fitur_tidak_menukar_jalur() {
        let ada = |mulai| Keadaan { versi: "1".into(), mulai, ..Default::default() };
        let f = || Some("efek Buram".to_string());
        // Fitur dipakai begitu CanCut dibuka, sebelum pembukaannya dianggap berhasil.
        let (k, l, _) = olah(Some(ada(Some(Gl))), "1", henti(9, 5, 11), f());
        assert_eq!((k.paksa, l), (None, Some(Lapor { saat_dibuka: true, kini: None, fitur: f() })));
        // Tanpa kabar dari sistem pun pengguna tetap diberi tahu.
        let (_, l, _) = olah(Some(ada(None)), "1", None, f());
        assert_eq!(l.unwrap().fitur, f());
    }

    #[test]
    fn crash_saat_dipakai_dilaporkan_sekali_tanpa_ganti_jalur() {
        let d = data("dipakai");
        // Crash dari versi sebelum ada catatan ini tidak dilaporkan.
        let (mut s, l) = Sesi::buka(&d, "1", henti(5, 5, 11)).unwrap();
        assert_eq!(l, None);
        s.mulai(Vulkan);
        s.gpu("Mali-G52 MC2");
        s.selesai();
        drop(s);
        let (s, l) = Sesi::buka(&d, "1", henti(9, 5, 11)).unwrap();
        assert_eq!((s.paksa(), l), (None, Some(Lapor { saat_dibuka: false, kini: None, fitur: None })));
        drop(s);
        assert_eq!(Sesi::buka(&d, "1", henti(9, 5, 11)).unwrap().1, None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn galat_yang_sudah_ditampilkan_tidak_diulang() {
        let d = data("diberitahu");
        let (mut s, _) = Sesi::buka(&d, "1", None).unwrap();
        s.mulai(Biasa);
        s.berhenti();
        drop(s);
        let (s, l) = Sesi::buka(&d, "1", None).unwrap();
        assert_eq!((s.paksa(), l), (Some(Dx12), None));
        drop(s);
        mati(&d, "1", None, Biasa);
        let t = pesan_crash(&d);
        assert!(t.contains("DirectX 12"), "{t}");
        assert_eq!(Sesi::buka(&d, "1", None).unwrap().1, None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn cancut_kedua_tidak_dikira_crash() {
        let d = data("dua");
        let (mut satu, _) = Sesi::buka(&d, "1", None).unwrap();
        satu.mulai(Biasa);
        assert!(Sesi::buka(&d, "1", None).is_none());
        satu.selesai();
        drop(satu);
        let (s, l) = Sesi::buka(&d, "1", None).unwrap();
        assert_eq!((s.paksa(), l), (None, None));
        drop(s);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn berkas_rusak_dianggap_pertama_kali() {
        let d = data("rusak");
        std::fs::create_dir_all(d.join("log")).unwrap();
        std::fs::write(berkas(&d), "{rusak").unwrap();
        let (s, l) = Sesi::buka(&d, "1", None).unwrap();
        assert_eq!((s.paksa(), l), (None, None));
        drop(s);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn kabar_android_dibaca() {
        assert_eq!(Henti::baca("1766 5 11"), henti(1766, 5, 11));
        assert_eq!((Henti::baca(""), Henti::baca("1 x 2")), (None, None));
    }
}
