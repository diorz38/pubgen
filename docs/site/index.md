---
layout: home

hero:
  name: PubGen Studio
  text: Generator Publikasi Otomatis
  tagline: Aplikasi desktop untuk menyusun publikasi statistik dari Excel, CSV, dan naskah — impor sumber, susun kartu halaman, terbitkan .pubgen + PDF/EPUB/HTML, lalu rapikan halaman apa pun di kanvas DesignCraft.
  actions:
    - theme: brand
      text: Mulai Belajar
      link: /guide/01-pengenalan
    - theme: alt
      text: Tutorial Praktis
      link: /guide/13-tutorial
    - theme: alt
      text: GitHub
      link: https://github.com/diorz38/pubgen

features:
  - icon: 🔀
    title: Ruang Kerja — DesignCraft, Orchestrator, Workbook & Add-ons Maker
    details: Satu aplikasi, tiga ruang kerja utama plus studio Add-ons Maker. Orchestrator menyusun kartu halaman dan menerbitkan publikasi; Workbook mengedit tabel, grafik, data sampul, dan naskah langsung di dalam proyek .pubgen; DesignCraft membuka kanvas tata letak penuh untuk sentuhan akhir; Add-ons Maker membuat dan mengemas paket .pgsaddon. Beralih lewat dropdown mode di bilah atas atau Ctrl+1…Ctrl+4.
  - icon: 🧩
    title: Add-ons, Market & Maker
    details: Pasang paket .pgsaddon dari file lokal atau katalog Market daring (filter kategori, Free/Paid, status, perbarui massal, pratinjau, verifikasi SHA-256), lalu buat profil, templat sampul, tema, peta, glosarium, dan preset AI sendiri lewat Add-ons Maker atau CLI.
  - icon: 📗
    title: Buku Kerja Bawaan (Content Workbook)
    details: Tidak lagi bergantung pada file Excel dan RTF yang terpisah — seluruh data tabel, grafik, info sampul, dan naskah disimpan langsung di dalam paket .pubgen. Dilengkapi tab lembar kerja bergaya Excel, editor naskah siap pakai (Judul, Subjudul, Bahasa Indonesia & Inggris, impor .rtf), dan tombol sinkronisasi ke kartu halaman tanpa menghapus pengaturan yang sudah Anda buat.
  - icon: 🗂️
    title: Alur Kartu Publikasi
    details: Sumber diimpor menjadi kartu halaman — Sampul, Paragraf, Grafik, Peta Tematik, Tabel, Gambar, Daftar Isi, Pembatas — di tab Struktur Halaman, lengkap dengan QA Preflight, Visual Live Preview, dan Log Eksekusi.
  - icon: ⚡
    title: Generate Satu Klik
    details: Susun kartu, lalu tekan Generate Publikasi atau Generate & Rilis PDF. Bila kanvas sudah pernah diedit manual, Konfirmasi Kompilasi Ulang menawarkan simpan versi baru, timpa, atau batal — tidak ada perubahan yang hilang diam-diam.
  - icon: 📦
    title: Satu Berkas Proyek (.pubgen)
    details: Informasi sampul, buku kerja isi, data tabel dan naskah, gambar, daftar istilah, memori terjemahan, serta hasil tata letak tersimpan dalam satu file .pubgen yang mudah dipindahkan dan bisa dibuka kembali persis di titik terakhir.
  - icon: 📗
    title: Sampul Instan
    details: Sampul korporat eksekutif lengkap dengan geometri modern, bayangan lembut, foto terpotong rapi, dan tipografi resmi — depan, dalam, dan belakang, dengan 19 gaya vektor plus sampul AI Base.
  - icon: 📊
    title: Tabel Standar Penerbitan
    details: Format tabel baku BPS — booktabs, header bertingkat, penomoran kolom resmi, penyorotan baris Jumlah/Total otomatis.
  - icon: 📈
    title: Grafik Vektor
    details: Dua belas arketipe grafik asli yang bisa diedit — batang, batang bertumpuk 100%, garis halus, kombinasi dua sumbu, piramida penduduk, gauge, hingga peta GeoJSON.
  - icon: 🌐
    title: Dwi Bahasa & Terjemahan AI
    details: Keluaran Indonesia–Inggris aktif secara bawaan; profil BRS mematikannya. Terjemahan AI opsional lewat Groq, server lokal, layanan AI kompatibel OpenAI, atau Simentor Managed (@bps.go.id), dengan draf yang bisa Anda periksa dulu di tab Ulasan Terjemahan.
  - icon: ✅
    title: Audit Mutu
    details: Pemeriksaan otomatis sebelum cetak untuk mendeteksi teks terpotong, sumber kosong, nomor tabel/grafik loncat, kelengkapan teks Inggris, ketajaman gambar, area potong (bleed), dan lipatan jilid (spine).
---

## Antarmuka PubGen Studio

Satu jendela, tiga ruang kerja utama — **Orchestrator**, **Workbook**, dan **DesignCraft** — ditambah studio **Add-ons Maker**. **Orchestrator** adalah beranda dan ruang utama untuk menyusun publikasi: impor buku kerja atau buka proyek `.pubgen`, pilih profil, lalu periksa kartu halaman sebelum diterbitkan. Mode **Workbook** dipakai untuk mengedit isi tabel, grafik, dan naskah langsung di dalam proyek sebelum disinkronkan ke kartu halaman. **Add-ons Maker** dipakai untuk membuat dan mengemas paket `.pgsaddon`; pindah mode lewat dropdown di kiri bilah atas atau `Ctrl+1`…`Ctrl+4`. Lihat panduan [Buku Kerja Isi (Content Workbook)](/guide/16-workbook) dan [Add-ons & Market](/guide/17-addons).

![Beranda Orchestrator PubGen Studio: dropdown mode, kartu profil publikasi, dan daftar dokumen terakhir](../images/pgs-orchestrator-home.png)

*Beranda **Orchestrator** — kartu profil BPS DDA, BPS BRS, General, dan BPS General Report membuka Studio dengan profil tersebut; paket terakhir muncul di daftar Recent Opened Documents. Profil BRS dipakai lewat add-on Market `bps_brs`.*

![Studio Orchestrator: daftar kartu halaman, strip QA Preflight, dan dock Sumber & Konten](../images/pgs-orchestrator-workspace.png)

*Studio **Orchestrator** — kartu halaman di tab **Struktur Halaman**, strip **Daftar Periksa Mutu (QA Preflight)**, dan dock kanan **Sumber & Konten**. Tombol **Generate Publikasi** dan **Generate & Rilis PDF** ada di tab dock **Profil & Eksekusi**.*

Mulai dari [pengenalan PGS dan ruang kerjanya](/guide/01-pengenalan), ikuti [tutorial praktis](/guide/13-tutorial), pelajari [Add-ons & Market](/guide/17-addons), atau lihat [glosarium istilah](/guide/18-glosarium) jika menemui istilah yang belum akrab.
