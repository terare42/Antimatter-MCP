<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · **Bahasa Indonesia** · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Memori permanen untuk Claude Code. Antimatter menyimpan setiap chat dalam satu arsip di komputermu sendiri dan memberi Claude alat untuk menemukan kembali isinya: chat sebelumnya, yang hilang dari chat saat ini karena peringkasan, keputusan, kesalahan yang sudah dipecahkan, serta skill, agen, dan server MCP yang sudah kamu pasang.

![Antimatter: the Decisions page (demo data)](app.png)

## Yang dilakukannya

- **Arsip.** Setiap chat Claude Code tersimpan sendiri. Setelah peringkasan, Claude tetap menemukan kata-kata persisnya.
- **Otak.** Setiap chat punya ringkasan pendek tentang tujuan, keputusan, dan keadaannya. Otak umum menyimpan hal yang berlaku di mana saja. Versi lama bisa dikembalikan.
- **Pencarian.** Memaklumi salah ketik, mengenal frasa persis dan kata yang tidak diinginkan, dan mencari di proyekmu yang lain kalau proyek ini tidak punya apa-apa.
- **Pelajaran dan keputusan.** Kesalahan yang sudah dipecahkan, dan keputusan beserta alasannya, muncul kembali saat diperlukan.
- **Lini masa dan pemakaian.** Apa yang terjadi pada hari apa, dan berapa token yang dipakai setiap proyek.
- **Perisai rahasia.** Kunci, token, dan kata sandi dikenali dari bentuknya dan disembunyikan sebelum disimpan.
- **Ringkas dan hapus.** Keluaran alat yang panjang bisa dipendekkan. Yang kamu hapus masuk ke Sampah, dan sebelum semuanya dihapus dibuat cadangan.
- **Gemini.** Claude bisa bertanya kepada Gemini, mengirim file kepadanya, dan membawa kembali file yang dibuatnya. Kamu masuk dengan akun Google-mu sendiri atau memakai kunci API-mu sendiri.
- **Cari skill.** `/antimatter-find-skilld` mencari skill yang cocok di skillsdirectory.com, memakainya, lalu menonaktifkannya lagi.
- **Aplikasi desktop.** Baca, cari, perbaiki, dan hapus yang diingat Claude, dalam 18 bahasa. Claude sendiri bisa memakai fungsi yang sama, lewat 35 alat.

## Yang tidak dilakukannya

Jendela konteks model tidak bertambah besar. Antimatter menyimpan teks di luar jendela, dan Claude membawa kembali bagian yang dibutuhkannya. "3 miliar token" adalah ukuran arsip yang menjadi sasaran rancangannya, bukan sesuatu yang dilihat model sekaligus.

## Baru di versi 2.2

- **Rem kesalahan.** Claude diperingatkan sebelum menjalankan lagi perintah yang dulu gagal, dan melihat solusinya bila ada.
- **Perawatan.** Menyarankan aturan saat kamu terus membuat koreksi yang sama, mengumpulkan pekerjaan yang tertunda, dan menampilkan catatan tentang file yang sudah dihapus atau catatan yang saling bertentangan. Tidak ada yang berubah sebelum kamu menyetujuinya.
- **Folder dan chat pribadi.** Yang kamu pilih tidak diarsipkan lagi sejak saat itu.
- **Periksa sebelum memasang.** Skill dan server MCP dipindai untuk mencari isi yang mencurigakan, dan kamu diberi tahu bila yang terpasang berubah. Pemindaian tidak bisa menangkap setiap bahaya.
- **Impor.** Memasukkan chat yang kamu unduh dari ChatGPT, claude.ai, dan Gemini.
- **Skill dari sebuah chat, dan ringkasan minggu ini** sebagai satu halaman yang bisa kamu bagikan.

## Baru di versi 2

- **Token jauh lebih sedikit.** Dalam uji kami pada satu arsip nyata, teks yang ditambahkan di awal sesi turun dari 3.008 menjadi 701 karakter, setelah pemadatan dari 7.068 menjadi 2.097, dan pada 25 pertanyaan dari 31.762 menjadi 12.198. Biayanya berkurang, tidak menjadi nol.
- **Ingatan yang lebih tenang.** Catatan lama hanya muncul bila cocok dengan pesan, dan tidak muncul bila `CLAUDE.md` milikmu sudah mengatakan hal yang sama.
- **Hubungkan semua.** Satu tombol menghubungkan semua aplikasi yang ditemukan.
- **Perbarui.** Satu tombol memeriksa, mengunduh, dan memasang.
- **Peta.** Menampilkan file dalam folder proyek dan keterkaitannya; Claude juga bisa menanyakannya.
- **Server MCP.** Cari di registri publik, lihat apa yang akan dijalankan, lalu tambahkan ke aplikasimu atau hapus.

## Instalasi

1. Unduh `Antimatter_2.2.0_x64-setup.exe` dari [Releases](https://github.com/terare42/Antimatter-MCP/releases) lalu jalankan.
2. Mulai sesi Claude Code baru.

Sudah selesai: penginstal menghubungkan setiap aplikasi yang didukung yang ditemukannya. Penginstal tidak ditandatangani dengan sertifikat berbayar, jadi Windows mungkin menampilkan peringatan.

Versi 2.2.0 dibuat untuk Windows 11. Tesnya juga lulus di Linux dan macOS, tetapi aplikasinya belum pernah dipakai di sana. Untuk keduanya kamu harus membangunnya sendiri.

## Yang diubah di komputermu

| Di mana | Apa |
|---|---|
| `~/.antimatter/` | arsip, cadangan, dan program |
| `~/.claude.json` | satu server MCP, `Antimatter` |
| `~/.claude/settings.json` | lima hook: awal sesi, setiap pesan, sebelum setiap perintah, alat yang gagal, peringkasan |
| `~/.claude/skills/` | dua skill: `antimatter` dan `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | satu blok bertanda yang menyuruh Claude memakai memori ini |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | masing-masing satu server MCP, kalau aplikasinya terpasang |

Isi lain dalam file-file itu tetap seperti semula. Hanya chat Claude Code yang diarsipkan otomatis; aplikasi lain bisa mencari, membaca, dan menambah catatan.

## Gemini

- **Dengan Google:** proses masuk dilakukan lewat program milik Google, [Antigravity CLI](https://antigravity.google/docs/cli), yang kamu instal sendiri. Antimatter tidak pernah melihat kata sandi atau token masukmu.
- **Dengan kunci API:** buat satu di [Google AI Studio](https://aistudio.google.com/apikey) lalu masukkan di aplikasi. Kunci disimpan di keychain sistemmu.

Google dapat memakai yang dikirim lewat akun pribadi dan paket API gratis untuk meningkatkan produknya, dan orang dapat membacanya. Jangan kirim file rahasia dengan cara itu.

File dari luar proyek yang terbuka baru dikirim ke Gemini setelah panggilan kedua yang dikonfirmasi, sehingga Claude dapat bertanya kepada Anda lebih dulu. Percakapan dengan Gemini disimpan terpisah di `~/.antimatter/gemini/`; perisai rahasia dan penghapusan semuanya tidak mencakupnya.

## Privasi

- Arsip tetap berada di komputermu. Antimatter memakai internet hanya untuk pembaruan, untuk mencari skill dan server MCP, dan untuk Gemini, dan hanya saat kamu atau Claude memintanya.
- Yang dicari dan dibaca Claude menjadi bagian dari percakapan dan dikirim ke model seperti teks lainnya.
- Perisai rahasia menangkap jenis rahasia yang umum, tidak semuanya.
- Arsip tidak dienkripsi. Siapa pun yang bisa membaca file-mu bisa membacanya.
- Menghapus tidak mengubah cadangan yang kamu buat sebelumnya atau file milik Claude Code sendiri. Ruang disk bebas saat Sampah dikosongkan.

## Perintah

| Perintah | |
|---|---|
| `antimatter install` | hubungkan ke Claude Code |
| `antimatter uninstall` | putuskan; arsip tetap ada |
| `antimatter apps` | aplikasi yang didukung, dan mana yang terhubung |
| `antimatter connect all` | hubungkan semua aplikasi yang ditemukan |
| `antimatter disconnect all` | lepaskan semua koneksi |
| `antimatter status` | ukuran dan keadaan arsip |

Programnya ada di `~/.antimatter/bin/antimatter`. Tulis aturanmu sendiri untuk Claude di `~/.antimatter/rules.md`; aturan itu didahulukan daripada aturan bawaan.

## Hapus instalasi

Copot Antimatter lewat pengaturan Windows. Koneksinya dilepas dan arsipnya tetap ada. Untuk menghapus arsip juga, hapus `~/.antimatter/`.

## Bangun sendiri

Kamu memerlukan [Rust](https://rustup.rs) 1.89 atau lebih baru, Python 3, dan [persyaratan Tauri 2](https://v2.tauri.app/start/prerequisites/). Untuk penginstal juga `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

Hasilnya ada di `dist/`. Selengkapnya untuk pengembang (dalam bahasa Inggris): [DEVELOPING.md](../DEVELOPING.md).

## Lisensi

MPL-2.0. Lihat [LICENSE](../LICENSE).
