# Cara memakai Agent AI

Agent AI mengedit video lewat perintah tertulis. Fitur ini tidak wajib, dan CanCut tidak menjual atau membagikan akses AI: Anda memakai langganan, API key, atau server milik sendiri. Tanda **(0.5.4 beta)** berarti belum ada di versi resmi 0.5.3.

## 1. Hubungkan AI

Buka tab **Agent AI** (di HP: **Asisten AI**), lalu pilih penyedianya.

| Pilihan | Yang dibutuhkan | Tersedia di |
|---|---|---|
| Claude Code atau Codex (langganan) | Programnya terpasang dan sudah login. Tanpa API key. | Windows |
| Anthropic, OpenAI, Gemini, OpenRouter | API key dari situs penyedia. Biaya dan batasnya mengikuti akun Anda di sana. | Windows, Android |
| Server lokal | Alamat Ollama, LM Studio, atau server lain yang kompatibel dengan OpenAI. API key boleh kosong. | Windows, Android |

**Memasang API key:** tempel di kolom **API key**, tekan **Simpan**, lalu isi **Model** atau pilih lewat **Muat daftar**. Kunci disimpan di Windows Credential Manager, atau terenkripsi oleh Android. Kunci tidak masuk ke file proyek. Jangan kirim kunci Anda ke siapa pun, termasuk di Discord dan GitHub.

## 2. Pilih cara kerja

- **Perintah langsung (0.5.4 beta):** untuk mengubah timeline yang sudah ada. Tulis satu permintaan, tekan **Kerjakan**, dan hasilnya langsung terlihat. Anda bisa melanjutkan dengan permintaan berikutnya.
- **Video utuh:** untuk membuat video dari bahan yang sudah diimpor. Tulis idenya, tekan **Buat naskah dan rencana**, periksa atau sunting rencananya, lalu tekan **Setujui dan kerjakan**. Sebelum disetujui, timeline tidak berubah.

Contoh perintah langsung: "Perkecil teks kedua", "Hapus jeda di detik 10", "Kenapa videonya tidak ada suara?"
Contoh ide video utuh: "Video 30 detik tentang liburan di pantai, tempo santai, judul di awal, musik pelan"

**Periksa proyek (0.5.4 beta)** mencari media hilang, suara mati, klip tertutup, celah, dan teks yang keluar layar. Pemeriksaan ini tidak memakai AI.

## 3. Jeda, hentikan, dan urungkan

- **Jeda (0.5.4 beta)** menahan agent sebelum langkah berikutnya sampai Anda menekan **Lanjutkan**.
- **Hentikan** mengakhiri pekerjaan. Hasil sejauh itu tetap ada di timeline.
- **Urungkan permintaan terakhir (0.5.4 beta)** atau **Urungkan semua hasil agent** mengembalikan timeline. Perubahan Anda sendiri sesudahnya bisa ikut diurungkan; tombol urungkan biasa mundur satu langkah saja.

## 4. Data yang dikirim

- **Selalu dikirim ke penyedia yang Anda pilih:** ide atau perintah, percakapannya, nama file, durasi, dan isi timeline selain teks subtitle.
- **Hanya bila Anda centang dan izinkan:** teks ucapan (termasuk teks subtitle), dan cuplikan gambar kecil dari video dan foto (dua per video). Cuplikan tidak tersedia lewat langganan.
- **Tidak pernah diunggah oleh Agent AI:** file video dan suara.

## 5. Masalah umum

- **"Belum terpasang" atau "belum login":** pasang atau buka Claude Code atau Codex, login, lalu pilih lagi di CanCut.
- **"Muat daftar" gagal pada Gemini (versi 0.5.3 sampai 0.5.4 beta 3):** ketik nama modelnya sendiri di kolom **Model**, atau pakai 0.5.4 beta 4 ke atas yang sudah memperbaikinya.
- **"Tidak bisa terhubung":** periksa internet. Untuk server lokal, pastikan servernya menyala dan alamatnya benar.
- **API key ditolak pada server lokal:** kunci hanya dikirim lewat `https://`, kecuali servernya ada di perangkat yang sama.
- **Tombol tidak bisa ditekan:** pastikan AI sudah terhubung, model terisi, dan permintaan sudah ditulis. Video utuh juga membutuhkan media yang sudah diimpor.
- **Hasilnya kurang tepat:** urungkan, lalu tulis lebih rinci, misalnya sebutkan klip dan detiknya.
