//! CanCut yang gagal dibuka: pembukaan berikutnya memakai jalur grafis lain, dan log cukup untuk mencari sebabnya.
#![cfg(windows)]
mod common;
use cancut::akun::{Account, Server};
use cancut::grafis::{self, Jalur};
use cancut::ui::{App, Options};
use cancut::{catatan, compositor, sistem};
use common::*;
use eframe::egui::vec2;
use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

/// Log dan jalur grafis hanya ada satu per proses, jadi tesnya bergiliran di folder yang sama.
fn giliran() -> (MutexGuard<'static, ()>, PathBuf) {
    static G: Mutex<()> = Mutex::new(());
    let g = G.lock().unwrap_or_else(|e| e.into_inner());
    let d = dir("buka");
    let _ = std::fs::remove_dir_all(d.join("log"));
    catatan::pasang(&d);
    catatan::perangkat(&sistem::perangkat());
    (g, d)
}
fn log(d: &std::path::Path) -> String {
    let t = std::fs::read_to_string(catatan::berkas(d)).unwrap_or_default();
    println!("{}", t.trim());
    t
}
/// Tidak ada nama akun, nama komputer, atau folder pengguna di log.
fn tanpa_data_pribadi(t: &str) {
    let t = t.to_lowercase();
    for k in ["USERNAME", "COMPUTERNAME", "USERPROFILE"] {
        let v = std::env::var(k).unwrap_or_default().to_lowercase();
        assert!(v.len() < 3 || !t.contains(&v), "{k} masuk log");
    }
}
/// Pengaturan jendela seperti saat CanCut dibuka, tetapi tanpa jendela.
fn pengaturan() -> WgpuSetupCreateNew {
    let mut o = eframe::NativeOptions::default();
    compositor::fit_window(&mut o);
    let WgpuSetup::CreateNew(s) = o.wgpu_options.wgpu_setup else { panic!("pengaturan berubah") };
    WgpuSetupCreateNew { instance_descriptor: wgpu::InstanceDescriptor { backends: s.instance_descriptor.backends, ..wgpu::InstanceDescriptor::new_without_display_handle() }, ..s }
}

/// Issue #33: wgpu menyusun shader komputasi untuk fitur yang tidak dipakai CanCut, dan compiler driver HP tertentu crash.
#[test]
fn wgpu_tidak_menyusun_shader_yang_tidak_dipakai() {
    let (_g, _d) = giliran();
    let mut o = eframe::NativeOptions::default();
    compositor::fit_window(&mut o);
    let WgpuSetup::CreateNew(s) = o.wgpu_options.wgpu_setup else { panic!("pengaturan berubah") };
    assert!(!s.instance_descriptor.flags.contains(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL));
}

/// Issue #1 dan #40: GPU Intel dikenali tanpa memuat driver Vulkan, dan DX12 tetap memilih GPU yang paling kuat.
#[test]
fn daftar_gpu_windows_tanpa_vulkan() {
    let v = sistem::kartu_grafis();
    println!("  {v:x?}");
    assert!(!v.is_empty() && v.iter().all(|g| g.0 != 0 && !g.1.is_empty() && !g.1.contains('\0')));
    let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
    d.backends = wgpu::Backends::DX12;
    let i = wgpu::Instance::new(d);
    let o = wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() };
    let a = pollster::block_on(i.request_adapter(&o)).unwrap().get_info();
    println!("  DX12 memakai {} ({:?})", a.name, a.device_type);
    let ada = pollster::block_on(i.enumerate_adapters(wgpu::Backends::DX12));
    let kuat = ada.iter().any(|a| a.get_info().device_type == wgpu::DeviceType::DiscreteGpu);
    assert!(!kuat || a.device_type == wgpu::DeviceType::DiscreteGpu, "GPU terpisah tidak dipakai");
}

/// Issue #40: GPU hilang saat gambar pertama dikirim, dan egui-wgpu panik karena tidak mendapat staging buffer.
#[test]
fn gpu_hilang_saat_dibuka_pindah_ke_dx12() {
    let (_g, d) = giliran();
    assert_eq!(grafis::buka(&d, "1", None), None);
    let s = pengaturan();
    assert_ne!(s.instance_descriptor.backends, wgpu::Backends::DX12, "pembukaan normal tidak boleh berubah");
    let account = Arc::new(Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    let gpu = Arc::new(Mutex::new(None));
    let (g, e) = (gpu.clone(), d.clone());
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1360.0, 820.0)).with_max_steps(4000).wgpu_setup(WgpuSetup::CreateNew(s)).build_eframe(move |cc| {
        *g.lock().unwrap() = Some(cc.wgpu_render_state.as_ref().unwrap().device.clone());
        App::new(cc, Options { data: e.join("data"), cache: e.join("cache"), sound: false, open: vec![], update_key: kunci().1, account }).unwrap()
    });
    let gpu = gpu.lock().unwrap().take().unwrap();
    gpu.destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert!(catch_unwind(AssertUnwindSafe(|| h.render())).is_err(), "seharusnya panik");
    let pesan = grafis::berhenti().expect("masih dalam pembukaan");
    assert!(pesan.contains("DirectX 12"), "{pesan}");

    let t = log(&d);
    assert!(t.contains("renderer.rs") && t.contains("Failed to create staging buffer for index data"), "panik yang sama dengan #40: {t}");
    assert!(t.contains("GPU hilang"), "sebab paniknya: {t}");
    assert!(t.contains("tertutup saat dibuka dengan pilihan otomatis") && t.contains("berikutnya memakai DirectX 12"), "{t}");
    assert!(t.contains("perangkat: ") && t.contains("Windows 1"), "{t}");
    assert!(!t.contains("GPU belum diketahui"), "nama GPU sudah dikenal saat panik: {t}");
    tanpa_data_pribadi(&t);

    // Dibuka lagi: hanya DirectX 12, tanpa pesan kedua dan tanpa catatan kembar.
    assert_eq!(grafis::buka(&d, "1", None), None);
    assert_eq!(grafis::paksa(), Some(Jalur::Dx12));
    if std::env::var_os("WGPU_BACKEND").is_none() {
        assert_eq!(pengaturan().instance_descriptor.backends, wgpu::Backends::DX12);
    }
    grafis::selesai();
    assert_eq!(log(&d).matches("tertutup saat dibuka").count(), 1);
}

/// Bukan tes: dijalankan `mati_mendadak_mencatat_perangkat_dan_gpu` di proses lain.
#[test]
#[ignore]
fn anak_yang_mati_saat_dibuka() {
    let Some(d) = std::env::var_os("CANCUT_UJI_BUKA").map(PathBuf::from) else { return };
    grafis::buka(&d, "1", None);
    grafis::mulai(Jalur::Biasa);
    grafis::gpu("GPU Contoh 9000 (Vulkan)");
    std::process::exit(3);
}
/// Mati tanpa sempat mencatat apa pun: pembukaan berikutnya yang mencatatnya.
#[test]
fn mati_mendadak_mencatat_perangkat_dan_gpu() {
    let (_g, d) = giliran();
    let s = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "anak_yang_mati_saat_dibuka", "--ignored"]).env("CANCUT_UJI_BUKA", &d).output().unwrap().status;
    assert_eq!(s.code(), Some(3));
    let l = grafis::buka(&d, "1", None).expect("harus dilaporkan");
    assert_eq!(l.kini, Some(Jalur::Dx12));
    grafis::selesai();
    let t = log(&d);
    assert!(t.contains("GPU Contoh 9000 (Vulkan)") && t.contains("kali ini memakai DirectX 12"), "{t}");
    assert!(t.contains("perangkat: ") && t.contains("Windows 1"), "{t}");
    tanpa_data_pribadi(&t);
}

/// Gagal sebelum GPU dikenal: nama kartu grafis tetap ada, dari daftar driver Windows.
#[test]
fn gagal_sebelum_gpu_dikenal_tetap_menyebut_kartu_grafis() {
    let (_g, d) = giliran();
    let _ = std::fs::remove_file(d.join("log/grafis.json"));
    grafis::buka(&d, "1", None);
    grafis::mulai(Jalur::Biasa);
    grafis::berhenti();
    let t = log(&d);
    assert!(t.contains("GPU belum diketahui") && t.contains("driver grafis: "), "{t}");
    let p = sistem::perangkat();
    assert!(p.contains("Windows 1") && p.contains("build "), "{p}");
    tanpa_data_pribadi(&p);
}
