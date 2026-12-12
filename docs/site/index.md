---
layout: home

hero:
  name: PubGen Studio
  text: Generator Publikasi Otomatis
  tagline: Aplikasi desktop untuk menyusun publikasi statistik dari Excel, CSV, dan naskah — impor sumber, susun kartu halaman, terbitkan .pubgen + PDF, lalu rapikan halaman apa pun di kanvas DesignCraft.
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
    title: Tiga Ruang Kerja — DesignCraft, Orchestrator & Workbook
    details: Satu aplikasi, tiga ruang kerja. Orchestrator menyusun kartu publikasi dan menerbitkan PDF; Workbook menyunting tabel, grafik, metadata sampul, dan naskah WYSIWYG secara native di dalam paket .pubgen; DesignCraft membuka kanvas tata letak penuh. Beralih lewat pil mode di bilah atas.
  - icon: 📗
    title: Content Workbook Native
    details: Pengganti berkas .xlsx dan .rtf eksternal yang tersimpan di workbook.json dalam paket .pubgen. Dilengkapi strip tab sheet bergaya Excel (CoverMeta, Table, Chart, RichDoc), editor naskah WYSIWYG (Body, Heading 1–3, toggle ID | EN, impor .rtf), serta Sync Workbook -> Cards non-destruktif.
  - icon: 🗂️
    title: Alur Kartu Publikasi
    details: Sumber diimpor menjadi kartu halaman — Sampul, Paragraf, Grafik, Peta Tematik, Tabel, Gambar, Daftar Isi, Pembatas — di tab Struktur Halaman, lengkap dengan QA Preflight, Visual Live Preview, dan Log Eksekusi.
  - icon: ⚡
    title: Generate Satu Klik
    details: Susun kartu, lalu tekan Generate Publikasi atau Generate & Rilis PDF. Bila kanvas sudah pernah diedit manual, Konfirmasi Kompilasi Ulang menawarkan simpan versi baru, timpa, atau batal — tidak ada perubahan yang hilang diam-diam.
  - icon: 📦
    title: Satu Berkas Proyek (.pubgen)
    details: Metadata, Content Workbook (workbook.json), sumber CSV/RTF, aset, glosarium, memori terjemahan, dan tata letak hasil kompilasi tersimpan dalam satu paket .pubgen yang portabel dan bisa dibuka kembali persis di titik terakhir.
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
    details: Keluaran Indonesia–Inggris aktif secara bawaan; profil BRS mematikannya. Terjemahan AI opsional lewat Groq, endpoint kustom, server lokal, atau Simentor Managed, dengan draf yang diulas di tab Translation Review.
  - icon: ✅
    title: Audit Mutu
    details: Preflight statistik memeriksa sel terpotong, sumber hilang, nomor loncat, kesetaraan dwibahasa, DPI gambar, spine, dan bleed.
---

## Antarmuka PubGen Studio

Satu jendela, tiga mode. **Orchestrator** adalah beranda dan ruang kerja publikasi: impor buku kerja atau buka paket `.pubgen`, pilih profil, lalu periksa kartu halaman sebelum diterbitkan. Mode **Workbook** menyunting isi tabel, grafik, dan naskah secara native sebelum disinkronkan ke kartu. Lihat panduan [Content Workbook](/guide/16-workbook).

![Beranda Orchestrator PubGen Studio: pil mode, kartu profil publikasi, dan daftar dokumen terakhir](../images/pgs-orchestrator-home.png)

*Beranda **Orchestrator** — kartu profil BPS DDA, BPS BRS, dan General membuka Studio dengan profil tersebut; paket terakhir muncul di daftar Recent Opened Documents.*

![Studio Orchestrator: daftar kartu halaman, strip QA Preflight, dan dock Sumber & Konten](../images/pgs-orchestrator-workspace.png)

*Studio **Orchestrator** — kartu halaman di tab **Struktur Halaman**, strip **Daftar Periksa Mutu (QA Preflight)**, dan dock kanan **Sumber & Konten**. Tombol **Generate Publikasi** dan **Generate & Rilis PDF** ada di tab dock **Profil & Eksekusi**.*

Mulai dari [pengenalan PGS dan kedua modenya](/guide/01-pengenalan), atau langsung ikuti [tutorial praktis](/guide/13-tutorial).
