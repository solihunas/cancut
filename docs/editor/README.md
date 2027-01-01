# CanCut Web × IPI

Versi web awal untuk fork [solihunas/cancut](https://github.com/solihunas/cancut), dari proyek [CanCut oleh Vexana Digital](https://github.com/thumanggors/cancut).

Ini implementasi editor browser tersendiri. Kode Rust/FFmpeg aplikasi native tidak dijalankan di browser. Fitur AI, transisi, keyframe, dan fitur native lainnya belum dipindahkan.

## Fitur yang tersedia

- Impor maksimal 30 video lokal, susun urutan, dan gabungkan.
- Potong bagian mulai/selesai per klip, atur kecepatan dan volume.
- Rasio 9:16, 16:9, 1:1, 4:5, atau rasio klip pertama; contain/cover.
- Satu overlay teks dengan warna, ukuran, posisi, dan latar.
- Filter sederhana, resolusi 720p/1080p, preview, dan seek.
- Ekspor lokal lewat Canvas + MediaRecorder + Web Audio; MP4 jika didukung, WebM sebagai alternatif.
- Contoh animasi tanpa suara yang dibuat dari bentuk geometris untuk mencoba editor tanpa mengunggah media.

## Batasan

Ekspor berlangsung menurut durasi pemutaran. Tab harus tetap terbuka dan terlihat; ekspor dihentikan jika tab disembunyikan. Kelancaran, dukungan codec, audio, dan format keluaran bergantung browser/perangkat. MP4 tidak dijamin di setiap browser. Berkas proyek tidak disimpan setelah tab ditutup atau dimuat ulang. Video tidak dikirim ke server. Belum merupakan pengganti lengkap CapCut atau CanCut native.

## Pengembangan

Sumber statis berada di direktori ini; tidak ada ketergantungan jaringan atau paket runtime. Sajikan direktori ini lewat HTTP/HTTPS. Jalankan `npm test` untuk menguji pemetaan trim/kecepatan, dimensi, dan pemilihan format; `npm run check` untuk pemeriksaan sintaks. Pengujian tersebut tidak menggantikan pengujian ekspor pada perangkat pengguna.

Lisensi GPL-3.0-only. Atribusi dan lisensi CanCut asli tetap dipertahankan. Lihat `LICENSE.txt`.
