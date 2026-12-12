## 3. Bagian 1: Sampul Publikasi (Pembuat Halaman Sampul Otomatis)

Menu **Sampul Publikasi** memungkinkan Anda membuat halaman sampul depan buku/laporan berstandar eksekutif dengan satu kali klik. Buka dari **Publikasi ▸ Sampul Publikasi**, **Otomasi & Konten ▸ Sampul Publikasi**, atau gunakan kolom yang sama di alur Master Excel dan compiler (§7, §10).

Selain sampul depan, **Add Inside cover and Back Cover** menyisipkan sampul dalam abu-abu di halaman 2 dan sampul belakang di akhir. **Map Overlay** menempatkan peta administrasi dekoratif di belakang teks dan logo sampul, dari peta bawaan maupun berkas `.geojson` Anda sendiri.

Di mode Orchestrator, sampul adalah kartu **Sampul** pertama pada daftar konten di Studio. Nilainya diisi dari sheet `COV`/`COVER` saat buku kerja diimpor lewat **Import Manifest (XLSX)**, lalu **Generate Publikasi** atau **Generate & Rilis PDF** merender sampul itu bersama halaman lain. Dialog di bawah ini tetap dipakai untuk membuat atau mengganti sampul secara manual, baik dari mode DesignCraft maupun lewat menu **Publikasi**.

### Ikhtisar & Posisi Halaman
- **Selalu Menjadi Halaman Depan**: Saat tombol **Generate Cover Page** diklik, PGS secara otomatis menyisipkan halaman baru persis sebelum Halaman 1 dan mengarahkan tampilan kanvas ke sampul tersebut. Halaman isi yang sudah ada sebelumnya tidak akan rusak atau bergeser keliru.
- **Skala Otomatis yang Presisi**: Baik dokumen Anda berukuran **A4**, **A5**, maupun **B5**, seluruh elemen vektor, bentuk poligon, jarak bingkai, dan ukuran huruf akan disesuaikan secara proporsional.

---

### 19 Gaya Sampul Eksekutif

PGS menyediakan 19 desain sampul siap pakai. Anda bisa melihat pratinjau langsungnya cukup dengan **mengarahkan kursor** ke tombol pilihan gaya di dialog **Sampul Publikasi** (atau klik ikon mata `👁`). Semua gaya sudah otomatis menempatkan judul, tahun, nomor katalog, ISSN/ISBN, logo, dan nama instansi dengan rapi.

| No | Nama Gaya | Nuansa Visual | Paling Cocok Untuk |
|---|---|---|---|
| 1 | **Wave Curves** | Gelombang modern biru tua & putih dengan bingkai foto bulat dan aksen emas. | Statistik sosial, profil daerah, lingkungan, publikasi umum. |
| 2 | **Geometric & Medallion** | Bidang diagonal tegas dengan foto bulat bercincin emas. | Sensus ekonomi, industri, tata kota, laporan tahunan. |
| 3 | **Folded Origami** | Potongan poligon bergaya lipatan kertas dengan foto lanskap di atas. | Perdagangan, transportasi, inovasi daerah, direktori bisnis. |
| 4 | **Chevron & Medallion** | Latar putih bersih, panah biru besar ke bawah, foto bulat, dan angka tahun menonjol. | Publikasi resmi pemerintah dan buku rujukan utama. |
| 5 | **Honeycomb Hexagon** | Latar biru malam gelap dengan bingkai foto segi enam berbingkai emas. | Publikasi unggulan, rilis tahunan, ringkasan eksekutif. |
| 6 | **Corporate Headline** | Latar putih bersih, aksen ungu modern, foto gedung vertikal, dan blok judul di kiri bawah. | Laporan bisnis tahunan, profil wilayah, ekonomi perkotaan. |
| 7 | **Diagonal Arrow** | Foto gedung penuh di sisi kanan dengan pita panah biru dan aksen jingga. | Laporan korporat, tinjauan bisnis, investasi dan industri. |
| 8 | **Modern Horizon** | Foto pemandangan kota lebar di atas lengkung biru navy dan jingga. | Buku tahunan statistik dan profil daerah dalam angka. |
| 9 | **Business Report** | Foto gedung berbentuk panah di atas kanvas putih dengan lingkaran tahun di kiri bawah. | Laporan bisnis, industri, dan profil kota kontras tinggi. |
| 10 | **Urban Angle** | Susunan bidang diagonal navy dan jingga dengan tahun miring dan foto kota di kanan. | Profil kota/daerah dan laporan pembangunan perkotaan. |
| 11 | **Tri-Color Bands** | Garis tiga warna (biru, hijau, jingga) yang rapi dan kelembagaan. | Publikasi statistik pemerintah dengan palet warna formal. |
| 12 | **Prism Diamonds** | Latar malam gelap dengan rangkaian bentuk belah ketupat dan foto utama di tengah.* | Buku tahunan unggulan yang ingin tampil modern dan mencolok. |
| 13 | **Quarter Stack** | Latar kertas hangat krem dengan tumpukan kartu bersudut membulat dan warna lembut.* | Laporan sosial, budaya, dan publikasi bergaya editorial hangat. |
| 14 | **Azure Facets** | Kepala putih bersih di atas lengkungan biru berlapis dan foto panorama di tengah. | Laporan statistik daerah, profil kota, dan ekonomi. |
| 15 | **Amber Slash** | Foto penuh di atas yang dibelah garis diagonal navy dan kuning amber. | Laporan tahunan dan publikasi pemerintah bergaya tegas. |
| 16 | **Hex Frame** | Latar navy gelap dengan judul di pita biru dan foto berbentuk segi enam. | Buku tahunan resmi bernuansa gelap. |
| 17 | **Orbital Rings** | Terang, geometris, simetris dengan dua lingkaran foto dan aksen busur navy/amber. | Laporan statistik dan profil daerah yang ringan. |
| 18 | **Angled Mosaic** | Pita foto diagonal yang diapit bidang geometris navy, biru, dan amber. | Publikasi pembangunan dan laporan korporat modern. |
| 19 | **Navy Crown** | Kepala sampul navy pekat dengan aksen panah amber dan judul di bawah. | Buku tahunan statistik dan publikasi kelembagaan utama. |

> *Catatan warna:* Sebagian besar gaya mengikuti pilihan tema warna Anda (bawaannya **Report Navy & Orange** untuk gaya 8–10 dan 14–19). Khusus **Prism Diamonds** dan **Quarter Stack** membawa palet warnanya sendiri agar tampilannya tetap serasi dan tidak berubah saat Anda mengganti menu *Theme*.

---

### Pembuatan Sampul AI Base (Online / Gaya ≥ 100)

PGS menghadirkan **Sampul AI Base**, yang memadukan latar belakang seni generatif kecerdasan buatan (*text-to-image AI*) dengan tipografi vektor tajam, pelat identitas instansi, dan tata letak geometris presisi milik DesignCraft.

```
+-------------------------------------------------------------------+
| Sampul Publikasi                                                   |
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

#### 4 Gaya Kurasi AI
1. **Retro Waves (`AI Retro Waves`, Gaya 100)**:
   - **Karakter Visual**: Mengalir, organik, bernuansa risograf 1970-an dan lengkungan editorial modern.
   - **Komposisi**: Pita melengkung retro dengan ruang negatif (*negative space*) lapang yang dirancang khusus menjaga kontras teks tetap tajam dan mudah dibaca.
   - **Paling Cocok Untuk**: Publikasi statistik umum, laporan sosial-budaya, ulasan lingkungan dan ringkasan daerah.
2. **Geometric Business (`AI Geometric Business`, Gaya 101)**:
   - **Karakter Visual**: Bersih, berwibawa, geometri bisnis modern vektor 2D datar.
   - **Komposisi**: Garis tebal melengkung diagonal melintasi bentangan sampul, heksagon mengambang bersudut membulat, bingkai aksen geometris, serta ruang kosong yang lega untuk judul teks resmi.
   - **Paling Cocok Untuk**: Buku statistik daerah (KCDA), laporan dinas/kementerian pemerintah, publikasi tahunan resmi.
3. **Dynamic Waves Spread (`AI Dynamic Waves Spread`, Gaya 102)**:
   - **Karakter Visual**: Korporat luas — satu sapuan gelombang besar melintasi bentangan dua halaman.
   - **Komposisi**: Satu panel lengkung besar mendominasi, ditemani pita aksen tipis dan tanda geometris kecil yang mengambang; ruang kosong lega untuk judul.
   - **Paling Cocok Untuk**: Publikasi dwihalaman (sampul depan-belakang), laporan institusi, dan buku statistik daerah.
4. **Vibrant S-Curve Spread (`AI Vibrant S-Curve Spread`, Gaya 103)**:
   - **Karakter Visual**: Hidup dan berirama — pita kurva S tebal melintasi bentangan dua halaman.
   - **Komposisi**: Satu pita S raksasa sebagai fokus, dikontraskan dengan pita aksen sempit dan aksen geometris minimalis, plus gradien halus dan ruang negatif lapang.
   - **Paling Cocok Untuk**: Sampul depan-belakang yang ekspresif, laporan tahunan, dan publikasi promosi daerah.

#### 6 Palet Warna Serasi
Setiap gaya AI dapat dipadukan dengan 6 palet pilihan:
- **Warm Terracotta**: Terakota (`#b5543b`), mustard hangat (`#e8a34d`), dan cokelat arang (`#3e2c23`).
- **Pastel Dream**: Lilac lembut (`#8e7cc3`), merah muda pastel (`#e8a0bf`), dan ungu abu (`#4a4458`).
- **Mono Slate**: Abu sabak (`#53616c`), abu perak (`#9fb1bc`), dan nyaris hitam (`#1c252c`).
- **Forest Gold**: Hijau hutan (`#2f5d50`), emas (`#c9a227`), dan hijau lumut gelap (`#1c2b24`).
- **Corporate Blue**: Biru dongker (`#0a1931`), biru royal (`#003399`), dan biru sian elektrik (`#00a8ff`).
- **Teal Lime**: Teal gelap (`#006d6f`), hijau limau cerah (*chartreuse*, `#84cc16`), dan hijau pinus (`#0a2e28`).

#### Konfigurasi Kredensial AI Base
Sampul AI Base ditenagai oleh **Cloudflare Workers AI** menggunakan model **`@cf/black-forest-labs/flux-1-schnell`** (keluaran tetap 1024×1024, langkah dibatasi maksimum 8). Dua sumber kredensial tersedia:
1. Klik tombol **AI Setup…** di dialog Cover (atau di samping tombol Translate).
2. Pilih sumbernya:
   - **Direct Cloudflare (Account ID & API Key)** — masukkan **Cloudflare Account ID** dan **Cloudflare API Token** milik Anda sendiri. **Cakupan Token (Scope)**: buat token di dasbor Cloudflare dengan hak akses khusus `Workers AI - Edit` saja (petunjuk kolomnya di PGS menulis `Workers AI · Edit`); jangan gunakan hak akses administrator menyeluruh. Langkah pendaftaran akun dan pembuatan token ada di §16.
   - **Simentor Managed (@bps.go.id)** — masuk dengan akun `@bps.go.id`; PGS mendaftarkan perangkat, mengambil konfigurasi 9router dari layanan Simentor, dan menyimpan kredensial hasilnya secara terenkripsi di komputer Anda. Tidak perlu akun Cloudflare sendiri.
3. Klik **Verify & Use**: PGS melakukan uji coba kecil untuk memverifikasi kredensial tanpa memboroskan kuota. Kredensial disimpan secara lokal di preferensi pengguna Anda, tidak pernah disisipkan ke dalam dokumen, dan tidak pernah diunggah ke repositori.
4. **Catatan Privasi**: Hanya templat deskripsi gaya seni abstrak yang dikirim ke layanan gambar yang dipilih. Judul publikasi, nama instansi, dan data rahasia daerah tetap berada 100% di komputer lokal Anda dan ditata sebagai bingkai teks vektor asli.

#### Kuota Gratis & Peringatan Otomatis
- **Pemakaian kuota harian**: Setiap gambar sampul AI memakai **96 neuron** dari kuota gratis Cloudflare sebesar **10.000 neuron per hari** (direset setiap pukul 00:00 UTC atau 07:00 WIB).
- **Batas aman harian**: PGS memakai batas pengingat **45 sampul per hari**. Bila Anda membuat lebih dari 45 sampul sekaligus dari Excel, aplikasi akan menampilkan konfirmasi lebih dulu agar Anda tahu perkiraan batas kuota gratis hari itu.
- **Gaya konsisten untuk judul yang sama**: PGS menggunakan kode pengacak tetap yang diturunkan dari judul publikasi, sehingga publikasi yang sama menghasilkan gaya latar yang seragam bila dibuat ulang.
- **Berhenti aman saat kuota habis**: Bila kuota harian habis di tengah proses, aplikasi berhenti dengan rapi tanpa menutup paksa (*crash*), tetap menyimpan sampul yang sudah jadi, dan melaporkan daftar publikasi yang belum selesai.
- **Lewati yang sudah ada**: Saat proses diulang, PGS otomatis mengenali sampul AI yang sudah dibuat dan hanya memproses publikasi yang belum punya sampul.

#### Integrasi Excel (Lembar `COVER` / `COVERS`)
Anda dapat menentukan gaya dan palet AI langsung pada lembar Excel:
- **Kolom Style**: `AI Retro Waves`, `AI Geometric Business`, `AI Dynamic Waves Spread`, atau `AI Vibrant S-Curve Spread` (alias lama `Dark Fantasy` tetap dipetakan ke `AI Geometric Business` untuk kompatibilitas ke belakang).
- **Kolom Palette**: `Teal Lime`, `Corporate Blue`, `Forest Gold`, `Mono Slate`, `Pastel Dream`, atau `Warm Terracotta`.

---

### Pratinjau Thumbnail Hover
- Di bawah menu pilihan gaya, terdapat tombol pil cepat untuk seluruh 19 gaya vektor korporat ditambah 4 gaya AI Base.
- Cukup **arahkan kursor tetikus (hover)** ke salah satu pil (atau klik ikon mata `👁` di samping menu). Jendela melayang (*tooltip*) akan langsung menampilkan thumbnail foto sampul yang sesungguhnya beresolusi tinggi, sehingga Anda dapat memilih desain dengan yakin sebelum membuatnya.

---

### Tema Warna & Kustomisasi Palet
Anda dapat memilih tema baku atau memasukkan kode warna heksadesimal sendiri:
- **Primary Color** (Warna Utama, bawaan: `#0072bc` / Biru Safir): Untuk pita judul utama, panah chevron, dan elemen bidang dominan.
- **Accent Color** (Warna Aksen, bawaan: `#f5ab19` / Emas Amber): Untuk garis sorotan, cincin medali, label kategori, dan garis bawah angka tahun.
- **Dark Color** (Warna Gelap, bawaan: `#111827` / Biru Malam): Untuk latar belakang kanvas gelap dan teks berbobot kuat.

---

### Metadata & Isian Informasi Publikasi
Lengkapi data publikasi Anda:
- **Title**: Judul sampul (contoh: `KARAWANG TIMUR`). Diketik pada kotak multi-baris dan diletakkan ke halaman apa adanya. PGS akan memformat teks ini dengan font **Arial Black**.
- **Title 2**: Baris judul kedua (contoh: `DALAM ANGKA`). Berada pada bingkai milik desain sampul, di bawah judul utama dengan gaya tersendiri — lebih kecil dan berwarna lain. Isian ini diawali teks dummy `Title 2`.
- **Year**: Masukkan tahun publikasi (contoh: `2026`). Ditampilkan menonjol dengan font tebal **Arial Black**.
- **Volume**: Masukkan nomor edisi/volume (contoh: `Volume 23 2026`).
- **Catalog BPS**: Masukkan nomor katalog resmi (contoh: `1102001.3215113`). PGS otomatis menambahkan awalan `Katalog BPS:` jika Anda belum mengetikkannya.
- **Kode Terbitan**: Pilih **ISSN** atau **ISBN** lalu ketikkan nomor serinya (contoh: `2828-7436`).
- **Teks Instansi**: Masukkan nama institusi (contoh: `BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG`). Diformat rapi menggunakan **Arial Bold Italic**. Gunakan `\n` untuk memisahkan baris nama instansi dan nama daerah.

---

### Pemilih Gambar Kustom & Logo
PGS secara otomatis menampilkan kotak pemilih gambar yang relevan dengan gaya yang sedang aktif:
- **Skyline Image**: Untuk sampul bergaya *Wave Curves* dan *Chevron & Medallion*.
- **Landscape Image**: Untuk sampul bergaya *Folded Origami* dan *Geometric Medallion*.
- **Honeycomb Image**: Untuk sampul bergaya *Honeycomb Hexagon*. Foto Anda akan otomatis dipotong rapi mengikuti bentuk segi enam bersarang (*tri-hexagon*).
- **Photo**: Untuk sampul bergaya *Corporate Headline*, *Diagonal Arrow*, *Modern Horizon*, dan *Tri-Color Bands*. Foto arsitektur perkotaan vertikal atau gedung landmark. Pada gaya *Diagonal Arrow* foto mengisi panel setinggi penuh di sisi kanan, di belakang pita diagonal dan panah putih. Pada gaya *Modern Horizon* foto dipotong mengikuti lengkung lebar di bagian atas halaman, jadi pilih pemandangan kota lebar dengan garis horizon yang menarik.
- **Logo**: Klik tombol **Browse…** untuk memilih berkas logo instansi (format `.png`, `.jpg`, atau `.webp`). Logo akan disematkan secara proporsional tanpa gepeng/terdistorsi.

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


