# Peta jalan macOS dan iOS

Ditulis 31 Desember 2026. Ini rencana, bukan janji rilis. Belum ada satu baris kode pun untuk Apple di `main`, dan belum ada yang dicoba di Mac atau iPhone oleh kami.

Tanda yang dipakai: **[terbukti]** sudah dilihat atau dijalankan, **[dokumen]** tertulis di dokumen resmi, **[klaim PR]** ditulis pembuat PR dan belum kami ulangi, **[dugaan]** perlu dibuktikan dulu.

## Ringkasan

1. **macOS dulu.** Sebagian besar pekerjaannya sudah ada di [PR #6](https://github.com/thumanggors/cancut/pull/6). Yang kurang: paket yang bisa diunduh, tanda tangan, tes otomatis, dan percobaan di Mac sungguhan.
2. **iOS sesudahnya, dan mulai dari percobaan kecil.** Ada dua penghalang yang bisa menghentikannya: CanCut menjalankan FFmpeg sebagai program terpisah, dan lisensi GPL-3.0 bermasalah dengan aturan App Store. Keduanya harus dijawab sebelum menulis antarmuka.

## Yang bisa dipakai ulang

| Bagian | macOS | iOS |
|---|---|---|
| Timeline, proyek, urungkan, keyframe (`model`, `commands`, `scene`) | langsung | langsung |
| Mesin gambar (`compositor`, `scene`, shader) | lewat Metal; pustaka wgpu mendukung Metal di macOS dan iOS [dokumen] | sama, tetapi batas memori iPhone perlu diukur [dugaan] |
| Antarmuka laptop (`src/ui`) | langsung; nama tombol Ctrl menjadi Cmd (ada di PR #6) | tidak |
| Antarmuka HP (`src/ui/ponsel.rs`) | tidak | dasar yang baik; tepi layar, papan ketik, dan gestur kembali harus disesuaikan |
| Bagian khusus sistem (`src/sistem/`) | ada di PR #6 (`macos.rs`, 247 baris) | tulis baru, setara `android.rs` ditambah bagian Java-nya |
| Baca, potong, dan simpan video (FFmpeg) | program terpisah, seperti di Windows | **tulis ulang**, lihat di bawah |
| Subtitle otomatis (whisper) | program terpisah | **tulis ulang** menjadi pustaka di dalam aplikasi |
| Agent AI lewat program langganan (Claude Code, Codex) | bisa | tidak ada; hanya lewat API key, seperti di Android |

## Hubungan dengan PR #6

Pembuatnya K4ZED, masih terbuka, ditandai siap ditinjau 30 Desember 2026, dan sudah setuju GPL-3.0.

**Isinya:** folder data, jendela pilih file, Keychain untuk API key, suara dari perintah `say`, ekspor lewat VideoToolbox (chip video Apple) dengan cadangan CPU, dan perbaikan untuk FFmpeg 9.1.

**Yang sudah diuji [klaim PR]:** 94 tes lulus di Mac Intel (macOS 15.7) dan di Apple Silicon lewat GitHub Actions; impor, putar, dan ekspor 1080p dicoba dengan tangan di Mac Intel.

**Yang diakui belum diuji:** kompilasi Android sesudah perubahannya, sebagian tes Windows, Apple Silicon dengan tangan, dan rekaman mikrofon. Pembuatnya juga menduga Cmd+Q saat ekspor menutup aplikasi tanpa bertanya.

**Bentrok [terbukti]:** salinan PR di komputer ini dicoba pasang (tanpa mengubah apa pun) ke kode sekarang. Lima file menolak: `Cargo.toml`, `src/main.rs`, `src/ui/jobs.rs`, `src/ui/mod.rs`, dan `src/ui/timeline.rs`. Jadi PR ini perlu disesuaikan dulu, bukan langsung digabung.

**Yang perlu ditambahkan ke PR itu** karena kodenya lebih baru: `papan_klip` dan `perangkat` di `src/sistem/`, suara Gemini, Kirim ke CapCut (lokasi folder CapCut di Mac belum diketahui), warna aksen, scopes, dan outro.

**Yang harus diperiksa kalimat demi kalimat:** `src/sistem/mod.rs`, `src/export.rs`, `src/update.rs`, dan `src/ui/updates.rs`, karena berpengaruh ke pengguna Windows dan Android.

## Urutan macOS

| Fase | Yang dikerjakan | Selesai bila | Besarnya |
|---|---|---|---|
| M0 | Pemilik memutuskan: siapa yang punya Mac untuk mencoba, dan apakah biaya Apple dibayar | Ada nama dan jawaban | keputusan |
| M1 | PR #6 disesuaikan dengan `main`; tes Windows dan Android dijalankan lengkap | Semua tes lama tetap lulus, Android tetap terkompilasi | sedang |
| M2 | Tes otomatis di GitHub Actions, Apple Silicon dan Intel, **tanpa rilis** | Tes lulus di keduanya | kecil |
| M3 | Paket `.app` dan `.dmg` berisi FFmpeg, whisper, dan model; `LISENSI.md` dilengkapi | Terpasang di Mac yang tidak punya Homebrew | sedang |
| M4 | Tanda tangan dan notarisasi | Terbuka di Mac lain tanpa peringatan | kecil, setelah akun ada |
| M5 | Beta tertutup: impor, putar 4K, ekspor, mikrofon, Cmd+Q saat ekspor, tidur dan bangun | Daftar uji lulus di Mac Intel dan Apple Silicon | sedang |
| M6 | Pembaruan lewat pengumuman, lalu rilis | Versi lama menemukan versi baru | kecil |

Kerjakan setelah Linux, sesuai urutan di `PROGRES.md`: PR #6 dan PR Linux menyentuh file yang sama, jadi yang kedua harus menyesuaikan diri.

## Urutan iOS

| Fase | Yang dikerjakan | Selesai bila | Besarnya |
|---|---|---|---|
| I0 | Jawab lisensi: apakah semua pemegang hak cipta setuju memberi izin tambahan untuk App Store | Ada jawaban tertulis | keputusan |
| I1 | Purwarupa sekali pakai: jendela egui dan satu gambar dari mesin gambar di iPhone | Tampil dan bisa disentuh di iPhone sungguhan | kecil, hasilnya menentukan |
| I2 | FFmpeg sebagai pustaka di dalam aplikasi, atau diganti AVFoundation dan VideoToolbox | Impor, putar, dan ekspor satu video tanpa program terpisah | **besar** |
| I3 | `src/sistem/ios.rs`: galeri foto, izin, Keychain, suara, papan klip, bagikan, audio, latar belakang | Setara daftar fungsi di `android.rs` | besar |
| I4 | Antarmuka: tepi layar, papan ketik, gestur, ukuran iPad, pedoman antarmuka Apple | Dicoba di iPhone kecil, iPhone besar, dan iPad | sedang |
| I5 | TestFlight, lalu peninjauan App Store | Lolos peninjauan | tidak bisa dipastikan |

Berhenti di I0 atau I1 bila jawabannya tidak. Tidak ada pekerjaan yang terbuang karena belum ada kode yang masuk ke `main`.

## Risiko

**1. FFmpeg di iOS (paling berat).** CanCut memanggil `ffmpeg` atau `ffprobe` di 10 file (`media`, `export`, `derive`, `ubah`, `record`, `speech`, `tts`, `pustaka`, `capcut`, `ui/home`) **[terbukti]**. Sejauh yang kami tahu, aplikasi iOS tidak bisa menjalankan program lain, jadi cara ini tidak bisa dibawa **[dugaan kuat; buktikan di I1]**. Aturan peninjauan Apple 2.5.2 juga melarang aplikasi mengunduh atau menjalankan kode yang mengubah fiturnya **[dokumen]**.
   Jalan yang disarankan: satukan semua panggilan itu di satu lapisan kecil lebih dulu. Itu berguna juga untuk Windows dan Android, dan bisa diuji tanpa Mac.

**2. GPL-3.0 dan App Store.** Free Software Foundation menyatakan syarat App Store menambah batasan yang tidak diizinkan GPL, untuk semua versinya **[dokumen, tulisan tahun 2010]**. Perjanjian standar Apple yang sekarang masih melarang membagikan ulang aplikasi **[dokumen]**. Jalan keluarnya: izin tambahan tertulis dari semua kontributor, **dan** FFmpeg yang dibangun tanpa bagian GPL (libx264 termasuk GPL). Ini perlu pendapat orang yang paham hukum lisensi. macOS lewat unduhan sendiri tidak terkena masalah ini.

**3. Biaya dan tanda tangan.** Apple Developer Program 99 dolar AS per tahun **[dokumen]**. Tanpa itu, aplikasi iPhone hanya bisa dipasang di perangkat sendiri dan kedaluwarsa setelah 7 hari **[dokumen]**, dan sertifikat Developer ID untuk Mac tidak bisa dibuat **[dokumen]**. Mac tetap bisa membuka aplikasi tanpa notarisasi, tetapi penggunanya harus melewati peringatan keamanan **[dugaan; coba di M3]**.

**4. Tidak ada perangkat.** Pengembangan sekarang hanya di Windows. Mesin macOS di GitHub Actions gratis untuk repo publik, dengan pilihan Apple Silicon dan Intel **[dokumen]**, tetapi tidak menggantikan mencoba dengan tangan: suara, mikrofon, dan kelancaran pratinjau harus dicoba orang.

**5. Beban perawatan.** Setiap fitur baru harus diuji di satu atau dua sistem lagi. Karena push ke `main` langsung menjadi rilis untuk semua pengguna, tes Mac tidak boleh menahan atau mengubah rilis Windows dan Android sampai M6.

**6. Ukuran mesin gambar di iPhone.** Belum diketahui apakah semua shader tersusun cepat di Metal. Pengalaman dengan GPU PowerVR di Android menunjukkan hal seperti ini harus diuji di perangkat asli, bukan disimpulkan.

## Syarat toko yang berlaku sekarang

- Unggahan iOS harus dibuat dengan Xcode 26 ke atas dan SDK iOS 26, sejak 28 April 2026.
- Aplikasi iOS harus menargetkan iOS 13 ke atas, sejak 9 September 2026.

Baca ulang sebelum I1, karena Apple mengubahnya tiap tahun.

## Keputusan yang menunggu pemilik

1. Apakah macOS dikerjakan setelah Linux?
2. Siapa yang mencoba di Mac Intel dan Apple Silicon?
3. Apakah 99 dolar AS per tahun dibayar, dan mulai kapan? Baru perlu di M4.
4. Untuk iOS: bersediakah meminta izin tambahan lisensi dari semua kontributor?

## Sumber

- PR #6: https://github.com/thumanggors/cancut/pull/6
- Keanggotaan Apple: https://developer.apple.com/programs/ dan https://developer.apple.com/support/compare-memberships/
- Developer ID: https://developer.apple.com/help/account/certificates/create-developer-id-certificates
- Syarat unggah: https://developer.apple.com/news/upcoming-requirements/
- Pedoman peninjauan: https://developer.apple.com/app-store/review/guidelines/
- Perjanjian standar: https://www.apple.com/legal/internet-services/itunes/dev/stdeula/
- FSF tentang App Store: https://www.fsf.org/blogs/licensing/more-about-the-app-store-gpl-enforcement
- Mesin GitHub Actions: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- wgpu: https://docs.rs/wgpu/latest/wgpu/

Halaman Apple tentang wajib tidaknya notarisasi tidak terbaca saat dokumen ini ditulis, jadi periksa lagi sebelum M4: https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
