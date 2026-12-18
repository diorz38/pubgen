# Pubgen: Generator Publikasi Otomatis — Panduan Lengkap Pengguna

> **Selamat datang di Pubgen!** Panduan ini disusun khusus untuk penyusun publikasi, staf statistik, desainer tata letak, dan pengelola dokumen kelembagaan (seperti BPS dan instansi pemerintah/swasta). Seluruh fitur, opsi, dan alur kerja di menu **Pubgen** dijelaskan secara rinci dengan bahasa yang mudah dipahami oleh pengguna umum.

---

## Daftar Isi
1. [Apa itu Pubgen?](#1-apa-itu-pubgen)
2. [Menemukan Pubgen di DesignCraft](#2-menemukan-pubgen-di-designcraft)
   - [Panel PubGen](#panel-pubgen)
   - [Beralih ke menu DesignCraft](#beralih-ke-menu-designcraft)
   - [Tombol Mode Dwi Bahasa (Single Lang / Dual Lang)](#tombol-mode-dwi-bahasa-single-lang--dual-lang)
3. [Bagian 1: Publication Cover (Pembuat Halaman Sampul Otomatis)](#3-bagian-1-publication-cover-pembuat-halaman-sampul-otomatis)
   - [Ikhtisar & Posisi Halaman](#ikhtisar--posisi-halaman)
   - [13 Gaya Sampul Eksekutif](#13-gaya-sampul-eksekutif)
   - [Pratinjau Thumbnail Hover](#pratinjau-thumbnail-hover)
   - [Tema Warna & Kustomisasi Palet](#tema-warna--kustomisasi-palet)
   - [Metadata & Isian Informasi Publikasi](#metadata--isian-informasi-publikasi)
   - [Pemilih Gambar Kustom & Logo](#pemilih-gambar-kustom--logo)
   - [Membuat Halaman Sampul](#membuat-halaman-sampul)
4. [Bagian 2: Page from CSV / Excel (Otomasi Pembuatan Halaman & Bab)](#4-bagian-2-page-from-csv--excel-otomasi-pembuatan-halaman--bab)
   - [Cara Kerja](#cara-kerja)
   - [Format Berkas Input (CSV & Excel)](#format-berkas-input-csv--excel)
   - [Pemetaan Kolom (Type, Number, Title)](#pemetaan-kolom-type-number-title)
   - [Preset Tata Letak (Layout Presets)](#preset-tata-letak-layout-presets)
   - [Cakupan Data & Penempatan Halaman](#cakupan-data--penempatan-halaman)
   - [Menyisipkan Tabel Otomatis dari Kolom 'file'](#menyisipkan-tabel-otomatis-dari-kolom-file)
5. [Bagian 3: Table from CSV / Excel (Pembuat Tabel Statistik Siap Cetak)](#5-bagian-3-table-from-csv--excel-pembuat-tabel-statistik-siap-cetak)
   - [Cara Kerja](#cara-kerja-1)
   - [Opsi Header & Header Bertingkat (Stacked Headers)](#opsi-header--header-bertingkat-stacked-headers)
   - [Baris Nomor Kolom: (1), (2), (3)...](#baris-nomor-kolom-1-2-3)
   - [Baris Footer Tabel & Catatan Sumber Otomatis](#baris-footer-tabel--catatan-sumber-otomatis)
   - [Aturan Kondisi (Condition Rules: Penyorotan Otomatis Baris Jumlah/Total)](#aturan-kondisi-condition-rules-penyorotan-otomatis-baris-jumlahtotal)
   - [Gaya Garis Tabel (Booktabs Horizontal, Navy, Grid)](#gaya-garis-tabel)
   - [Mode Penempatan Tabel (At Page, New Frame, At Cursor)](#mode-penempatan-tabel)
   - [Berkas Excel Multi-Sheet & Ekspor Arsip ZIP](#berkas-excel-multi-sheet--ekspor-arsip-zip)
6. [Bagian 4: Utilitas Halaman & Tata Letak](#6-bagian-4-utilitas-halaman--tata-letak)
   - [Sakelar Halaman Tunggal vs Halaman Ganda (Facing Pages)](#sakelar-halaman-tunggal-vs-halaman-ganda-facing-pages)
   - [Menambah Halaman Kosong (Add Blank Page)](#menambah-halaman-kosong-add-blank-page)
   - [Daftar Isi Otomatis (Add TOC / Rebuild TOC)](#daftar-isi-otomatis-add-toc--rebuild-toc)
   - [Impor Cerita Teks RTF (Page from RTF)](#impor-cerita-teks-rtf-page-from-rtf)
   - [Menyisipkan Gambar (Page from Image: Objek vs Latar Belakang Penuh)](#menyisipkan-gambar-page-from-image-objek-vs-latar-belakang-penuh)
   - [Penomoran Ulang Halaman & Seksi (Romawi vs Arab)](#penomoran-ulang-halaman--seksi-romawi-vs-arab)
7. [Master Excel: Satu Buku Kerja Menjadi Halaman Jadi](#7-master-excel-satu-buku-kerja-menjadi-halaman-jadi)
   - [Sheet menjadi apa](#sheet-menjadi-apa)
8. [Grafik Vektor & Infografis Statistik](#8-grafik-vektor--infografis-statistik)
   - [Sembilan arketipe](#sembilan-arketipe)
   - [Yang ditanyakan dialog grafik](#yang-ditanyakan-dialog-grafik)
   - [Grafik dari Excel](#grafik-dari-excel)
9. [Header & Footer Setup](#9-header--footer-setup)
10. [Publication Compiler (Pengikat Multi-Bab)](#10-publication-compiler-pengikat-multi-bab)
    - [Manifest](#manifest)
    - [Urutan kerja satu kompilasi](#urutan-kerja-satu-kompilasi)
11. [Audit Publication (Preflight QA)](#11-audit-publication-preflight-qa)
12. [Publication Profiles (Profil Publikasi)](#12-publication-profiles-profil-publikasi)
13. [Terjemahan AI & Memori Terminologi](#13-terjemahan-ai--memori-terminologi)
    - [Penyiapan](#penyiapan)
    - [Lembar Kerja Terjemahan (sebelum kompilasi)](#lembar-kerja-terjemahan-sebelum-kompilasi)
    - [Yang diterjemahkan (per jenis kartu)](#yang-diterjemahkan-per-jenis-kartu)
    - [Gerbang ulasan](#gerbang-ulasan)
    - [Memori terjemahan](#memori-terjemahan)
    - [Angka, penyamaran, dan glosarium](#angka-penyamaran-dan-glosarium)
    - [Menerjemahkan halaman](#menerjemahkan-halaman)
    - [Memori terminologi](#memori-terminologi)
    - [Terjemahan tanpa antarmuka dengan pgs-cli](#terjemahan-tanpa-antarmuka-dengan-pgs-cli)
    - [Batasan yang perlu diketahui](#batasan-yang-perlu-diketahui)
14. [Tutorial Praktis Langkah demi Langkah](#14-tutorial-praktis-langkah-demi-langkah)
    - [Tutorial 1: Menyusun Publikasi Lengkap dalam 3 Menit](#tutorial-1-menyusun-publikasi-lengkap-dalam-3-menit)
    - [Tutorial 2: Mendesain Sampul Kustom dengan Foto & Warna Sendiri](#tutorial-2-mendesain-sampul-kustom-dengan-foto--warna-sendiri)
    - [Tutorial 3: Memformat Tabel Statistik Kompleks dari Excel](#tutorial-3-memformat-tabel-statistik-kompleks-dari-excel)
    - [Tutorial 4: Mengompilasi Seluruh Publikasi dari Satu Manifest](#tutorial-4-mengompilasi-seluruh-publikasi-dari-satu-manifest)
15. [Tanya Jawab (FAQ) & Panduan Mengatasi Kendala](#15-tanya-jawab-faq--panduan-mengatasi-kendala)
16. [Yang Baru di Build Ini (0.15.2-pubgen.0.8.2)](#16-yang-baru-di-build-ini-0152-pubgen082)
## 1. Apa itu Pubgen?

**Pubgen** (*Publication Generator*) adalah modul otomasi tata letak yang terpasang langsung di dalam DesignCraft.

Dalam aplikasi tata letak konvensional (seperti Adobe InDesign atau QuarkXPress), pembuatan publikasi statistik setebal ratusan halaman (seperti buku *Kecamatan Dalam Angka*, *Kabupaten Dalam Angka*, atau Laporan Tahunan) menuntut ratusan langkah manual yang memakan waktu: menggambar kotak teks satu per satu, mengatur gaya judul, merapikan batas tabel, memasukkan logo, dan menyusun titik-titik daftar isi.

Pubgen mengotomatiskan seluruh alur kerja tersebut:
- **Sampul Instan**: Membangun sampul korporat eksekutif lengkap dengan geometri modern, bayangan lembut, foto terpotong rapi, dan tipografi resmi — depan, dalam, dan belakang.
- **Halaman Otomatis**: Membaca daftar bab atau tabel dari Excel/CSV dan menyusun puluhan halaman rapi dalam hitungan detik.
- **Tabel Standar Penerbitan**: Memformat tabel data mengikuti standar baku BPS (garis horizontal tipis-tebal *booktabs*, header bertingkat, penomoran kolom resmi, serta penyorotan baris Jumlah/Total secara otomatis).
- **Grafik Vektor**: Mengubah sheet `CXX_XX` (atau tabel yang sudah ada) menjadi grafik asli yang bisa diedit — sembilan arketipe, dari batang dan garis sampai piramida penduduk, gauge, dan peta GeoJSON.
- **Buku Satu Tombol**: Satu buku kerja Master Excel menghasilkan halaman, tabel, grafik, dan sampul sekaligus; Publication Compiler menyatukan banyak buku kerja bab menjadi satu dokumen dari satu manifest.
- **Audit Mutu**: Preflight statistik memeriksa sel tabel terpotong, sumber yang hilang, nomor tabel yang loncat, kesetaraan dwibahasa, DPI gambar, dan — untuk cetak — spine serta bleed, dengan baris yang bisa diklik.
- **Profil & Terminologi**: Profil publikasi mengganti perutean sheet, penamaan, geometri, dan gaya tabel; glosarium yang bisa diedit menjaga terjemahan AI memakai istilah statistik resmi.
- **Alat Editorial Praktis**: Memudahkan pengelolaan halaman bolak-balik (ganda), penomoran angka Romawi dan Arab, header dan footer, pengaliran teks dokumen RTF, serta peremajaan Daftar Isi secara dinamis.

---

## 2. Menemukan Pubgen di DesignCraft

Pubgen berada di **bilah menu**. Bila Pubgen aktif — kondisi bawaan — bilah menu mempertahankan seluruh menu bawaan DesignCraft dan menambahkan **Publication**, **Publication Tools**, serta **Shortcut** sebelum **Help**:

```
+-----------------------------------------------------------------------------------------------------------+
|  File  Edit  Layout  Type  Object  Table  View  Window  Publication  Publication Tools  Shortcut  Help |
+-----------------------------------------------------------------------------------------------------------+
```

| Menu | Isinya |
|---|---|
| **File … Window** | Menu bawaan DesignCraft, tidak berubah. |
| **Publication** | Alur pembuatan publikasi: Generate from Excel (`Ctrl+Shift+G`), Compile Publication (`Ctrl+Shift+B`), Publication Profile, Vector Chart (`Ctrl+Shift+V`), Table of Contents (`Ctrl+Alt+T`), Publication Cover, Header & Footer Setup, Audit Publication (`Ctrl+Shift+Alt+A`). |
| **Publication Tools** | **Manual Ingest & Tables** (Page from CSV…, Table from CSV…), **Publication Profiles** (pilih profil, Customize Active Profile…, Apply Profile Margins), **Page & Layout Utilities** (Standard BPS Margins `Ctrl+Shift+M`, Page Margins & Renumbering Options…), centang **Dual Language Mode** (`Ctrl+Shift+L`), dan **AI Translate** (Translate Selected Page, Translate Table Pages…, Fix Terms with Glossary, Setup…). |
| **Shortcut** | Akses cepat ke aksi asli DesignCraft: Export PDF…, Preflight Document, Package…, Place…, New Sample Document. |
| **Help** | Baris Help bawaan DesignCraft, lalu **About PubGen…** dan tombol pengalih bilah menu. |

Dengan begitu, publikasi lengkap hanya berjarak tiga kunjungan menu:

1. **Publication ▸ Generate from Excel** — membaca naskah Excel/CSV dan membangun halamannya.
2. **Publication ▸ Publication Cover** — membuat sampul.
3. **Publication ▸ Table of Contents** — menyisipkan atau memperbarui Daftar Isi.

Karya besar ditempuh lewat **Publication ▸ Compile Publication** (§10), sedangkan pekerjaan statistik lewat **Vector Chart** (§8), **Header & Footer Setup** (§9), **Publication Profile** (§12), dan **Audit Publication** (§11).

Tindakan editorial lainnya (sebaran satu sisi, halaman kosong, halaman RTF dan gambar, penomoran ulang halaman) dibuka dari **Publication Tools ▸ Page & Layout Utilities…**, sedangkan jalur manual dari **Publication Tools ▸ Manual Ingest & Tables**.

### Panel PubGen

Semua yang ada di menu juga tersedia sebagai panel, dibuka dari **Window ▸ PubGen Panel**. Panel adalah permukaan kerja; menu hanyalah jalan pintas.

| Area | Fungsinya |
|---|---|
| **Header panel** | Pemilih profil dengan ringkasan satu baris, **AI Translator**, **Translate this Page** (atau *Translate Review / Translate Table on this Page*), **Fix Terms**, **Retranslate (Glossary)**, **Translate Tables…**, **Audit Publication**, **Set Page Margin**, dan lencana Single/Dual Lang. |
| **Publication Compiler** | Satu manifest menjadi seluruh publikasi (§10), khusus desktop. |
| **1. Data Source & Generate (Master Excel)** | Alur buku kerja satu tombol (§7). |
| **2. Table of Contents** | Gaya, judul, tata letak ToC, dan **Add TOC / Rebuild TOC** (§6). |
| **3. Manual Import & Fine-Tuning** | Grup yang bisa dilipat berisi **Page from CSV** (§4) dan **Table from CSV** (§5) untuk kerja manual. |
| **4. Page Utilities** | Sakelar sebaran, halaman kosong, penomoran ulang halaman dan seksi (§6). |

Dialog terbuka di atasnya: Master Excel, Publication Cover, Table of Contents, Header & Footer, Vector Chart, Audit Publication, kustomisasi profil, penyiapan AI, dan About PubGen.

### Beralih ke menu DesignCraft
Seluruh tindakan Pubgen juga tersedia di kumpulan menu lengkap DesignCraft, di dalam menu **Pubgen** yang terletak tepat sebelum **Help**. Untuk mencapai bilah DesignCraft polos — tanpa tiga menu Pubgen — alihkan bilah menunya:

- **Help ▸ Show DesignCraft Menus**, atau
- tombol yang sama di **Help ▸ About PubGen…**.

Bilah menu kini menampilkan menu lengkap DesignCraft dengan Pubgen disisipkan sebelum Help. Pilih **Pubgen ▸ Show PubGen Menus** untuk kembali. Pengaturan ini berlaku per sesi: aplikasi yang baru dibuka selalu mulai dalam mode Pubgen.

### Tombol Mode Dwi Bahasa (`Single Lang` / `Dual Lang`)
Baris **Dual Language Mode** pada menu **Publication Tools** mencentang atau melepas keluaran dwi bahasa (tanpa centang = Single Lang, default):
- **Single Lang**: Pembuatan publikasi satu bahasa (monolingual) standar seperti sebelumnya.
- **Dual Lang**: Menghasilkan publikasi dwi bahasa Indonesia-Inggris sesuai standar publikasi BPS:
  - **Sampul Depan**: Menautkan judul bahasa Inggris ke bingkai `#slot:text:title_en` bila templat menyediakannya, dan bila tidak ke baris judul kedua (`title#2`).
  - **Halaman Pembatas Bab (`DIV`)**: Menampilkan judul ganda dengan subjudul bahasa Inggris menggunakan warna aksen.
  - **Bab Ulasan (`RXX`) & Bagian Depan (`BXX`)**: Membuat sebaran berurutan (halaman Indonesia diikuti halaman Inggris).
  - **Tabel Statistik (`XX_XX`)**: Menggunakan tajuk 2 baris (`Tabel` / `Table` miring) dan judul 2 baris dengan teks Inggris dicetak miring.
  - **Grafik (`CXX_XX`)**: Memformat judul dwi bahasa (baris Indonesia, lalu `Figure NN.NN …` miring) dengan tipografi Inggris yang benar.

### AI dalam satu paragraf
AI bersifat opsional dan memerlukan build daring (`cargo run --release -p designcraft --features pubgen,ai-translate-online`). Terjemahan halaman dan sel tabel memakai **Groq**, sampul memakai **Cloudflare Workers AI** (§3), dan konsistensi istilah dijaga oleh memori terminologi yang bisa diedit. Penyiapan, tombol terjemahan halaman dan massal, editor glosarium, serta batasannya ada di §13.

---

## 3. Bagian 1: Publication Cover (Pembuat Halaman Sampul Otomatis)

Menu **Publication Cover** memungkinkan Anda membuat halaman sampul depan buku/laporan berstandar eksekutif dengan satu kali klik. Buka dari **Publication ▸ Publication Cover**, atau gunakan kolom yang sama di alur Master Excel dan compiler (§7, §10).

Selain sampul depan, **Add Inside cover and Back Cover** menyisipkan sampul dalam abu-abu di halaman 2 dan sampul belakang di akhir. **Map Overlay** menempatkan peta administrasi dekoratif di belakang teks dan logo sampul, dari peta bawaan maupun berkas `.geojson` Anda sendiri.

![Fiture Pubgen:Publication Cover](images/thumb02.png)

### Ikhtisar & Posisi Halaman
- **Selalu Menjadi Halaman Depan**: Saat tombol **Generate Cover Page** diklik, Pubgen secara otomatis menyisipkan halaman baru persis sebelum Halaman 1 dan mengarahkan tampilan kanvas ke sampul tersebut. Halaman isi yang sudah ada sebelumnya tidak akan rusak atau bergeser keliru.
- **Skala Otomatis yang Presisi**: Baik dokumen Anda berukuran **A4**, **A5**, maupun **B5**, seluruh elemen vektor, bentuk poligon, jarak bingkai, dan ukuran huruf akan disesuaikan secara proporsional.
- **Sampul Belakang di Halaman Kiri**: saat **Facing Pages** aktif, sampul belakang menempati halaman kiri (verso) pada spread-nya sendiri sehingga buku jadi terbuka dan tertutup simetris; sampul yang seharusnya jatuh di halaman kanan didahului satu halaman kosong (berlaku untuk sampul belakang generik maupun BRS, dan alur BRS melaporkan galatnya alih-alih menelannya).

---

### 13 Gaya Sampul Eksekutif

Pubgen menyediakan 13 pilihan desain sampul siap pakai:

#### 1. Wave Curves (`🌊 Wave`)
- **Karakter Visual**: Mengalir dinamis, modern, dan luwes.
- **Elemen Desain**:
  - Dua lengkungan gelombang besar asimetris (gelombang bawah biru tua elegan dan gelombang atas putih bersih).
  - Garis kurva konsentris berwarna emas (*amber gold*).
  - Bingkai medali bulat di tengah untuk menempatkan foto pemandangan kota/daerah.
  - Penempatan blok judul dan nomor katalog yang tegas dan kontras.
- **Paling Cocok Untuk**: Laporan statistik sosial, profil daerah, lingkungan hidup, dan publikasi umum.

#### 2. Geometric Medallion (`❖ Medallion`)
- **Karakter Visual**: Kokoh, arsitektural, dan terstruktur.
- **Elemen Desain**:
  - Bidang pembagi diagonal bersudut tegas.
  - Potongan foto berbentuk lingkaran dengan cincin ganda emas dan biru gelap serta bayangan lembut (*ambient drop shadow*).
  - Pita aksen diagonal di bagian atas dan bawah.
- **Paling Cocok Untuk**: Sensus ekonomi, statistik industri, tata kota, dan laporan tahunan institusi.

#### 3. Folded Origami (`◈ Origami`)
- **Karakter Visual**: Futuristik, berdimensi faset lipatan kertas (*low-poly*), dan dinamis.
- **Elemen Desain**:
  - Poligon geometris bersudut dengan pencahayaan faset lipatan origami.
  - Foto panorama lanskap lebar yang terpasang di separuh atas halaman sampul.
  - Potongan faset emas dan biru tua di bagian kiri bawah yang menciptakan kesan arah maju.
  - Blok tipografi judul yang berani dan kontras.
- **Paling Cocok Untuk**: Publikasi perdagangan, data transportasi, inovasi daerah, dan direktori bisnis.

#### 4. Chevron & Medallion (`◆ Chevron`)
- **Karakter Visual**: Berwibawa, klasik, dan mencerminkan kelembagaan resmi.
- **Elemen Desain**:
  - Latar belakang kanvas putih bersih yang sangat elegan.
  - Pita panah (*chevron*) biru safir besar mengarah ke bawah, membingkai judul utama publikasi.
  - Medali bulat besar berisi foto lanskap kota yang dilingkari cincin emas.
  - Angka tahun raksasa (`2026`) menggunakan font **Arial Black** tepat di titik fokus medali.
  - Bilah branding instansi di bagian bawah dengan lambang resmi.
- **Paling Cocok Untuk**: Publikasi resmi pemerintah, buku rujukan statistik utama, dan edisi khusus.

#### 5. Honeycomb Hexagon (`⬡ Hexagon`)
- **Karakter Visual**: Premium, korporat, berkelas tinggi, dan mutakhir.
- **Elemen Desain**:
  - Latar belakang biru malam pekat (*Midnight Slate / Navy* `#111827`) yang memberikan kedalaman visual yang mewah.
  - Tiga garis vertikal arsitektural di sisi kanan dengan warna emas bertingkat (*opacity 85%*, *60%*, *35%*).
  - Pita panah biru safir horizontal di sisi kiri yang diberi garis aksen emas di bawahnya.
  - **Klaster Bingkai Honeycomb 12-Sudut**: Poligon tiga segi enam (*tri-hexagon*) yang menyatu, diberi bingkai tepi putih tebal 10pt, bayangan lembut, memotong foto lanskap secara presisi, serta dihiasi garis kontur emas di dalamnya.
  - Angka tahun 60pt tebal (**Arial Black**) di kiri bawah dengan garis tebal emas.
- **Paling Cocok Untuk**: Publikasi unggulan (*flagship*), rilis tahunan bergengsi, dan ringkasan eksekutif.

#### 6. Corporate Headline (`🏢 Corporate`)
- **Karakter Visual**: Modern korporat, arsitektural, bersih, dan berwibawa.
- **Elemen Desain**:
  - Kanvas putih bersih dengan garis bilah horizontal atas warna ungu (*purple* `#6c5ce7`).
  - **Position Lock**: Metadata publikasi di kanan atas (Baris 1: `Katalog BPS: <nomor>`, Baris 2: `ISSN/ISBN <nomor>` dengan font **Arial Bold** rapi rata kanan).
  - Kotak aksen ungu di kanan atas dengan bayangan halus elegan.
  - Bingkai foto gedung/arsitektur vertikal di sisi tengah-kanan dengan siku aksen ungu (*L-bracket*) di sudut kiri atas foto.
  - Tampilan angka tahun dwi-warna di tengah-kiri (`20` berwarna abu gelap `#1e293b`, `26` berwarna ungu `#6c5ce7`) dengan **Volume** (`Volume 23 2026`) tepat di bawahnya dan garis bawah tebal.
  - Blok judul utama warna ungu semi-transparan (opasitas 85%) di kiri bawah dengan sudut kanan-atas melengkung halus (*rounded corner*), memperlihatkan siluet foto gedung perkotaan di baliknya sambil membingkai teks judul putih tebal (**Arial Black**).
  - **Position Lock**: Logo instansi resmi di kiri bawah bersanding dengan teks nama instansi resmi (**Arial Bold Italic**).
  - Blok aksen sudut kanan bawah dan tab sisi kanan.
- **Paling Cocok Untuk**: Laporan bisnis tahunan, profil wilayah, publikasi statistik ekonomi kota/daerah modern.

#### 7. Diagonal Arrow (`↗ Arrow`)
- **Karakter Visual**: Dinamis, berarah maju (*forward motion*), dan korporat modern.
- **Elemen Desain**:
  - Kanvas putih bersih dengan panel foto gedung perkotaan setinggi penuh di sisi kanan hingga tepi halaman (`[286, 0, 595, 842]`).
  - Pita diagonal biru navy pekat yang melintang miring di bagian atas (`[113, 0, 400, 0, 287, 256, 0, 256]`), tepi bawahnya memotong foto.
  - Segitiga aksen jingga di sudut kiri atas (`[0, 0, 87, 0, 0, 196]`), terpisah dari pita diagonal oleh saluran tipis berwarna putih.
  - **Position Lock**: metadata publikasi (Baris 1: `Katalog BPS: <nomor>`, Baris 2: `ISSN/ISBN <nomor>` dengan font **Arial Bold**) berada di kanan atas, di atas foto.
  - Pita panah biru navy yang melintas dari area putih menembus masuk ke dalam foto (`[0, 519, 352, 591, 0, 663]`), dilengkapi bayangan halus.
  - Tahun publikasi dicetak 44pt **Arial Black** dan dipusatkan di dalam pita panah tersebut, dengan baris **Volume** (`Volume 23 2026`) tepat di bawahnya.
  - Tumpukan judul di tengah-kiri dengan **Arial Black**: jenjang wilayah, judul publikasi berwarna aksen dalam satu baris selebar halaman, dan `DALAM ANGKA` di bawahnya.
  - **Position Lock**: logo instansi resmi di kiri bawah bersanding dengan teks nama instansi resmi (**Arial Bold Italic**).
- **Paling Cocok Untuk**: Laporan tahunan korporat, tinjauan bisnis, profil kota, dan publikasi industri/investasi.

#### 8. Modern Horizon (`🌇 Horizon`)
- **Karakter Visual**: Editorial, institusional, dan khas sampul laporan tahunan modern.
- **Elemen Desain**:
  - **Foto pemandangan kota penuh (*full-bleed*)** di bagian atas, terpotong oleh lengkung lebar yang membentang dari separuh bawah tepi kiri ke tengah tepi kanan (geometri jiplakan `design-5.designcraft`).
  - **Bidang aksen jingga** yang mengikuti sisi bawah lengkung tersebut: tebal di tepi kiri lalu menipis dan menyatu dengan blok aksen di sisi kanan, sehingga keduanya terbaca sebagai satu bidang.
  - **Blok institusional gelap** memenuhi bagian bawah halaman dengan sudut kiri atas membulat besar; sambungan putih tipis memisahkan foto, bidang aksen, dan blok gelap.
  - **Blok aksen kanan** memuat angka tahun publikasi besar dengan **Arial Black**, dan baris **Volume** tepat di bawahnya.
  - **Position Lock**: metadata publikasi (Baris 1: `Katalog BPS: <nomor>`, Baris 2: `ISSN/ISBN <nomor>` dengan font **Arial Bold**) berada di kanan atas, di atas foto.
  - Tumpukan judul di tengah-kiri dengan **Arial Black** di dalam blok gelap: jenjang wilayah, judul publikasi berwarna aksen (satu kata per baris), dan `DALAM ANGKA` di bawahnya.
  - **Position Lock**: logo instansi resmi di kiri bawah bersanding dengan teks nama instansi resmi (**Arial Bold Italic**).
  - Palet bawaannya (**Report Navy & Orange**, `#082641` + `#f5871f`) mengikuti warna sampul referensi; memilih gaya ini otomatis memilih tema tersebut, dan tema lain tetap dapat dipakai.
- **Paling Cocok Untuk**: Buku tahunan statistik, profil daerah dalam angka, laporan institusional, dan publikasi pemerintah.

#### 9. Business Report (`📊 Report`)
- **Karakter Visual**: Tegas, korporat, dan kontras tinggi bergaya bisnis-ke-bisnis.
- **Elemen Desain**:
  - Kanvas putih bersih; **foto pencakar langit berbentuk panah** (ditelusuri dari `design-10.designcraft`) dengan bayangan lembut — ditambah **serpihan chevron**-nya, dipisahkan celah putih tipis namun membawa gambar yang sama, sehingga bangunan berlanjut melintasi celah.
  - **Pita jingga di sepanjang tepi atas** dan **sudut jingga** di kanan bawah membingkai komposisi.
  - **Bidang navy memotong di kiri bawah, terselip di belakang foto**, dengan **medali lingkaran putih** berisi tahun dwi-warna (setengah pertama gelap, setengah kedua aksen) dalam **Arial Black** raksasa dan baris **Volume** tepat di bawahnya.
  - Tumpukan judul kiri-atas dengan **Arial Black**: jenjang wilayah (navy), judul publikasi (jingga) dalam satu baris penuh, dan `DALAM ANGKA` (navy).
  - **Position Lock**: metadata publikasi (Baris 1: `Katalog BPS: <nomor>`, Baris 2: `ISSN/ISBN <nomor>` dengan font **Arial Bold**, putih) berada di kanan atas, di atas pita jingga.
  - Angka tahun dwi-warna dalam **Arial Black** di dalam medali, dengan baris **Volume** tepat di bawahnya.
  - **Position Lock**: logo instansi resmi bersanding dengan teks nama instansi resmi (**Arial Bold Italic**, putih) pada bidang navy di kiri bawah.
  - Palet bawaannya (**Report Navy & Orange**, `#082641` + `#f5871f`); memilih gaya ini otomatis memilih tema tersebut, dan tema lain tetap dapat dipakai.
- **Paling Cocok Untuk**: Laporan bisnis, tinjauan tahunan korporat, publikasi investasi dan industri, serta profil kota.

#### 10. Urban Angle (`🌆 Urban`)
- **Karakter Visual**: Bersudut, perkotaan, dan editorial — susunan bidang warna datar yang diagonal.
- **Elemen Desain**:
  - **Baji jingga** mengisi sudut kiri atas dan memotong secara diagonal ke tepi kiri.
  - **Pita diagonal navy** dari tepi atas ke margin kiri, membawa angka tahun.
  - **Foto panorama kota** mengisi panel-panel kanan, terpotong oleh pita dan baji bawah.
  - **Baji navy** naik dari sudut kanan bawah.
  - **Tahun raksasa Arial Black** dwi-warna (putih + jingga) yang **diputar** mengikuti arah pita, dengan baris **Volume** di sampingnya.
  - Tumpukan judul pada panel putih: tingkat wilayah, judul publikasi dengan warna aksen (satu kata per baris), dan `DALAM ANGKA`.
  - **Position Lock**: metadata publikasi (Baris 1: `Katalog BPS: <nomor>`, Baris 2: `ISSN/ISBN <nomor>`) berada di kanan atas di atas foto.
  - **Position Lock**: logo instansi resmi di kiri atas bersanding dengan teks nama instansi resmi (**Arial Bold Italic**) di atas baji jingga.
  - Palet bawaannya (navy petrol + marigold, `#034460` + `#fcb91e`); memilih gaya ini otomatis memilih tema tersebut, dan tema lain tetap dapat dipakai.
- **Paling Cocok Untuk**: Profil kota dan daerah, laporan pembangunan perkotaan, sampul korporat modern.

#### 11. Tri-Color Bands (`🎨 Tri-Color`)
- **Karakter Visual**: Eksekutif, tertata, kelembagaan — sistem warna datar alih-alih ilustrasi.
- **Elemen Desain**:
  - **Garis masthead tiga warna** di tepi atas: biru (`#0088D2`), hijau (`#74BF45`), dan jingga (`#F38B1E`), diulang sebagai garis di atas pita instansi.
  - **Panel panorama kota** di sisi kanan yang melewati tepi kanan-atas, digarisbawahi batang biru/hijau/jingga.
  - Batang aksen biru di atas judul; judul dalam **Arial Black** warna tinta, baris judul kedua berwarna jingga.
  - **Tahun dwi-warna** (biru + tinta) dalam **Arial Black** raksasa, dengan baris **Volume** di bawahnya dan garis hijau.
  - **Position Lock**: metadata publikasi (Baris 1: `Katalog BPS: <nomor>`, Baris 2: `ISSN/ISBN <nomor>` dengan **Arial Bold**) berada di kanan atas pada area masthead putih.
  - **Position Lock**: pita instansi biru solid di bagian bawah, berisi logo di atas pelat putih dan teks instansi (**Arial Bold Italic**, putih).
- **Paling Cocok Untuk**: Publikasi statistik pemerintah, laporan tahunan, profil korporat, dan sampul yang harus memakai palet kelembagaan yang ketat.

#### 12. Prism Diamonds (`💎 Prism`)
- **Karakter Visual**: Seperti permata, modern, dramatis — sampul malam yang dibangun dari satu bentuk berulang.
- **Elemen Desain**:
  - **Bidang malam pekat** (`#0A2233`) dengan massa belah ketupat teal gelap di belakang foto.
  - **Rangkaian bentuk belah ketupat** dalam sebelas ukuran, dari serpihan 12 pt hingga foto 300 pt: biru, hijau, dan jingga solid, warna-warna pucat, serta dua garis tepi tipis, bergerak dari kiri atas ke kanan bawah dan melewati tepi kanan.
  - **Foto panorama kota dipotong sebagai belah ketupat terbesar**, sudut kiri bawahnya ditumpuk belah ketupat biru muda dan satu serpihan putih.
  - Judul dalam **Arial Black** putih es, baris judul kedua berwarna jingga dengan jarak huruf lebar, dan tanda tiga belah ketupat di sudut kiri atas.
  - **Tahun dwi-warna** (biru + putih) dalam **Arial Black** raksasa dengan baris **Volume** di bawahnya dan garis hijau.
  - **Position Lock**: metadata publikasi (Baris 1: `Katalog BPS: <nomor>`, Baris 2: `ISSN/ISBN <nomor>` dengan **Arial Bold**) berada di kanan atas di atas bidang malam.
  - **Position Lock**: sambungan hijau di atas pita instansi biru solid di bagian bawah, berisi logo di atas pelat putih, teks instansi (**Arial Bold Italic**, putih), dan tiga belah ketupat penutup.
  - Templat membawa swatch-nya sendiri (`Prism Night`, `Prism Deep`, `Prism Blue`, `Prism Green`, `Prism Orange`, `Prism Mint`, `Prism Ice`, `Prism Sky`), sehingga menu Theme tidak mewarnai ulang sampul ini.
- **Paling Cocok Untuk**: Buku tahunan statistik unggulan, laporan tahunan, profil korporat, dan sampul yang membutuhkan tampilan kontemporer yang mencolok.

#### 13. Quarter Stack (`▢ Quarter Stack`)
- **Karakter Visual**: Hangat, taktil, editorial — seperti setumpuk kartu di atas meja kertas.
- **Elemen Desain**:
  - **Bidang kertas hangat** (`#F6F1E7`) alih-alih putih, dengan metadata dan tiga chip kecil bersudut satu di sudut kiri atas.
  - **Tumpukan empat kartu terkembang** dengan selisih 30 pt, masing-masing membulatkan tepat **satu** sudut (kanan-bawah, kiri-atas, kanan-atas, lalu kartu foto dengan kiri-bawah beradius 110 pt) dalam warna blush `#E7C7B3`, sage `#93A98C`, clay `#C75B39` dan foto, melewati tepi kanan.
  - **Gugusan chip bertingkat** di bawah tumpukan — chip teal `#2F6F6B`, marigold `#E8A33D`, blush dan clay dengan empat ukuran berbeda — menggemakan kartu dalam skala kecil.
  - Judul dalam **Arial Black** warna tinta `#1F2A44`, baris judul kedua clay dengan jarak huruf lebar, dan **tahun dwi-warna** (clay + tinta) dalam **Arial Black** raksasa dengan baris **Volume** di bawahnya serta garis sage.
  - **Position Lock**: metadata publikasi (Baris 1: `Katalog BPS: <nomor>`, Baris 2: `ISSN/ISBN <nomor>` dengan **Arial Bold**) berada di kiri atas pada bidang kertas.
  - **Position Lock**: pita instansi tinta solid di bagian bawah, berisi logo di atas pelat kertas dengan satu sudut membulat, teks instansi (**Arial Bold Italic**, kertas), dan tiga chip penutup.
  - Templat membawa swatch hangatnya sendiri (`Stack Paper`, `Stack Ink`, `Stack Clay`, `Stack Marigold`, `Stack Sage`, `Stack Blush`, `Stack Teal`), sehingga menu Theme tidak mewarnai ulang sampul ini.
- **Paling Cocok Untuk**: Buku tahunan, profil kelembagaan, laporan sosial dan budaya, serta sampul yang sebaiknya terasa seperti cetakan alih-alih korporat.

---

### Pembuatan Sampul AI Base (Online / Gaya ≥ 100)

Pubgen menghadirkan **Sampul AI Base**, yang memadukan latar belakang seni generatif kecerdasan buatan (*text-to-image AI*) dengan tipografi vektor tajam, pelat identitas instansi, dan tata letak geometris presisi milik DesignCraft.

```
+-------------------------------------------------------------------+
| Publication Cover                                                 |
| Style: [ ── AI Base (online) ──                                 ] |
|        [ Retro Waves           ▼ ]                                |
| Palette:[ Warm Terracotta ] [ Pastel Dream ] [ Mono Slate ] [ Forest Gold ]|
|                                                                   |
| Title:  [ STATISTIK DAERAH                                  ]      |
| Title 2:[ KABUPATEN KARAWANG                                ]      |
| Year:   [ 2026        ]  Volume: [ Volume 23 2026          ]      |
|                                                                   |
| [  Generate Cover Page  ]                                         |
+-------------------------------------------------------------------+
```

#### 3 Gaya Kurasi AI
1. **Retro Waves (`AI Retro Waves`, Gaya 100)**:
   - **Karakter Visual**: Mengalir, organik, bernuansa risograf 1970-an dan lengkungan editorial modern.
   - **Komposisi**: Pita melengkung retro dengan ruang negatif (*negative space*) lapang yang dirancang khusus menjaga kontras teks tetap tajam dan mudah dibaca.
   - **Paling Cocok Untuk**: Publikasi statistik umum, laporan sosial-budaya, ulasan lingkungan dan ringkasan daerah.
2. **Geometric Business (`AI Geometric Business`, Gaya 101)**:
   - **Karakter Visual**: Bersih, berwibawa, geometri bisnis modern vektor 2D datar.
   - **Komposisi**: Garis tebal melengkung diagonal melintasi bentangan sampul, heksagon mengambang bersudut membulat, bingkai aksen geometris, serta ruang kosong yang lega untuk judul teks resmi.
   - **Paling Cocok Untuk**: Buku statistik daerah (KCDA), laporan dinas/kementerian pemerintah, publikasi tahunan resmi.
3. **Minimal Sci-Fi (`AI Minimal Sci-Fi`, Gaya 102)**:
   - **Karakter Visual**: Futuristik berteknologi tinggi, estetika cetak biru (*blueprint*), gradien arsitektural terstruktur.
   - **Komposisi**: Garis struktural rapi, aksen grid isometrik halus, dan ruang bidang terbuka yang luas.
   - **Paling Cocok Untuk**: Statistik industri, ekonomi digital, sensus, direktori ilmiah dan inovasi.

#### 6 Palet Warna Serasi
Setiap gaya AI dapat dipadukan dengan 6 palet pilihan:
- **Warm Terracotta**: Terakota kaya (`#d96b43`), oker hangat (`#e8a838`), dan abu-abu arang (`#2c3539`).
- **Pastel Dream**: Lavender lembut (`#a29bfe`), koral cerah (`#fab1a0`), dan ungu malam (`#2d3436`).
- **Mono Slate**: Biru baja (`#4b6584`), abu-abu terang halus (`#a5b1c2`), dan grafit gelap (`#1e272e`).
- **Forest Gold**: Hijau zamrud (`#20bf6b`), emas anggun (`#f7b731`), dan hijau hutan pinus (`#0b3b24`).
- **Corporate Blue**: Biru dongker gelap (`#0a1931`), biru royal (`#003399`), dan biru sian elektrik (`#00a8ff`).
- **Teal Lime**: Hijau teal gelap (`#006d6f`), hijau pinus (`#0a2e28`), dan hijau limau cerah (*chartreuse*) (`#84cc16`).

#### Konfigurasi Cloudflare Workers AI & Kredensial
Sampul AI Base ditenagai oleh **Cloudflare Workers AI** menggunakan model Stable Diffusion XL (SDXL):
1. Klik tombol **AI Setup…** di dialog Cover (atau di samping tombol Translate).
2. Masukkan **Cloudflare Account ID** dan **Cloudflare API Token** Anda.
3. **Cakupan Token (Scope)**: Buat token di dasbor Cloudflare dengan hak akses khusus `Workers AI: Edit` saja. Jangan gunakan hak akses administrator menyeluruh.
4. Klik **Verify**: Pubgen melakukan uji coba kecil (1 langkah) untuk memverifikasi kredensial tanpa memboroskan kuota. Token disimpan secara lokal di preferensi pengguna Anda, tidak pernah disisipkan ke dalam dokumen, dan tidak pernah diunggah ke repositori.
5. **Catatan Privasi**: Hanya templat deskripsi gaya seni abstrak yang dikirim ke Cloudflare. Judul publikasi, nama instansi, dan data rahasia daerah tetap berada 100% di komputer lokal Anda dan ditata sebagai bingkai teks vektor asli.

#### Ekonomi Kuota & Pengecekan Awal (*Pre-Flight*)
- **Konsumsi Neuron**: Setiap sampul SDXL 18 langkah mengonsumsi sekitar **~220 Neuron**. Cloudflare memberikan alokasi gratis sebesar **10.000 Neuron per hari** (diperbarui setiap pukul 00:00 UTC).
- **Kapasitas Batch Aman**: Kuota harian gratis ini mencukupi pembuatan hingga sekitar **~45 sampul publikasi per hari**.
- **Peringatan Pre-Flight**: Ketika Anda memulai pembuatan batch lebih dari 45 sampul dari buku kerja Excel, Pubgen akan menampilkan konfirmasi: *"45 of N fit today's free quota; the rest will fail after ~45 — continue?"*.
- **Seed Judul Deterministik**: Pubgen menghasilkan *seed* acak 32-bit yang stabil dari *hash* judul publikasi (`hash(title)`). Publikasi dalam seri yang sama menghasilkan latar belakang seni yang konsisten dan serasi saat dibuat ulang.
- **Stop-on-429 & Pelaporan**: Jika kuota harian habis di tengah jalan (HTTP 429), Pubgen berhenti secara rapi tanpa *crash*, mempertahankan semua sampul yang telah selesai dibuat, dan melaporkan daftar publikasi yang belum memiliki sampul.
- **Otomatisasi Lanjutan (Skip Existing)**: Menjalankan ulang proses batch akan secara otomatis mengenali halaman sampul yang telah ada (melalui label `#ai_preset:` pada bingkai latar belakang) dan hanya memproses publikasi yang belum selesai.

#### Integrasi Excel (Lembar `COVER` / `COVERS`)
Anda dapat menentukan gaya dan palet AI langsung pada lembar Excel:
- **Kolom Style**: `AI Retro Waves`, `AI Geometric Business`, `AI Minimal Sci-Fi`, `AI Dynamic Waves Spread`, atau `AI Vibrant S-Curve Spread` (alias lama `Dark Fantasy` tetap didukung untuk kompatibilitas ke belakang).
- **Kolom Palette**: `Teal Lime`, `Corporate Blue`, `Forest Gold`, `Mono Slate`, `Pastel Dream`, atau `Warm Terracotta`.

---

### Pratinjau Thumbnail Hover
- Di bawah menu pilihan gaya, terdapat tombol pil cepat untuk seluruh 13 gaya vektor korporat ditambah 3 gaya AI Base.
- Cukup **arahkan kursor tetikus (hover)** ke salah satu pil (atau klik ikon mata `👁` di samping menu). Jendela melayang (*tooltip*) akan langsung menampilkan thumbnail foto sampul yang sesungguhnya beresolusi tinggi, sehingga Anda dapat memilih desain dengan yakin sebelum membuatnya.
- **Gambar thumbnail ditemukan di mana saja**: daftar pratinjau memindai seluruh gambar di folder gambar aplikasi dan folder thumbnail pengguna, bukan sekumpulan nama berkas tetap, sehingga PNG atau JPG pratinjau buatan Anda sendiri ikut tampil.

---

### Tema Warna & Kustomisasi Palet
Anda dapat memilih tema baku atau memasukkan kode warna heksadesimal sendiri:
- **Primary Color** (Warna Utama, bawaan: `#0072bc` / Biru Safir): Untuk pita judul utama, panah chevron, dan elemen bidang dominan.
- **Accent Color** (Warna Aksen, bawaan: `#f5ab19` / Emas Amber): Untuk garis sorotan, cincin medali, label kategori, dan garis bawah angka tahun.
- **Dark Color** (Warna Gelap, bawaan: `#111827` / Biru Malam): Untuk latar belakang kanvas gelap dan teks berbobot kuat.

---

### Metadata & Isian Informasi Publikasi
Lengkapi data publikasi Anda:
- **Title**: Judul sampul (contoh: `KARAWANG TIMUR`). Diketik pada kotak multi-baris dan diletakkan ke halaman apa adanya. Pubgen akan memformat teks ini dengan font **Arial Black**.
- **Title 2**: Baris judul kedua (contoh: `DALAM ANGKA`). Berada pada bingkai milik desain sampul, di bawah judul utama dengan gaya tersendiri — lebih kecil dan berwarna lain. Isian ini diawali teks dummy `Title 2`.
- **Year**: Masukkan tahun publikasi (contoh: `2026`). Ditampilkan menonjol dengan font tebal **Arial Black**.
- **Volume**: Masukkan nomor edisi/volume (contoh: `Volume 23 2026`).
- **Catalog BPS**: Masukkan nomor katalog resmi (contoh: `1102001.3215113`). Pubgen otomatis menambahkan awalan `Katalog BPS:` jika Anda belum mengetikkannya.
- **Kode Terbitan**: Pilih **ISSN** atau **ISBN** lalu ketikkan nomor serinya (contoh: `2828-7436`).
- **Teks Instansi**: Masukkan nama institusi (contoh: `BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG`). Diformat rapi menggunakan **Arial Bold Italic**. Gunakan `\n` untuk memisahkan baris nama instansi dan nama daerah.

---

### Pemilih Gambar Kustom & Logo
Pubgen secara otomatis menampilkan kotak pemilih gambar yang relevan dengan gaya yang sedang aktif:
- **Skyline Image**: Untuk sampul bergaya *Wave Curves* dan *Chevron & Medallion*.
- **Landscape Image**: Untuk sampul bergaya *Folded Origami* dan *Geometric Medallion*.
- **Honeycomb Image**: Untuk sampul bergaya *Honeycomb Hexagon*. Foto Anda akan otomatis dipotong rapi mengikuti bentuk segi enam bersarang (*tri-hexagon*).
- **Photo**: Untuk sampul bergaya *Corporate Headline*, *Diagonal Arrow*, *Modern Horizon*, dan *Tri-Color Bands*. Foto arsitektur perkotaan vertikal atau gedung landmark. Pada gaya *Diagonal Arrow* foto mengisi panel setinggi penuh di sisi kanan, di belakang pita diagonal dan panah putih. Pada gaya *Modern Horizon* foto dipotong mengikuti lengkung lebar di bagian atas halaman, jadi pilih pemandangan kota lebar dengan garis horizon yang menarik.
- **Logo**: Klik tombol **Browse...** untuk memilih berkas logo instansi (format `.png`, `.jpg`, atau `.webp`). Logo akan disematkan secara proporsional tanpa gepeng/terdistorsi.

---

### Membuat Halaman Sampul
Setelah semua kolom terisi, klik tombol biru:
👉 **[ Generate Cover Page ]**

Hanya dalam sekejap (kurang dari 0,1 detik):
1. Halaman sampul baru disisipkan di posisi paling awal buku Anda.
2. Vektor bentuk, poligon, bayangan, dan garis batas dibuat secara presisi.
3. Foto pemandangan dan logo diposisikan dan dipotong rapi.
4. Teks judul, nomor katalog, dan identitas instansi dirender menggunakan hierarki tipografi resmi (**Arial Black**, **Arial Bold**, **Arial Bold Italic**).
5. Layar kanvas otomatis berpindah ke halaman sampul yang baru selesai dibuat.

---

## 4. Bagian 2: Page from CSV / Excel (Otomasi Pembuatan Halaman & Bab)

Jika Anda memiliki daftar isi atau matriks katalog publikasi di Excel atau CSV, alat ini akan membuatkan puluhan hingga ratusan halaman isi lengkap dengan judulnya secara otomatis.

![Fiture Pubgen:Page from CSV](images/thumb03.png)

### Cara Kerja
Daripada menambah halaman baru secara manual satu demi satu lalu mengetik "Tabel 1.1.1 Luas Wilayah Menurut Desa...", Pubgen membaca data tabel Anda dan menghasilkan halaman-halaman tersebut secara instan.

### Format Berkas Input (CSV & Excel)
- Klik **Browse...** untuk memilih berkas `.csv`, `.tsv`, atau `.xlsx` (Excel).
- **Deteksi Pemisah Otomatis**: Pubgen secara cerdas mengenali apakah berkas Anda menggunakan koma (`,`), titik koma (`;`, format umum pada sistem operasi Indonesia), atau tab.

### Pemetaan Kolom (Type, Number, Title)
Pubgen membutuhkan tiga informasi pokok dari setiap baris data:
1. **Type (Tipe/Kategori)**: Tingkatan atau jenis judul (contoh: `Tabel`, `BAB`, `Grafik`, `Subbab`).
2. **Number (Nomor)**: Penomoran atau kode judul (contoh: `1.1.1`, `BAB I`, `Grafik 2.1`).
3. **Title (Judul)**: Teks deskripsi isi halaman (contoh: `Luas Wilayah Menurut Desa/Kelurahan`).

Jika berkas Anda memiliki nama kolom seperti `type`, `number`, `title` (atau `kategori`, `nomor`, `judul`), Pubgen akan memilihnya secara otomatis. Anda juga dapat mengubah dropdown pemetaan secara manual.

### Preset Tata Letak (Layout Presets)
Tentukan bagaimana bagian kepala (*header*) halaman disusun:
- **1 Row · 3 Columns (Standar Publikasi BPS - Disarankan)**:
  - Menyusun judul menjadi 1 baris horizontal rapi:
    `Tabel` (kiri) | `1.1.1` (tengah) | `Luas Wilayah Menurut Desa...` (kanan).
  - Lebar kolom disesuaikan secara otomatis dengan panjang teks sehingga tidak ada rongga kosong yang janggal.
- **Editorial Chapter (Stacked)**:
  - Menyusun kategori di atas, angka bab besar di tengah, dan judul panjang di bawah. Sangat cocok untuk halaman pembatas bab (contoh: *BAB 1 GEOGRAFI*).
- **Technical Spec Card & Minimal Zine**:
  - Tata letak alternatif bergaya kartu teknis atau minimalis modern.

### Cakupan Data & Penempatan Halaman
- **All records**: Memproses seluruh baris data dari awal hingga akhir.
- **Range (contoh: 1-10)**: Hanya memproses baris tertentu saja.
- **Append to document**: Menambahkan halaman-halaman baru ke bagian paling belakang buku. Hapus centang jika ingin menyisipkan halaman persis setelah halaman yang sedang aktif.

### Menyisipkan Tabel Otomatis dari Kolom 'file'
Jika berkas katalog CSV Anda memiliki kolom ke-4 bernama `file` yang berisi nama berkas tabel (contoh: `01_01.csv`, `01_02.csv`), centang opsi:
`[x] Auto-insert table from 'file' col`
Maka Pubgen akan **sekaligus membuat halamannya DAN memasang tabel data statistik yang terformat rapi persis di bawah judul halaman** dalam satu proses!

### Halaman Catatan Publikasi (`Note`)
Baris katalog ber-type `Note` memakai tata letak khusus, bukan preset: kotak judul Arial di tengah yang sepenuhnya
transparan (`Keterangan Publikasi`, atau judul baris tersebut bila ada) dan berkas RTF dari kolom `file` ditempatkan
di bawahnya. Konverter Excel → CSV Data membuat baris ini secara otomatis untuk sheet bernama tepat `A02`
(baris 1: `title;Keterangan Publikasi`, baris 2: `file;notes/A02.rtf`), sehingga sheet tersebut tidak menghasilkan
CSV tabel — hanya baris katalognya. Nama sheet `A##` lainnya tetap diperlakukan sebagai sheet biasa.

---

## 5. Bagian 3: Table from CSV / Excel (Pembuat Tabel Statistik Siap Cetak)

Tabel statistik kelembagaan menuntut ketelitian tinggi: batas garis yang rapi, penomoran kolom resmi, serta penegasan pada baris total. Pubgen mengubah data angka mentah menjadi tabel vektor asli yang siap cetak.

![Fiture Pubgen:Table from CSV](images/thumb04.png)

### Cara Kerja
Pilih berkas CSV atau lembar kerja Excel, tentukan gaya garis yang diinginkan, lalu klik **Insert Table**. Tabel akan langsung terpasang di dokumen dan dapat diedit secara penuh layaknya tabel buatan tangan.

---

### Opsi Header & Header Bertingkat (Stacked Headers)

#### Baris pertama sebagai header (First row is header)
Centang opsi ini jika baris pertama data Anda berisi nama-nama kolom. Teks akan otomatis ditebalkan (*bold*) dan baris dikunci sebagai kepala tabel.

#### Header Bertingkat Otomatis (`Induk--Anak`)
Pada publikasi statistik, kolom sering kali dikelompokkan di bawah satu payung kategori (contoh: kolom *Laki-Laki* dan *Perempuan* yang berada di bawah kelompok *Jenis Kelamin*).
- Di berkas Excel atau CSV Anda, cukup tuliskan nama kolom dengan tanda strip ganda (`--`):
  `Jenis Kelamin--Laki-Laki`
  `Jenis Kelamin--Perempuan`
  `Jumlah`
- Pubgen secara otomatis membaca tanda strip ganda tersebut dan membuat **kepala tabel bertingkat** (hingga 3 tingkat):
  - Kolom induk (*Jenis Kelamin*) otomatis **menggabungkan sel secara horizontal** (*merge horizontal*) menaungi anak-anaknya.
  - Kolom tunggal (*Jumlah*) otomatis **menggabungkan sel ke bawah** (*merge vertical*) sehingga tampilan kepala tabel tetap simetris dan rapi.

---

### Baris Nomor Kolom: (1), (2), (3)...
Standar baku publikasi BPS mewajibkan adanya baris penomoran kolom di bawah kepala tabel.
- Centang opsi **`[x] Add column numbers (1), (2)...`**.
- Pubgen akan menyisipkan satu baris khusus tepat di bawah judul kolom dengan nomor `(1)`, `(2)`, `(3)`... di tengah-tengah setiap kolom, dibatasi garis tipis 0,5pt.

---

### Baris Footer Tabel & Catatan Sumber Otomatis

#### Table footer (baris terakhir sebagai footer)
Centang opsi ini jika baris terakhir tabel Anda adalah baris rekapitulasi atau total. Baris ini akan diberi garis pembatas atas 0,5pt dan garis penutup bawah 1,0pt.

#### Deteksi Otomatis Catatan Kaki / Sumber Data
Jika baris terakhir dari data CSV Anda berisi keterangan sumber (contoh: `Sumber: Dinas Kependudukan dan Pencatatan Sipil`):
- Pubgen secara cerdas mengetahui bahwa hanya kolom pertama yang berisi teks sementara kolom lainnya kosong.
- Teks sumber tersebut otomatis dikeluarkan dari kisi tabel agar lebar kolom angka tidak rusak.
- Pubgen membuatkan kotak teks terpisah khusus keterangan sumber di bawah tabel dengan format cetak miring (*italic*).

---

### Aturan Kondisi (Condition Rules: Penyorotan Otomatis Baris Jumlah/Total)
Dalam lembar data angka, baris ringkasan wajib terlihat menonjol.
- Centang opsi **`[x] Condition rules (Jumlah, Tahun, Kab, Kec...)`**.
- Pubgen akan memindai kolom pertama dari setiap baris data tabel.
- Setiap kali menemukan kata kunci seperti `Jumlah`, `Total`, `Tahun`, `Kabupaten`, atau `Kecamatan`:
  - Baris tersebut otomatis diberi garis pembatas atas dan bawah sebesar 0,5pt.
  - Teks pada baris tersebut otomatis ditebalkan (*bold*).
  - Subtotal per wilayah maupun total akhir otomatis tampil rapi dan tegas.

---

### Gaya Garis Tabel
- **Horizontal Rules (Standar Booktabs - Sangat Disarankan)**:
  Format baku ilmiah dan publikasi statistik internasional:
  - Garis penutup atas tebal 1,0pt.
  - Garis pembatas header tipis 0,5pt.
  - Garis pembatas nomor kolom 0,5pt.
  - **Tanpa garis vertikal** (tampilan data bersih, mudah dibaca, dan tidak melelahkan mata).
  - Garis penutup bawah tebal 1,0pt.
- **Corporate Navy**:
  - Baris header berwarna biru gelap dengan teks putih.
  - Baris data selang-seling abu-abu muda (*zebra-striping*) untuk memudahkan pembacaan tabel yang sangat lebar.
- **Basic Grid**:
  - Garis kotak penuh di setiap batas sel tabel.

---

### Mode Penempatan Tabel
- **At page (Disarankan)**: Secara otomatis menargetkan halaman yang sedang Anda pilih di panel **Pages**, mendeteksi batas bawah judul halaman, lalu menempatkan tabel tepat di bawah judul dengan jarak aman 20pt.
- **New frame**: Menempatkan tabel di tengah halaman mulai dari batas margin atas.
- **At cursor**: Menyisipkan tabel langsung di dalam kotak teks yang sedang aktif kursornya.

---

### Berkas Excel Multi-Sheet & Ekspor Arsip ZIP
Jika Anda membuka berkas Excel yang memiliki banyak lembar (*multi-sheet* `.xlsx`):
- Pubgen membaca seluruh lembar kerja di dalam berkas tersebut.
- Muncul menu dropdown **Sheet table**: Anda dapat berpindah antar-lembar tabel (*Tabel 1.1*, *Tabel 1.2*, dst.) cukup dengan satu klik.
- **Download CSVs as ZIP...**: Tombol ini memungkinkan Anda mengunduh seluruh lembar tabel hasil konversi dalam bentuk arsip `.zip` yang tersimpan rapi di komputer Anda.

---

## 6. Bagian 4: Utilitas Halaman & Tata Letak

Dialog **Publication Tools ▸ Page & Layout Utilities…** menyediakan berbagai tombol pintas untuk mempercepat perapian naskah buku:


### Sakelar Halaman Tunggal vs Halaman Ganda (Facing Pages)
- **Halaman Ganda (Double-sided / Facing Pages)**: Format wajib untuk buku cetak, di mana halaman kiri (*verso*) dan kanan (*recto*) berhadapan dengan margin cermin (ada ruang jilid di bagian dalam).
- **Halaman Tunggal (Single-sided)**: Untuk dokumen digital PDF yang dibaca di layar monitor atau tablet.
- Klik tombol sakelar untuk berganti mode kapan saja secara aman tanpa merusak posisi teks.

---

### Menambah Halaman Kosong (Add Blank Page)
Dalam aturan tata letak buku formal, setiap bab baru sebaiknya selalu dimulai di halaman sebelah kanan (halaman ganjil / *recto*).
- Jika bab sebelumnya berakhir di halaman kanan, klik **Add Blank Page** untuk menyisipkan satu halaman kosong sebagai penyeimbang sebelum bab baru dimulai.

---

### Daftar Isi Otomatis (Add TOC / Rebuild TOC)
Pubgen dapat memindai seluruh judul halaman di dokumen Anda dan menyusun Daftar Isi lengkap dengan titik-titik penuntun (*leader dots*) secara otomatis.

#### Jenis Daftar Isi (TOC style)
| Jenis | Isinya | Judul otomatis |
|---|---|---|
| **TOC Entry** | semua halaman yang judulnya memakai gaya penanda TOC, ditambah halaman naratif (perilaku awal) | *sesuai yang Anda ketik* |
| **TOC Table** | hanya halaman yang **kotak teks pertamanya** diawali `Tabel` atau `Table` (tidak peka huruf besar/kecil) | `Daftar Table` |
| **TOC Chart** | hanya halaman yang **kotak teks pertamanya** diawali `Grafik` atau `Chart` (tidak peka huruf besar/kecil) | `Daftar Grafik` |
| **TOC Paragraph** | halaman naratif (lembar `GXX` dan `RXX`) beserta judul-judul di bawahnya, bertingkat | `Daftar Isi` |

Memilih **TOC Table** atau **TOC Chart** akan mengisi kolom Judul secara otomatis dan menengahkan baris judulnya;
Anda tetap bisa mengubahnya. Penyaring ini tersimpan di dalam dokumen, sehingga **Rebuild TOC** dan menu
*Layout ▸ Update Table of Contents* tetap mempertahankannya.

**Create PDF Bookmarks** (dialog Daftar Isi): gaya paragraf yang disertakan dalam daftar menjadi level
outline, sehingga PDF hasil ekspor memiliki daftar isi yang bisa diklik di samping titik-titik pemandu.
**Rebuild TOC** memperbarui outline itu di posisi semula dan mempertahankan bookmark yang Anda tambahkan
secara manual sebelum maupun sesudahnya; mematikan opsi ini hanya menghapus bookmark buatan Pubgen. TOC
baru aktif secara default, sedangkan skrip hanya mendapatkannya bila `toc.generate` diberi
`createBookmarks: true`.

**TOC Paragraph** adalah daftar bertingkat khas sebuah publikasi: halaman naratif (prakata dari lembar `GXX` dan
ulasan bab dari lembar `RXX`) di tingkat pertama, lalu paragraf `Heading 1` dan `Heading 2` dari isi setiap bab di
bawahnya. Tidak ada halaman lain — tabel, grafik, pembatas, maupun keterangan publikasi — yang ikut terdaftar.
Baris halaman naratif memuat baris bab dan judulnya, sehingga barisnya berbunyi `BAB 01 Geografi ......... 2`;
baris bab hanya dihitung kalau kotaknya sendiri berada di atas judul, jadi halaman yang dibuka baris lain di kotak
judulnya tetap memakai teksnya sendiri. Lembar `GXX` yang tidak punya baris judul (hanya tautan RTF) menaruh RTF di
bagian atas halaman, sehingga judul halaman adalah baris **paling besar yang ditengahkan** di antara paragraf-paragraf
awal RTF — yaitu judulnya, yang ditulis sebagai heading Word di sebagian lembar dan sebagai format langsung di
lembar lain. Dengan begitu baris ISSN di atasnya (rata kanan) dan judul publikasi di bawahnya (huruf lebih kecil)
tidak ikut terpakai, dan paragraf kosong di awal RTF pun tidak mengganggu.

Setiap daftar memakai gaya paragrafnya sendiri: `TOC Level 1…n` untuk daftar isi, `TOC Table Level 1…n` untuk
daftar tabel, dan `TOC Chart Level 1…n` untuk daftar grafik. Gaya itu membawa posisi tab dan indentasi daftar
tersebut, sehingga membuat atau membangun ulang satu daftar tidak lagi menggeser baris daftar yang lain.

**Include TOC page in TOC entries** mendaftarkan halaman daftar isi itu sendiri di dalam daftarnya — untuk semua
jenis daftar, termasuk daftar paragraf yang bertingkat.

Satu dokumen boleh memuat beberapa daftar sekaligus — misalnya *Daftar Table* dan *Daftar Grafik* berdampingan.
**Add TOC** membuat daftar di halaman yang sedang dibuka dan menggantikan daftar yang sudah ada di halaman itu
(satu halaman satu daftar).

#### Pilihan Tata Letak Daftar Isi:
1. **Standard Layout**:
   - Format umum buku teks:
     `Tabel 1.1 Luas Wilayah Menurut Desa ........................... 12`
2. **TablePage Layout (Standar Katalog Statistik BPS)**:
   - Diformat khusus mengikuti standar rujukan buku BPS:
     - Judul kolom kiri: `Tabel`
     - Judul kolom kanan: `Halaman`
     - Nomor tabel terpisah rapi: `1.1`
     - Teks judul tabel berinden menggantung (*hanging indent*) agar baris kedua tidak bertumpuk di bawah nomor tabel.
     - Nama bab ditulis tebal (*bold*) tanpa nomor halaman.
     - **Header Berulang Otomatis**: Jika Daftar Isi memanjang lebih dari satu halaman, tulisan `Tabel` dan `Halaman` akan otomatis diulang di bagian paling atas halaman berikutnya!

#### Memperbarui Daftar Isi (Rebuild TOC)
Jika di kemudian hari Anda menambah, menghapus, atau menukar posisi halaman, klik **Rebuild TOC**. Pubgen
memperbarui daftar **di halaman yang sedang dibuka** memakai jenis, judul, dan tata letak daftar itu sendiri,
sehingga daftar lain di dokumen tidak tersentuh. Saat penomoran halaman diubah (Renumber), seluruh daftar di
dokumen ikut diperbarui agar nomor halamannya tetap benar.

---

### Impor Cerita Teks RTF (Page from RTF)
Untuk memasukkan naskah teks panjang seperti *Kata Pengantar*, *Undang-Undang Statistik*, atau *Ringkasan Eksekutif*:
1. Simpan naskah Word Anda ke dalam format Rich Text Format (`.rtf`).
2. Klik **Browse...** lalu pilih berkas `.rtf` tersebut.
3. Klik **Insert RTF Story**.
4. Pubgen akan mengalirkan teks secara otomatis mengikuti batas margin halaman. Jika teks terlalu panjang, Pubgen **secara otomatis membuatkan halaman-halaman baru dan menyambungkan kotak teksnya** hingga seluruh naskah selesai tertampung. Huruf tebal, miring, ukuran font, dan poin balet tetap terjaga rapi.

---

### Menyisipkan Gambar (Page from Image: Objek vs Latar Belakang Penuh)
Memudahkan penempatan foto infografis atau halaman pemisah bab (*Pembatas BAB*):
- **Page margins (Object)**: Menyesuaikan ukuran foto agar pas di dalam batas margin halaman.
- **Page background**: Memperbesar foto hingga memenuhi seluruh bidang kertas (*full-bleed*), memposisikannya di tengah, lalu memindahkannya ke lapisan paling belakang. Sangat cocok untuk halaman pemisah bab yang berlatar gambar penuh.

---

### Penomoran Ulang Halaman & Seksi (Romawi vs Arab)
Buku resmi umumnya terbagi menjadi dua bagian penomoran:
1. **Bagian Awal / Halaman Pendahuluan** (Kata Pengantar, Daftar Isi): Menggunakan angka Romawi kecil (`i, ii, iii...`).
2. **Bagian Isi / Bab Utama** (Mulai dari Bab 1 hingga selesai): Menggunakan angka Arab biasa (`1, 2, 3...`).

#### Cara Penggunaan:
1. Buka halaman Kata Pengantar atau Daftar Isi Anda.
2. Di menu **Page Renumbering**, pilih **Style: Roman (i, ii, iii...)**, Start #: `1`. Klik **Restart page #**.
3. Buka Halaman 1 dari Bab pertama Anda.
4. Pilih **Style: Arabic (1, 2, 3...)**, Start #: `1`. Klik **Restart page #**.
5. Klik **Rebuild TOC**: Seluruh angka halaman di Daftar Isi otomatis diperbarui mengikuti skema penomoran Romawi untuk halaman awal dan Arab untuk halaman isi!

---

## 7. Master Excel: Satu Buku Kerja Menjadi Halaman Jadi

Kartu **1. Data Source & Generate (Master Excel)** di bagian atas panel PubGen mengubah satu berkas `.xlsx` menjadi satu bab utuh — halaman, tabel, grafik, dan sampul — dalam satu tindakan.

| Kontrol | Fungsinya |
|---|---|
| **Auto-generate pages, tables & cover from sheets** | Aktif secara bawaan. Saat berkas dipilih, seluruh alur berjalan: "Page from CSV", tabel setiap sheet dengan opsi bawaannya, setiap halaman grafik, dan sampul dari sheet `COVER`. Matikan untuk hanya mengonversi buku kerja menjadi CSV. |
| **Excel to CSV Data (.xlsx)…** | Pilih buku kerja. Pubgen menulis satu CSV katalog plus satu CSV tabel per sheet data, lalu (dengan auto-generate aktif) membuat halamannya. |
| **Active: …** | Menampilkan nama buku kerja atau katalog yang dimuat beserta jumlah record katalog. |
| **Download … / Download Generated CSVs as ZIP…** | Menyimpan semua CSV katalog dan tabel yang dihasilkan dalam satu `.zip`. |
| Baris status | Melaporkan hasil generate atau kesalahan pertama, plus jumlah kosakata yang dijelaskan di §13. |

### Sheet menjadi apa

| Nama sheet | Menjadi |
|---|---|
| `COVER` | Nilai Publication Cover: `style`, `title1`, `title2`, `year`, `volume`, `no_catalogue`, ISSN/ISBN, `office_name`, `image_1`, `image_lanscape`, `office_logo`, `event_theme`. |
| `DIV` | Halaman pembatas bab (art prosedural atau templat, diwarnai dari tema sheet). |
| `GXX` | Halaman narasi bagian awal (Kata Pengantar, Penjelasan Teknis…). |
| `BXX` | Halaman narasi bagian awal yang juga membawa versi bahasa Inggris. |
| `RXX` | Spread ulasan: badan bahasa Indonesia, plus kolom Inggris pada mode Dual Lang. |
| `XX_XX` | Halaman tabel statistik (`01_01`, `02_03`…), tabelnya disisipkan otomatis. |
| `CXX_XX` | Halaman grafik — vektor bila sheet memuat blok `chart_type`, jika tidak gambarnya (§8). |
| `MXX_XX` | Halaman peta choropleth GeoJSON (§8). |
| `A02` | Baris **Publication Note**: judul `Keterangan Publikasi` plus halaman catatan RTF dari sheet. Tidak menghasilkan CSV tabel. |

Perutean sheet **mengikuti profil** (§12): pola sampul, pembatas, narasi, tabel, dan grafik berasal dari profil aktif, dan Pubgen berpindah profil otomatis saat mengenali nama sheet BRS, laporan keuangan korporat, atau akademik. Pilihan profil eksplisit selalu menang.

---

## 8. Grafik Vektor & Infografis Statistik

Grafik di Pubgen adalah objek dokumen asli — batang, garis, dan poligon vektor dengan teks sungguhan — bukan gambar. Tajam pada zoom berapa pun dan saat dicetak, serta masih bisa diedit setelah dibuat.

Buka pembuat grafik dari **Publication ▸ Vector Chart** (`Ctrl+Shift+V`), baris **Chart Options…** di **Object ▸ Chart Options…**, atau biarkan Master Excel mengubah sheet `CXX_XX` menjadi halaman grafik.

### Sembilan arketipe

| Arketipe | Nilai yang diterima di `chart_type` | Kegunaan umum |
|---|---|---|
| Batang berkelompok | `bar_clustered`, `bar`, `column`, `batang` | perbandingan berdampingan per kategori |
| Batang bertumpuk | `bar_stacked`, `stacked`, `stackedbar`, `stackedcolumn` | bagian dari keseluruhan per kategori |
| Batang horizontal | `horizontal_bar`, `hbar`, `bar_h`, `batanghorizontal`, `ranked` | peringkat antarwilayah |
| Garis | `line`, `garis`, `trend` | deret multi-tahun |
| Area | `area`, `filled`, `arealine` | tren dengan volume |
| Donat | `donut`, `doughnut`, `pie`, `donat`, `lingkaran` | pangsa dari total |
| Piramida penduduk | `population_pyramid`, `pyramid`, `piramidapenduduk`, `piramida` | distribusi umur/jenis kelamin |
| Gauge | `gauge`, `speedometer`, `dial`, `alatukur` | satu metrik terhadap target |
| Peta choropleth | `map`, `choropleth`, `peta`, `geomap`, `thematicmap` | nilai menurut wilayah |

Grafik donat memuat hingga dua seri — satu cincin per seri (misalnya dua tahun) — dengan pita periode di bawah tiap cincin, persentase dua desimal berkoma, dan garis penunjuk ke label di luar irisan kecil.

### Yang ditanyakan dialog grafik

1. **Import from Table** — pilih tabel yang sudah ada di dokumen (daftar berisi `Tabel 01.01 — … (Page N)`), pilih halamannya, lalu tekan **Auto-fill** untuk membaca kategori, seri, dan label dari tabel itu.
2. **Insert Location** — *Selected page*, *After table*, atau *Current page*.
3. **Chart Type & Titles** — arketipe serta **Title (ID)**, kolom dua baris mengikuti format BPS (`Grafik 01.01` di baris 1, judul data di baris 2), dan **Title (EN)** yang dirender sebagai `Figure 01.01 …` miring pada mode Dual Lang.
4. **Data Columns & Rows** — huruf kolom kategori, rentang baris, dan hingga tiga seri, masing-masing dengan huruf kolom serta label legenda Indonesia dan Inggris.
5. **Maps** (khusus choropleth) — peta administrasi bawaan atau berkas `.geojson` sendiri, tema warna, dan contoh CSV desa untuk mencoba mesinnya.
6. **Formatting & Display Options** — *Number (1.234,5)*, *Percentage (%)*, atau *Currency IDR (Rp)*, batas nilai maksimum (kosong = batas "bulat" otomatis), serta **Show Value Labels**, **Show Legend**, **Show Gridlines**.

### Grafik dari Excel

Sheet grafik adalah blok pasangan `key` / `value`. Hanya `chart_type` yang wajib:

```
chart_type        bar_clustered
title             Pertumbuhan Ekonomi Menurut Sektor
title_en          Economic Growth by Sector
category_col      A
series_1_col      B
series_1_label    Pertanian
series_1_label_en Agriculture
series_2_col      C
series_2_label    Industri
data_start_row    5
data_end_row      12
value_format      percent
show_value_labels true
```

Kunci lain yang diterima: `data_start_row` / `data_end_row`, `max_value`, `show_legend`, `show_grid`, `geojson`. Seri 2 dan 3 memakai pola `series_N_col` / `series_N_label` / `series_N_label_en`. Tanpa `chart_type`, sheet ditempatkan sebagai gambar seperti sebelumnya.

Di bagian **Data Table (CSV / TSV)** pada dialog, **Preview** menampilkan baris sebagai grid mirip Excel dengan kolom nomor baris (baris header, yaitu sebelum `data_start_row`, tanpa nomor); **Edit** kembali ke editor CSV mentah. Kedua tampilan membaca data yang sama.

Grafik terindeks otomatis: halaman grafik vektor muncul di **Daftar Grafik** seperti gambar lainnya. Halaman peta juga bisa menjadi lapisan peta dekoratif di belakang teks dan logo sampul.

---

## 9. Header & Footer Setup

**Publication ▸ Header & Footer Setup** membuka dialog templat. Header dan footer adalah objek dokumen, jadi milik halaman, bukan kotak teks.

- **Style** — bawaan **Modern Minimal**, **Editorial Book**, dan **Corporate Report**, ditambah templat yang Anda simpan sendiri (bertanda **★**). Arahkan kursor ke baris atau tombol mata untuk pratinjau.
- **Sided** — dua sisi (kiri/kanan bercermin) atau satu sisi.
- **H. Off / F. Off** — jarak header dan footer dari tepi halaman, dalam poin.
- **Scope** — seluruh dokumen, satu seksi (**Sections…**), atau rentang halaman.
- **Teks Header / Footer** — kolom tunggal, kiri, dan kanan. Menerima `{page}`, `{section}`, dan `{runningHeader}`; karakter tab memisahkan dua bagian pada kolom tunggal.
- **Objects** — garis header dan garis footer beserta ketebalannya, serta bilah aksen atas (tinggi dan bleed).
- **Warna** — primary, accent, dark, rule, dan text.
- **Save As New Template…** menyimpan pengaturan saat ini sebagai templat baru; tombol hapus menghapus templat kustom.
- **Apply Header & Footer** menerapkannya ke dokumen; **Remove from Document** menghapusnya.

**Halaman BRS, sejak 0.15.2-pubgen.0.8.2:**
- Teks footer tetap tercetak meski warna swatch-nya tersimpan dengan penulisan heksadesimal berbeda
  (`#f68839` vs `#F68839`); run yang warnanya tidak menunjuk swatch mana pun dicetak hitam, bukan
  menghilang (`[None]` tetap tanpa warna).
- Nomor halaman berjalan menempel di margin dalam (sisi punggung), sejajar dengan teks footer, dan tetap
  tercetak meski margin tersebut lebih sempit daripada bingkai nomornya.
- Galat sampul belakang, facing pages, dan `layout.headerFooter.apply` yang muncul saat menghasilkan
  keluaran BRS kini masuk ke log, tidak lagi ditelan.

Publication Compiler dapat menerapkan preset untuk Anda: `"headerFooter": { "preset": "book", "scope": "body" }` (§10).

---

## 10. Publication Compiler (Pengikat Multi-Bab)

Kartu **Publication Compiler** di bagian atas panel membangun seluruh publikasi dari satu manifest. Daripada membuka sepuluh buku kerja bab satu per satu, Anda mendeskripsikannya sekali di `pubgen_project.json` lalu menekan **Compile**.

- **Manifest** — ketik jalurnya atau pakai **Open…**. Manifest terakhir yang dibuka diingat dan dipakai saat kolom kosong. Membuka manifest versi 2 memulihkan profil dan pengaturan generate yang tertanam kembali ke panel.
- **New…** — formulir pembuat proyek: judul publikasi, mode dwibahasa, jalur simpan, gaya dan tema sampul, daftar bab, margin, penomoran halaman, dan ekspor PDF. Hasilnya `pubgen_project.json` yang siap dijalankan.
- **Save / Save As** — **Publication ▸ Save Publication Project** (`Ctrl+Shift+S`) menulis kembali state panel ke manifest yang tadi dibuka; bila publikasi dihasilkan langsung dari Excel, manifest baru disusun dari daftar workbook aktif. **Save Publication Project As…** selalu menanyakan jalur. Menyimpan selalu menanamkan resep versi 2 (lihat di bawah), sehingga berkas itu saja sudah cukup untuk mereproduksi publikasi.
- **Compile** — menjalankan alur dengan bilah progres dan tombol **Cancel** yang berfungsi. Tanda titik menandai baris menu Publication selama proses berjalan.
- Build yang gagal atau dibatalkan tidak menyentuh dokumen sebelumnya: berkas hasil disimpan pada langkah kedua terakhir. Dokumen yang sudah terbuka di tab tidak pernah ditimpa — build dilewati.

### Manifest

```json
{
  "version": 2,
  "publicationTitle": "Kecamatan Karawang Timur Dalam Angka 2026",
  "bilingual": true,
  "profile": "bps_dda",
  "output": {
    "document": "build/karawang-timur.designcraft",
    "pdf": "build/karawang-timur.pdf"
  },
  "document": {
    "preset": "A4",
    "facingPages": true,
    "bleedMm": 3,
    "marginsMm": { "top": 20.2, "bottom": 20, "inside": 19, "outside": 15 }
  },
  "cover": {
    "source": "workbooks/BAB_01_2025.xlsx",
    "style": 0,
    "themePreset": 0,
    "includeInside": true,
    "includeBack": true
  },
  "frontMatter": { "workbook": "" },
  "chapters": [
    { "chapter": 1, "path": "workbooks/BAB_01_2025.xlsx", "title": "Geografi" },
    { "chapter": 2, "path": "workbooks/BAB_02_2025.xlsx", "title": "Pemerintahan" }
  ],
  "pagination": { "frontMatterFormat": "lowerRoman", "bodyFormat": "arabic", "restartAtBody": true },
  "toc": {
    "placement": "afterFrontMatter",
    "lists": ["contents", "tables", "charts"],
    "titleBilingual": true,
    "hangingIndent": true
  },
  "headerFooter": { "preset": "book", "scope": "body" },
  "build": { "keepIntermediate": true, "exportPdf": true }
}
```

Semua jalur relatif — buku kerja bab, sumber sampul, berkas keluaran — diselesaikan terhadap folder manifest. Kunci yang tidak dikenal diabaikan, dan setiap bagian boleh dihilangkan untuk memakai bawaannya.

### Resep versi 2

Manifest versi 2 adalah resep lengkap yang berdiri sendiri: berkas yang sama yang menjalankan kompilasi juga merekam persis bagaimana halaman-halamannya dibuat. Tiga blok tambahan, semuanya opsional dan dikelola panel untuk Anda:

- **`profileData`** — seluruh profil aktif disalin ke dalam manifest, termasuk profil kustom (id `profile` saja tidak cukup portabel). Geometri, rute sheet, nomenklatur, dan gaya tabel ikut verbatim, sehingga kompilasi ulang hanya butuh berkas ini.
- **`generateSettings`** — setiap switch generate seperti posisi panel saat ini: pemetaan kolom CSV (tipe/nomor/judul/file/template dan delimiter), gaya serta penempatan tabel, blok header & footer lengkap (teks, garis, accent bar, warna), teks dan warna sampul, gaya TOC, locale, dan jalur glosarium. Saat kompilasi blok ini menjadi kata terakhir untuk field yang disebutnya; saat **Open…** panel dipulihkan darinya, sehingga pekerjaan berlanjut persis seperti sebelumnya.
- **`pagePlan`** — satu entri per halaman hasil, ditulis otomatis ketika kompilasi selesai: halaman mana berisi apa (`frontCover`, `insideCover`, `frontMatter`, `toc`, `divider`, `table`, `chart`, `narrative`, `blank`, `backCover`), bab, nomor, judul, dan berkas katalog sumber barisnya. Halaman kosong sisipan untuk mulai bab genap juga tercatat, jadi nomor halaman cocok dengan dokumen nyata.

Urutan preseden bila semuanya ada: profil tertanam diterapkan lebih dulu, field manifest sendiri (`bilingual`, gaya/tema sampul, hanging indent TOC) mengalahkannya, lalu `generateSettings` terakhir menimpa field panel yang disebutnya. **Save** / **Save As** selalu menanamkan versi 2; **New…** juga menulis berkas versi 2.

Manifest versi 1 dikompilasi persis seperti sebelumnya: tanpa `profileData`/`generateSettings` tidak ada tambahan yang diterapkan, dan berkas itu mempertahankan geometri serta pengaturan babnya sendiri. Tulis-ulang otomatis setelah kompilasi hanya menambahkan `pagePlan` (dan stamp versi) — tidak pernah menulis resep — jadi menjalankan ulang manifest lama hasilnya identik.

```json
"pagePlan": [
  { "page": 1, "kind": "frontCover", "source": "workbooks/BAB_01_2025.xlsx" },
  { "page": 8, "kind": "divider", "chapter": 1, "title": "Geografi" },
  { "page": 9, "kind": "blank", "chapter": 1 },
  { "page": 10, "kind": "table", "chapter": 1, "number": "01.01",
    "title": "Luas Wilayah Menurut Desa", "source": "c1_catalog.csv" }
]
```

### Urutan kerja satu kompilasi

1. Dokumen baru dengan ukuran halaman, halaman berhadapan, margin, dan bleed dari manifest (margin profil mengisi bila manifest masih memakai bawaan).
2. Halaman induk untuk badan.
3. Sampul depan dan (opsional) sampul dalam, dari sheet `COVER`.
4. Bagian awal, bernomor Romawi kecil bila `restartAtBody` aktif.
5. Placeholder daftar isi untuk daftar yang diminta.
6. Setiap bab berurutan: pembatas, ulasan, grafik, tabel — nomor badan dimulai lagi dari Arab 1 dan berlanjut antar bab.
7. Sampul belakang.
8. Daftar isi/daftar tabel/daftar grafik, penomoran halaman, dan running header.
9. Simpan, lalu ekspor PDF bila `build.exportPdf` aktif.
10. Rencana halaman per halaman yang sebenarnya ditulis kembali ke `pagePlan` di manifest (lihat di atas), sehingga berkas merekam apa yang benar-benar dihasilkan kompilasi.

Compiler hanya tersedia di aplikasi desktop: build web menyatakan bahwa kompilasi memerlukan aplikasi desktop. Lewat control channel atau skrip: `{"command":"pubgen.compileProject","params":{"path":"…/pubgen_project.json","pdf":"…/out.pdf"}}`; tambahkan `"sync": false` agar berjalan bertahap di panel.

PDF yang dihasilkan adalah ekspor biasa. Preset **Print (PDF/X-4)** dan **Web** khusus Pubgen belum tersedia — untuk sekarang ekspor lewat **File ▸ Export PDF…**.

---

## 11. Audit Publication (Preflight QA)

**Publication ▸ Audit Publication** (`Ctrl+Shift+Alt+A`), atau tombol **Audit Publication** di header panel, menjalankan daftar periksa publikasi sebelum dikirim ke percetakan atau dipublikasikan daring.

| Aturan | Yang diperiksa | Tingkat |
|---|---|---|
| `PRF-01` | Teks terpotong di dalam sel tabel asli (kolom terlalu sempit, baris terlalu pendek). | Error |
| `PRF-02` | Story overset: narasi meluap tanpa frame lanjutan. | Error |
| `PRF-03` | Baris `Sumber:` / `Catatan:` yang kosong setelah titik dua. | Warning |
| `PRF-04` | Penomoran tabel dan grafik: nomor loncat dan ganda, dikelompokkan per jenis dan bab (pasangan dwibahasa pada satu halaman bukan duplikat). | Warning |
| `PRF-05` | Kesetaraan dwibahasa: halaman ulasan yang badan Inggrisnya kosong, placeholder, atau masih teks Indonesia. | Warning |
| `PRF-06` | Gambar raster di bawah ambang DPI profil yang dipilih. | Warning |
| `PRF-07` | Khusus cetak: grafis melewati tepi trim tanpa bleed 3 mm, dan teks dalam 5 mm dari spine (atau melewatinya). | Error |

- **Digital (online PDF)** — ambang 150 ppi, tanpa pemeriksaan spine/bleed.
- **Print (press)** — ambang 300 ppi plus pemeriksaan spine dan bleed.

Klik baris mana pun untuk memilih objek bermasalah dan melompat ke halamannya. Tombol **FP / IG** memutar tag — *false positive* atau *ignored*. Baris bertag meredup, bisa disembunyikan dengan **hide tagged**, dan tidak lagi dihitung di ringkasan; tag dikunci berdasarkan aturan dan pesan sehingga bertahan setelah audit ulang maupun regenerasi. **Min ppi** menimpa ambang profil, dan **Re-run** menyegarkan daftar. Dialog juga menjalankan ulang sendiri bila dokumen berubah sejak audit terakhir, sehingga baris tidak pernah menunjuk objek yang sudah tidak ada.

---

## 12. Publication Profiles (Profil Publikasi)

Profil adalah gaya rumah publikasi yang dideklarasikan sekali: sheet mana berperan sebagai apa, apa namanya, geometri halaman, struktur bagian awal, dan gaya tabel. Ganti profil, buku kerja yang sama menghasilkan publikasi berbeda.

| Profil | Untuk | Geometri | Tabel |
|---|---|---|---|
| **BPS Daerah Dalam Angka** (`bps_dda`) | Buku tahunan KDA/KCDA resmi (bawaan) | A4, halaman berhadapan, 20,2 / 20 / 17 / 17 mm | baris nomor kolom, palet tema, pembatas bab |
| **BPS Berita Resmi Statistik** (`bps_brs`) | Rilis pers dan rilis berkala | A4, halaman berhadapan, atas/bawah 18 mm, dalam/luar 20 mm | tanpa nomor kolom, baris zebra |
| **Laporan Tahunan Korporat** (`corporate_annual`) | Laporan tahunan dan keberlanjutan | A4, berhadapan, 25 / 25 / 22 / 18 mm, label `Section` / `Table` / `Figure` | hanya garis horizontal, corporate navy |
| **Monograf Akademik & Riset** (`academic_monograph`) | Kertas kerja, policy brief, LKIP/LAKIP | A4, berhadapan, 25 / 25 / 25 / 20 mm, `Gambar` untuk figur | tabel tiga garis gaya APA, monokrom |

Cara memakainya:

- **Header panel** — dropdown profil, lencana **Auto-detect** saat Pubgen mengenali buku kerja, ringkasan satu baris (ukuran halaman, margin, nomor kolom), dan **Sesuaikan…** untuk kustomisasi.
- **Publication Tools ▸ Publication Profiles** — daftar yang sama dengan tanda centang, **Customize Active Profile…**, dan **Apply Profile Margins**.
- **Publication Tools ▸ Page & Layout Utilities ▸ Standard BPS Margins** (`Ctrl+Shift+M`) — menerapkan margin profil aktif (DDA: 20,2 / 20 / 17 / 17 mm).
- Compiler mematuhi `"profile"` di manifest (§10).

**Kustomisasi** mengubah profil aktif di tempat: ukuran halaman dan halaman berhadapan, empat margin, prefiks bab/tabel/grafik, judul daftar isi dan daftar, label sumber dan catatan, penomoran bagian awal, pembatas bab, sampul dalam dan belakang, serta gaya tabel. **Apply to this session** menyimpan perubahan; **Reset to BPS DDA** kembali ke bawaan.

Dua batasan yang perlu diketahui: profil kustom hanya bertahan selama sesi (pilihan aktif tidak disimpan antar peluncuran), dan profil belum bisa diimpor atau diekspor sebagai berkas.

---

## 13. Terjemahan AI & Memori Terminologi

Pubgen menerjemahkan publikasi berbahasa Indonesia ke bahasa Inggris dengan model chat yang kompatibel dengan OpenAI pilihan Anda, dan menyimpan setiap keputusan di dalam paket proyek. Terjemahan disiapkan **sebelum** kompilasi: tahap **Translate Worksheet** di Orchestrator mengisi teks Inggris dan Anda mengulasnya. Halaman yang dihasilkan dari lembar kerja Orchestrator (**Generate Publication**) lalu merender teks Inggris itu — judul, keterangan, catatan, sel tabel yang berpasangan, dan badan narasi Inggris. Jalur kompilasi manifest/`pgs-cli compile` tidak membaca memori terjemahan (lihat batasan). Tindakan per halaman di dalam dokumen tetap tersedia untuk membetulkan satu halaman secara manual.

Semua di bawah ini memerlukan build daring (`--features pubgen,ai-translate-online`; aplikasi Studio mengaktifkannya) dan penyedia yang sudah dikonfigurasi. Model NLLB luring tidak dapat berjalan di build ini — baris **Offline on this computer** di dialog penyiapan menyatakannya.

### Penyiapan

Buka **Publication Tools ▸ AI Translate ▸ Setup…**, atau tekan **AI Translator** di header panel Pubgen. Dialog **Translate with AI — setup** punya dua tab, **Setup** dan **Terminology**. Pilih salah satu dari empat baris, isi kolomnya, lalu tekan **Use AI**: satu permintaan kecil yang benar-benar berjalan membuktikan endpoint dan id model, setelah itu pengaturan disimpan dan penyedia tersebut siap dipakai.

- **Online — Groq (free account)** — kunci gratis dari [console.groq.com/keys](https://console.groq.com/keys). **Refresh models** mengisi daftar dari akun Anda (endpoint speech-to-text, text-to-speech, embedding, dan safety disembunyikan); bawaannya `llama-3.3-70b-versatile`. Teks katalog dikirim ke cloud Groq, dan batas paket gratis membuat pekerjaan besar berjalan lebih lama, bukan gagal — 16 unit per permintaan, hingga tiga percobaan ulang setelah `429`.
- **Custom API (OpenAI-compatible)** — endpoint chat apa pun: base URL (skema `http://` atau `https://` wajib dan tidak pernah ditebak), kunci opsional, dan model. **Refresh models** membaca `/models` endpoint tersebut.
- **Local AI (Ollama, LM Studio…)** — server `/v1` lokal, bawaannya `http://localhost:11434/v1` (Ollama); LM Studio dan llama.cpp bekerja dengan cara yang sama. Tanpa kunci, dan tidak ada yang keluar dari komputer.
- **Offline on this computer** — hanya keterangan: berkas NLLB-200 belum disambungkan ke build ini, jadi baris ini tidak bisa menerjemahkan. Gunakan salah satu dari tiga yang di atas.

Tempat pengaturannya: di DesignCraft berupa preferensi penyedia di `prefs.json` di folder pengaturan (`DesignCraftData` untuk instalasi portabel). PubGen Studio menyimpan salinannya sendiri di `settings.json` di bawah `%APPDATA%\pubgen-studio` (Windows), `$XDG_CONFIG_HOME/pubgen-studio` atau `~/.config/pubgen-studio`, dan memuatnya saat mulai. Kunci tersimpan apa adanya di berkas itu; kunci tidak pernah ditulis ke dokumen, paket `.pubgen`, memori terjemahan, baris log, atau pesan kesalahan.

### Lembar Kerja Terjemahan (sebelum kompilasi)

Di dock kanan Orchestrator, tab **Profil & Eksekusi** (antarmuka Inggris: **Profile & Execution**), ada tombol **Translate Worksheet** di bawah kotak profil publikasi. Tombol ini diredupkan sampai ada penyedia yang dikonfigurasi dan lembar kerja berisi minimal satu kartu, tetapi tetap bisa ditekan: bila ada kartu dan belum ada penyedia, tahapnya tetap menyelesaikan kecocokan memori dan glosarium secara lokal, dan sisa yang belum dikenal melaporkan bahwa belum ada penyedia yang dikonfigurasi. Setelah penyedia dikonfigurasi, satu tekan memulai pekerjaan latar belakang:

1. Kumpulkan unit yang dapat diterjemahkan dari setiap kartu (tabel di bawah).
2. Selesaikan apa yang bisa diselesaikan secara lokal: entri memori terjemahan (asal mana pun), atau istilah glosarium resmi yang cocok utuh. Unit-unit itu dihitung sebagai digunakan ulang (*reused*) dan tidak memakan permintaan; kecocokan glosarium juga masuk ke memori sebagai *Imported*.
3. Samarkan sisanya — istilah glosarium dan angka menjadi placeholder — lalu kirim hanya yang belum dikenal ke penyedia, 16 unit per permintaan.
4. Pulihkan placeholder, terapkan glosarium resmi, dan jalankan sensus angka (di bawah). Unit yang gagal dihitung sebagai gagal, dan tidak ada yang ditulis untuknya.
5. Simpan setiap target yang diterima di memori sebagai *AI draft*, dan tulis bahasa Inggris bertipe judul ke kartunya sebagai **Judul EN**.
6. Catat satu baris di LogEksekusi: translated / reused / skipped / failed.

Tombol menampilkan progres (`Menerjemahkan dengan AI… 12/84`, berbahasa Indonesia di kedua bahasa antarmuka) dan bilah status mengulang totalnya. Bila semua unit sudah dikenal, tidak ada permintaan yang keluar dari mesin. Tekan **Generate Publication** (atau **Generate & Publish PDF**) sesudahnya: generate dari lembar kerja merender teks Inggris yang tersimpan pada halaman baru.

### Yang diterjemahkan (per jenis kartu)

| Kartu | Dikirim ke model | Bahasa Inggris disimpan di | Dirender oleh Generate |
|---|---|---|---|
| **Cover** | judul publikasi dan baris kedua sampul | **Judul EN** kartu (data sampul) | baris judul Inggris sampul |
| **Narrative** | judul, dan setiap paragraf tidak kosong dari badan RTF yang disiapkan | **Judul EN**; satu entri memori per paragraf | judul bab Inggris; badannya dibangun ulang dari memori (atau RTF `file_en` bila kartu menyebutkannya) |
| **Divider** | judul (nomornya disamarkan, tidak diterjemahkan) | **Judul EN** | judul Inggris dari templat pembatas |
| **Table** | judul; setiap sel baris pertama (masing-masing dipecah pada `--`); sel pertama setiap baris berikutnya — label baris, atau baris catatan/sumber yang terdeteksi otomatis | **Judul EN**; satu entri memori per header, label, dan catatan | judul dan baris catatan/sumber, serta sel header dan baris yang berpasangan; tabel langsung BRS tetap satu bahasa (lihat batasan) |
| **Chart** | judul dan label seri | **Judul EN**; memori | judul grafik Inggris |
| **MapChart** | judul; kolom `title` dari sheet peta | **Judul EN**; memori | judul peta — kolom `title_en` di sheet peta tetap menang |
| **Image** | keterangan, atau judul bila tidak ada keterangan | **Judul EN** | keterangan di bawah grafik |
| **Toc** | hanya judul daftar itu sendiri; entri mewarisi bahasa Inggris kartunya dan tidak pernah diterjemahkan sendiri | **Judul EN** | judul Inggris daftar |
| **Header/Footer** | belum ada: `UnitRole::HeaderFooter` dideklarasikan tetapi tidak ada jenis kartu yang mengumpulkan baris tersebut | — | `{title_en}` di templat header/footer mencetak judul publikasi yang diterjemahkan |

**Tidak pernah diterjemahkan** — unit tidak dikirim bila:

- kosong atau hanya spasi;
- angka sendirian (`1.234,56`, `(1)`, `2026`, `12,5%`, `-`);
- pengenal — ISSN/ISBN, kode katalog (`Katalog BPS: …`), URL, alamat e-mail, jalur yang berakhiran ekstensi berkas yang dikenal;
- nama diri yang dilindungi — nama wilayah GeoJSON pada kartu peta (`nmdesa`/`nmkec`), serta nama instansi, kantor, dan kontak pada sampul;
- sudah dwibahasa (mengandung ` / ` atau pemisah baris paksa) atau sudah dikenal (teks yang sama hanya dikumpulkan sekali).

Baris header dan footer juga tidak dikumpulkan: `UnitRole::HeaderFooter` ada, tetapi tidak ada jenis kartu yang menghasilkannya, sehingga teks header/footer tetap berbahasa Indonesia; token `{title_en}` tetap mencetak judul yang diterjemahkan.

Metadata sampul tidak pernah dikumpulkan sama sekali: tahun, volume, katalog, ISSN/ISBN, nomor/tanggal/bulan rilis, instansi, alamat kantor, serta nama, telepon, e-mail, dan foto PIC. Nilai sumbu dan label data grafik, sel angka tabel, nomor halaman daftar isi, serta batas klasifikasi dan angka legenda peta digambar dari angka, bukan teks. Angka di dalam unit yang diterjemahkan (judul, catatan) disamarkan dan kembali identik byte demi byte.

### Gerbang ulasan

Tab ketiga di dock kanan adalah **Ulasan Terjemahan** (antarmuka Inggris: **Translation Review**). Tab ini menampilkan satu baris per draf AI yang belum diulas: sumber Indonesia dalam huruf tebal, kolom Inggris yang dapat diedit, tombol **Accept** dan **Reject**.

- **Accept** menyimpan target dan menandai entri sebagai *Reviewed*. Bila Anda mengedit kolomnya, teks hasil editan menggantikan draf dan juga ditandai *Reviewed*.
- **Reject** menghapus entri, sehingga proses berikutnya dapat menerjemahkan teks itu lagi.
- Kedua tindakan menandai proyek berubah; simpan paket untuk mempertahankannya.

Editor kartu menampilkan status di samping **Judul EN:** (antarmuka Inggris: **Title EN:**; kolom ini hanya muncul di dokumen dwibahasa atau Inggris) — lencana **AI draft** dengan tombol **Accept** tersendiri, atau **Reviewed** (label ini berbahasa Inggris di kedua bahasa antarmuka). Entri *Reviewed* tidak pernah ditimpa oleh proses AI berikutnya: target baru dari model dibuang dan yang sudah diulas dipertahankan. Kecocokan glosarium tidak menampilkan lencana — hasilnya deterministik, bukan draf.

### Memori terjemahan

Setiap unit yang diterima disimpan di `translation_memory.json` di dalam paket `.pubgen`: sumber, target, asal, peran, dan waktu. Di berkas, asalnya ditulis `ai` (draf), `reviewed` (keputusan manusia), dan `imported` (kecocokan glosarium utuh).

- Pencarian mengabaikan spasi berlebih dan beralih ke padanan huruf besar-kecil; entri *Reviewed* atau *Imported* menang atas draf AI dengan sumber yang sama.
- Memori dibatasi 100.000 entri per paket. Melewati batas itu unit baru tidak disimpan; entri lama masih bisa diganti.
- Paket yang ditulis sebelum memori ada akan terbuka dengan memori kosong.
- Membuka kembali proyek memuat memori ke lembar kerja: **Translate Worksheet** memakai ulang setiap unit yang sudah dikenal tanpa satu pun permintaan ke penyedia dan hanya mengirim yang baru atau berubah. Proses kedua biasanya tidak memakan biaya.

### Angka, penyamaran, dan glosarium

- Istilah glosarium dan angka diganti dengan placeholder `[[n]]` sebelum permintaan (paling banyak 512 per unit) dan dipulihkan sesudahnya. Pemulihan bersifat ketat: placeholder yang hilang, ganda, berubah urutan, atau dibuat-buat menolak unit tersebut alih-alih merusak sebuah statistik.
- Format angka Indonesia tidak pernah mencapai model, sehingga `1.234,56` dan `12,5%` bertahan persis.
- Setelah penyamaran dibuka, setiap deret angka di sumber dibandingkan dengan target (sensus angka). Perbedaan apa pun menolak unit itu: tidak ditulis ke kartu atau memori, dan dihitung sebagai gagal.
- Glosarium resmi diterapkan pada target secara deterministik sebelum sensus, sehingga model yang mengabaikan prompt tidak bisa mengirim istilah tidak baku.

### Menerjemahkan halaman

Tindakan di dalam dokumen tetap ada untuk satu halaman. Mode Dual Lang harus aktif (**Publication Tools ▸ Dual Language Mode**, `Ctrl+Shift+L`) dan penyedia sudah dikonfigurasi. Lalu:

- **Translate this Page** di panel Pubgen berubah menjadi **Translate Table on this Page** pada halaman tabel dan **Translate Review on this Page** pada halaman ulasan `RXX`; **Publication Tools ▸ AI Translate** menawarkan tindakan yang sama plus **Translate Table Pages…** untuk rentang halaman (dialog **Translate Table Pages (Batch)**).
- Halaman ulasan mendapat judul bab dan badan kanannya diganti bahasa Inggris, gaya paragraf dipertahankan. Halaman tabel mendapat judul, sel header, dan kotak sumber/catatan diterjemahkan di tempat, bahasa Inggris di baris baru dengan huruf miring.
- Bilah progres dan **Cancel** ada di baris status header panel; hasilnya di-cache, jadi proses kedua atas baris yang sama berjalan seketika.

### Memori terminologi

Glosarium resmi menjaga keluaran AI tetap memakai istilah statistik baku — *Kecamatan* → *Subdistrict*, *PDRB* → *GRDP*, *Luas Wilayah* → *Total Area*.

- Glosarium bawaan ada di `assets/pubgen/bps_glossary.json`. Urutan pencarian: jalur tersimpan di preferensi, lalu aset, lalu folder build. Berkas hilang atau rusak menjadi glosarium kosong, bukan kesalahan.
- Glosarium disuntikkan ke prompt (maksimal 200 istilah, `id = en`), menutupi istilah utuh dalam satu permintaan, dan diterapkan **secara deterministik pada sel utuh** setelah terjemahan.
- Tab **Terminology** di dialog penyiapan AI adalah editor lengkap: cari, tambah, ubah, hapus, **Import CSV…** (dua kolom — Indonesia, Inggris — dengan koma, titik koma, tab, atau pipa; header opsional), **Reset to bundled**, dan **Save…** ke `bps_glossary.json` milik Anda.
- **Collect Vocabulary** membaca halaman hasil generate (header, label baris, judul, baris catatan dan sumber, serta rangkaian frasa) dan menambahkan istilah Indonesia yang ditemukan dengan kolom Inggris kosong; setiap generate Excel melakukannya otomatis dan melaporkan `Vocabulary: N new term(s) collected`.
- **Fill AI Drafts** mengisi sel Inggris kosong itu dari model, istilah per istilah. Kotak **Auto** di sampingnya mengulang langkah ini setelah setiap generate.
- **Fix Terms** menerapkan glosarium pada terjemahan yang sudah ada di halaman terpilih; **Retranslate (Glossary)** membetulkan istilah tersebut lalu menerjemahkan ulang hanya teks yang ditandai glosarium (satu batch permintaan).

### Terjemahan tanpa antarmuka dengan pgs-cli

```sh
pgs-cli translate <PROJECT.pubgen> --provider <groq|custom|local> --model <MODEL> \
    [--base-url <URL>] [--key-env <VARIABLE>] [--dry-run]
```

- `--provider` adalah `groq`, `custom`, atau `local`; `offline` ditolak.
- `--base-url` opsional untuk `groq` (endpoint Groq menjadi bawaan) dan wajib untuk `custom` dan `local`.
- `--key-env` menamai variabel lingkungan yang menyimpan kunci — wajib untuk `groq` dan `custom`, tidak wajib untuk `local`; bila diberikan, variabelnya tetap dibaca untuk penyedia apa pun, sehingga variabel yang tidak disetel atau kosong menjadi kesalahan. Sengaja tidak ada opsi yang menerima kunci itu sendiri.
- `--dry-run` menghitung unit lalu berhenti: tanpa jaringan, tanpa membaca lingkungan, tanpa menulis paket.
- Laporannya berupa JSON di stdout — `units` (dikumpulkan), `translated` (target AI baru tersimpan), `reused` (kecocokan memori), `skipped` (kecocokan glosarium utuh), dan `failed`, masing-masing menyebut unit dan alasannya.
- Status keluar non-nol bila ada unit yang gagal. Hanya memori yang ditulis balik; pengaturan kartu dan isi paket tidak disentuh, sehingga GUI tetap menampilkan draf baru untuk diulas.

### Batasan yang perlu diketahui

- **Halaman tabel langsung BRS tetap satu bahasa.** Impor sheet BRS merender tabel semacam itu dengan judul dan sel satu bahasa Indonesia; hanya jalur tabel templat (DDA) yang menulis judul tabel dwibahasa dan baris catatan/sumber berpasangan.
- **Sel tabel Inggris dan badan narasi Inggris dirender oleh Generate, bukan oleh kompilasi manifest.** Halaman yang dihasilkan dari lembar kerja Orchestrator memasangkan setiap sel header dan baris dari memori (bahasa Inggris di baris kedua) dan membangun ulang badan narasi Inggris; jalur kompilasi manifest/`pgs-cli compile` tidak membaca memori, jadi merender sel dan badan berbahasa Indonesia. Tidak ada sakelar per halaman terpisah untuk ini: tahap **Translate Worksheet** mengisi memori, dan Generate membacanya otomatis. Anda tetap bisa membetulkan satu halaman tabel dengan tindakan tabel di dalam dokumen, atau menyebut RTF Inggris di `file_en` kartu.
- **Baris header dan footer belum diterjemahkan.** `UnitRole::HeaderFooter` dideklarasikan tetapi tidak ada jenis kartu yang mengumpulkan baris tersebut, sehingga teks header/footer tetap berbahasa Indonesia; `{title_en}` di templat tetap mencetak judul publikasi yang diterjemahkan.
- **Paragraf narasi tanpa bahasa Inggris yang bisa dipakai mempertahankan teks Indonesianya.** Saat badan Inggris dibangun ulang dari memori, paragraf yang targetnya hilang, kosong, atau akan menambah pemisah baris tetap memakai paragraf Indonesia; jumlah paragraf dan setiap gaya paragraf dipertahankan, dan sisa badan tetap terbit.
- **Deteksi judul Inggris membutuhkan gaya paragraf.** Dalam spread narasi, judul dikenali dari gaya paragrafnya (**Title**, **Heading 1**, **Heading 2**). Dokumen Indonesia lama yang paragrafnya tidak memakai gaya tersebut jatuh ke heuristik teks: judul Indonesia yang dikenal, plus paragraf pendek berawalan `A. `, `B. `, atau `C. ` yang dikenali sebagai **Title**.
- **Kompilasi manifest tidak menerjemahkan.** `pubgen.compileProject` dan `pgs-cli compile` mulai dari keadaan generasi baru: keduanya tidak menjalankan tahap lembar kerja dan tidak membaca memori, jadi hanya merender kolom Inggris milik buku kerja itu sendiri dan glosarium. Lakukan Generate dari Orchestrator untuk bahasa Inggris dari AI.
- **TLS hanya memercayai root publik.** Klien HTTP adalah ureq 2 dengan root store Mozilla yang dikompilasi ke dalamnya (webpki-roots); klien tidak membaca certificate store sistem operasi. Endpoint di balik CA privat — gateway internal atau proxy korporat — gagal dengan kesalahan sertifikat. Gunakan Local AI melalui `http://localhost` biasa, atau sertifikat dari CA yang dipercaya publik.
- **Model luring tidak ada di build ini**, apa pun yang dilaporkan panel perangkat keras.

> **Tidak ada di produk:** peringkas narasi *Draft Review* yang lama sudah dihapus pada Oktober 2026. Pubgen tidak menyusun prosa bab dari angka tabel saat ini; pekerjaan AI-nya adalah terjemahan dan terminologi. Bila perlu paragraf ulasan, tulis sendiri lalu tempatkan sebagai RTF.

---

## 14. Tutorial Praktis Langkah demi Langkah

### Tutorial 1: Menyusun Publikasi Lengkap dalam 3 Menit

Berikut alur kerja praktis menyusun publikasi statistik dari nol hingga selesai:

1. **Membuat Dokumen Baru**:
   - Tekan tombol pintas `Ctrl+N` (Menu `File` ▸ `New Document`). Pilih ukuran `A4`, centang *Facing Pages*.
2. **Membuat Sampul Depan**:
   - Buka **Publication ▸ Publication Cover…**.
   - Pilih gaya **`⬡ Hexagon`** (atau arahkan kursor ke pil gaya untuk melihat pratinjau).
   - Isi judul: `KARAWANG TIMUR` dan tahun: `2026`.
   - Klik **Generate Cover Page**. Sampul langsung jadi di Halaman 1!
3. **Membuat Halaman Judul Bab**:
   - Buka **Publication Tools ▸ Manual Ingest & Tables ▸ Page from CSV…**.
   - Klik **Browse...** lalu pilih berkas contoh `samples/KBDA2026_chapters.csv`.
   - Pilih preset: `1 Row · 3 Columns`.
   - Klik **Generate Pages**. Sebanyak 28 halaman judul bab otomatis terbentuk!
4. **Memasukkan Tabel Data**:
   - Pindah ke Halaman 2 dokumen.
   - Buka **Publication Tools ▸ Manual Ingest & Tables ▸ Table from CSV…**.
   - Klik **Browse...** lalu pilih berkas `samples/kbda_2005.csv`.
   - Pilih gaya: `Horizontal Rules (Booktabs)`. Penempatan: `At page (below title)`.
   - Centang opsi `[x] Condition rules (Jumlah, Tahun, Kab, Kec...)`.
   - Klik **Insert Table**. Tabel statistik langsung terpasang rapi di bawah judul!
5. **Membuat Daftar Isi**:
   - Di **Publication Tools ▸ Page & Layout Utilities…**, klik **Add Blank Page**.
   - Buka **Publication ▸ Table of Contents…**, lalu pilih TOC style: `TOC Table` (kolom Judul otomatis terisi `Daftar Table`), pilih
     Layout: `TablePage`.
   - Klik **Add TOC**. Daftar isi langsung tercipta lengkap dengan nomor halamannya! Untuk daftar grafik, pindah ke
     halaman berikutnya lalu pilih TOC style: `TOC Chart` dan klik **Add TOC** lagi.
6. **Mengekspor ke PDF**:
   - Buka menu utama `File` ▸ `Export` ▸ `PDF (Print)`. Publikasi Anda siap untuk dicetak atau disebarluaskan secara digital!

---

### Tutorial 2: Mendesain Sampul Kustom dengan Foto & Warna Sendiri

Ingin menyesuaikan sampul dengan identitas visual daerah Anda?

1. Pada dialog **Publication Cover**:
   - Pilih gaya sampul, misalnya **`❖ Medallion`** atau **`⬡ Hexagon`**.
2. **Menyesuaikan Warna**:
   - Masukkan kode warna resmi daerah Anda, misalnya:
     - Primary: `#1e3a8a` (Biru Laut)
     - Accent: `#10b981` (Hijau Zamrud)
     - Dark: `#0f172a` (Biru Gelap Arang)
3. **Memilih Foto Sendiri**:
   - Pada bagian **Cover Images**, klik tombol **Browse...** di samping *Landscape* atau *Honeycomb*.
   - Pilih foto pemandangan terbaik dari komputer Anda (format `.jpg` atau `.png`).
4. **Memasang Lambang Daerah / Logo**:
   - Klik **Browse...** pada kotak *Logo* lalu pilih berkas lambang daerah berlatar transparan.
   - Ketikkan identitas lembaga pada isian *Logo Text*.
5. Klik **Generate Cover Page**. Sampul eksklusif Anda langsung selesai!

---

### Tutorial 3: Memformat Tabel Statistik Kompleks dari Excel

Jika Anda memiliki tabel dengan kelompok kolom bersusun (misalnya: Jumlah Penduduk menurut Kelompok Umur dan Jenis Kelamin):

1. Pada lembar kerja Excel, beri nama kepala kolom menggunakan tanda hubung ganda (`--`):
   | Kecamatan | Usia 0-14--Laki-Laki | Usia 0-14--Perempuan | Usia 15-64--Laki-Laki | Usia 15-64--Perempuan | Total |
2. Simpan lembar kerja tersebut sebagai berkas `.xlsx` atau `.csv`.
3. Di DesignCraft, buka dialog **Table from CSV / Excel**:
   - Klik **Browse...** lalu pilih berkas Anda.
   - Centang `[x] First row is header`.
   - Centang `[x] Add column numbers (1), (2)...`.
   - Centang `[x] Table footer (last row)`.
   - Centang `[x] Condition rules (Jumlah, Tahun, Kab, Kec...)`.
   - Pilih gaya `Horizontal Rules (Booktabs)`.
4. Klik **Insert Table**.
5. Hasilnya: Tabel bertingkat rapi dengan penggabungan sel otomatis, baris penomoran kolom resmi `(1), (2), (3)...`, serta garis pembatas khusus pada baris total!

---

### Tutorial 4: Mengompilasi Seluruh Publikasi dari Satu Manifest

Untuk buku tahunan dengan delapan sampai dua belas buku kerja bab, compiler menggantikan perulangan manual:

1. **Kumpulkan buku kerja** dalam satu folder, misalnya `workbooks/BAB_01_2025.xlsx` … `workbooks/BAB_10_2025.xlsx`, dengan sheet `COVER` di bab 1 atau di buku kerja tersendiri.
2. **Pilih profil** di header panel — `BPS Daerah Dalam Angka` untuk buku tahunan KDA/KCDA (§12). Nilai `"profile"` di manifest menang bila diisi.
3. **Buat manifest**: di kartu Publication Compiler tekan **New…**, isi judul, daftar bab, margin, dan apakah akan mengekspor PDF, lalu tentukan lokasi penyimpanan `pubgen_project.json`. Skema lengkapnya ada di §10.
4. **Compile**: tekan **Compile**. Bilah progres menyebut setiap langkah — dokumen baru, halaman induk, sampul depan, sampul dalam, bagian awal, placeholder daftar, tiap bab, sampul belakang, daftar isi, penomoran halaman, running header, simpan, PDF. **Cancel** berhenti dengan rapi dan tidak menyentuh hasil build sebelumnya.
5. **Periksa**: baca baris status (halaman, bab, peringatan), lalu jalankan **Audit Publication** (§11) dan klik baris yang ditandai untuk langsung melompat ke sana.
6. **Ekspor**: dengan `"exportPdf": true` PDF ditulis di samping dokumen; bila tidak, gunakan **File ▸ Export PDF…**.


---

## 15. Tanya Jawab (FAQ) & Panduan Mengatasi Kendala

#### T: Berkas CSV saya menggunakan pemisah titik koma (;), bukan koma (,). Apakah bisa dibaca?
**J:** Tentu saja bisa! Pubgen dilengkapi dengan sensor pendeteksi otomatis yang mengenali titik koma (`;`), koma (`,`), maupun tab (`\t`). Anda tidak perlu mengubah pengaturan komputer Anda.

#### T: Mengapa Daftar Isi saya memunculkan tanda pagar (#) alih-alih nomor halaman?
**J:** Jika nomor halaman menampilkan tanda `#`, itu artinya kotak teks Daftar Isi ditaruh di Halaman Induk (*Master/Parent Page*). Pastikan Anda membuat Daftar Isi pada halaman dokumen biasa.

#### T: Apakah teks dan tabel yang dibuat oleh Pubgen masih bisa diedit secara manual?
**J:** Sangat bisa! Semua elemen yang dibuat oleh Pubgen—kotak teks, huruf, sel tabel, hingga garis vektor—adalah **objek asli DesignCraft**. Anda dapat mengklik dua kali pada teks untuk mengoreksi ketikan, mengubah lebar kolom dengan alat tabel (*Table Tool*), atau mengganti warna melalui panel *Swatches*.

#### T: Di mana berkas pengaturan dan riwayat kerja saya tersimpan jika menggunakan versi Portable?
**J:** Versi *Portable* menyertakan berkas penanda bernama `portable.txt`. Berkas ini memastikan seluruh konfigurasi, riwayat, dan pemulihan sistem tersimpan secara terisolasi di dalam folder lokal `DesignCraftData/` persis di samping berkas program `designcraft.exe`. Tidak ada data yang ditulis ke Windows Registry maupun folder `%APPDATA%`, sehingga komputer Anda tetap bersih.

---

#### T: Halaman grafik muncul sebagai gambar biasa, bukan grafik vektor. Mengapa?
**J:** Sheet `CXX_XX` digambar sebagai grafik vektor hanya bila memuat baris `chart_type` (§8). Bila baris itu tidak ada atau nilainya bukan salah satu dari sembilan arketipe, Pubgen mempertahankan perilaku lama dan menempatkan gambar dari sheet. Tambahkan `chart_type`, lalu generate ulang atau pakai **Publication ▸ Vector Chart** untuk membangun grafik dari tabel di halaman tersebut.

#### T: Bolehkah saya menyembunyikan peringatan audit yang menurut saya aman?
**J:** Boleh. Klik tombol **FP / IG** pada baris itu untuk menandainya *false positive* atau *ignored*. Baris bertag meredup, tidak dihitung lagi di ringkasan, dan bisa disembunyikan dengan **hide tagged**. Tag dikunci berdasarkan aturan dan pesan, sehingga bertahan setelah audit ulang bahkan regenerasi.

#### T: Saya memilih profil publikasi, tetapi setelah restart kembali ke BPS DDA. Apakah itu bug?
**J:** Bukan. Profil aktif dan perubahan kustomisasi hanya bertahan selama sesi; yang tersimpan bersama publikasi hanyalah `"profile"` di manifest compiler. Profil juga belum bisa diimpor atau diekspor sebagai berkas (§12).

#### T: Mengapa prosa bab saya tidak diterjemahkan atau disusun AI?
**J:** Fitur AI menerjemahkan teks halaman dan tabel serta merawat glosarium terminologi; peringkas narasi **Draft Review** yang lama sudah dihapus pada Oktober 2026. Tempatkan ulasan Anda sebagai RTF dan terjemahkan halaman itu bila perlu versi Inggrisnya (§13).

#### T: Compile tidak melakukan apa pun di build web. Mengapa?
**J:** Kompilasi membaca dan menulis berkas sehingga memerlukan aplikasi desktop; build web menyatakannya, bukan berpura-pura. Di desktop, manifest yang dokumen keluarannya sedang terbuka di tab akan dilewati agar build tidak menimpa pekerjaan Anda.

#### T: Bagaimana cara menghasilkan berkas cetak beresolusi tinggi?
**J:** Gunakan **File ▸ Export PDF…**. Anda dapat memilih PDF/X-4, PDF/X-1a:2003, atau PDF/A-2b, mengatur CMYK dan tinta spot, bleed dengan tanda crop dan bleed, kompresi gambar, serta keluaran 300 ppi untuk percetakan offset. Langkah PDF di compiler masih ekspor biasa; preset Print dan Web khusus Pubgen belum tersedia, jadi gunakan dialog ini untuk berkas PDF/X-4.

---

---

## 16. Yang Baru di Build Ini (0.15.2-pubgen.0.8.2)

1. **Teks footer BRS tercetak kembali**: warna footer dicocokkan ke swatch berdasarkan nama, apa pun
   bentuk heksadesimalnya, dan run yang warnanya tidak menunjuk swatch mana pun dicetak hitam, bukan
   menghilang.
2. **Sampul belakang jatuh di halaman kiri**: dengan Facing Pages aktif, sampul belakang menempati
   halaman verso pada spread-nya sendiri sehingga buku jadi terbuka dan tertutup simetris; sampul yang
   seharusnya di halaman kanan didahului satu halaman kosong. Alur generate BRS juga melaporkan galat
   sampul belakang, facing pages, dan `layout.headerFooter.apply`, tidak lagi menelannya.
3. **Nomor halaman BRS berada di margin dalam**, melewati tepi margin sisi punggung dan sejajar dengan
   teks footer, serta tetap tercetak meski margin lebih sempit daripada bingkainya.
4. **Thumbnail sampul menemukan gambarnya**: pratinjau memindai seluruh folder thumbnail aplikasi dan
   folder pengguna, bukan hanya nama berkas tetap.
5. **Disinkronkan dengan `main` DesignCraft hulu (v0.15.2, 995 commit)**: Create PDF Bookmarks pada TOC
   yang diperbarui di tempat, Color Picker baru dengan eyedropper, preferensi aplikasi **Units &
   Increments** (`defaultUnits`) untuk dokumen baru, dan dialog konversi tabel hulu — tanpa
   melepas fitur Pubgen mana pun (TOC majemuk, entri bab dan pasangan BPS, templat header/footer,
   sampul, thumbnail).

Dirilis sebagai tag `v0.15.2-pubgen.0.8.2` (`pubgen-0.8.X`); build portable Windows x64 diterbitkan
sebagai **DesignCraft 0.15.2-pubgen.0.8.2 - Windows x64 Portable** di halaman rilis GitHub. Gerbang
mutu pada commit yang ditandai: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
warnings` dan `cargo test --workspace` (3770 tes) semuanya bersih.

*DesignCraft Publication Generator (Pubgen) — Dirancang untuk Kecepatan, Keindahan, dan Ketepatan Tata Letak Statistik.*
