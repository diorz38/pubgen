# Bahan Presentasi Sosialisasi Pubgen

> Pubgen — Publication Generator di dalam DesignCraft · Versi `0.15.2-pubgen.0.8.3`
> Durasi anjuran: 60–90 menit (presentasi 30 menit + demo langsung + tanya jawab)
> Audiens: editor publikasi, perancang tata letak, statistisi, penulis instansi

---

## Slide 1 — Pembuka

**Pubgen: dari Excel ke publikasi jadi dalam hitungan menit**

- Mesin tata letak otomatis yang tertanam langsung di DesignCraft (aplikasi tata letak native Rust).
- Sasaran: publikasi statistik dan laporan instansi — *Kecamatan Dalam Angka*, KCDA, buku statistik tahunan, laporan tahunan.
- Naskah Excel/CSV masuk, halaman, tabel, grafik, sampul, daftar isi, dan PDF cetak keluar.

*Catatan presenter: mulai dengan pertanyaan — "berapa lama menyusun satu buku KDA manual?" — lalu tampilkan angka: ratusan operasi manual di InDesign menjadi 3 kunjungan menu di Pubgen.*

---

## Slide 2 — Masalah yang Dijawab

Menyusun satu buku statistik 300 halaman secara manual:

- Menggambar ratusan bingkai teks dan menata gaya judul satu per satu.
- Memformat tabel statistik: garis, header bertumpuk, nomor kolom `(1), (2), (3)`, baris total.
- Menghitung titik-titik pengisi (leader dots) daftar isi manual.
- Menata ulang nomor halaman, header, footer setiap revisi.
- Risiko salah dan lambat; revisi struktur = kerja ulang dari awal.

*Catatan presenter: tunjukkan contoh bukti cetak nyata (bring 2 halaman: sebelum vs sesudah).*

---

## Slide 3 — Solusi: Pubgen dalam Satu Gambar

```
Excel / CSV  ──►  Pubgen  ──►  Dokumen + PDF siap cetak
   │                            │
   │                            ├─ Sampul eksekutif (13 gaya + 5 gaya AI)
   │                            ├─ Halaman bab & daftar isi otomatis
   │                            ├─ Tabel statistik standar BPS
   │                            ├─ Grafik vektor (9 arketipe)
   │                            └─ Audit kualitas pracetak
```

- Semua hasil adalah objek DesignCraft **native** — 100% bisa diedit ulang: teks, sel tabel, warna swatch, lebar kolom.
- Pubgen bukan "pembuat gambar diam"; ia membangun dokumen kerja sungguhan.

---

## Slide 4 — Temukan Pubgen di Aplikasi

Menu bar setelah Pubgen aktif:

```
File Edit Layout Type Object Table View Window | Publication | Publication Tools | Shortcut | Help
```

| Menu | Isi utama |
|---|---|
| **Publication** | Generate from Excel (`Ctrl+Shift+G`), Compile Publication (`Ctrl+Shift+B`), Publication Profile, Vector Chart (`Ctrl+Shift+V`), TOC (`Ctrl+Alt+T`), Publication Cover, Header & Footer, Audit (`Ctrl+Shift+Alt+A`) |
| **Publication Tools** | Page from CSV, Table from CSV, profil, margin BPS (`Ctrl+Shift+M`), Dual Language Mode (`Ctrl+Shift+L`), AI Translate |
| **Shortcut** | Export PDF, Preflight, Package, Place |

Semua juga tersedia sebagai panel: **Window ▸ PubGen Panel**.

---

## Slide 5 — Sampul: 13 Gaya Eksekutif + 5 Gaya AI

- **13 gaya korporat pilihan**: Wave, Medallion, Origami, Chevron, Hexagon, Corporate, Arrow, Horizon, Report, Urban, Tri-Color, Prism, Quarter Stack.
- Setiap gaya punya kepribadian visual dan kecocokan (mis. Horizon untuk tahunan statistik; Prism untuk edisi unggulan).
- **5 gaya AI Base** (online, via Cloudflare Workers AI): Retro Waves, Geometric Business, Minimal Sci-Fi, Dynamic Waves Spread, Vibrant S-Curve Spread — plus 6 palet warna.
- Satu klik: sampul depan + dalam + belakang, lengkap logo, katalog BPS, ISSN/ISBN, tahun, volume.
- Skala proporsional otomatis untuk A4, A5, B5.

**Kenapa penting:** konsistensi identitas visual antar publikasi serumpun — tanpa perancang manual.

*Catatan presenter: demo hover thumbnail — tiap gaya langsung terlihat sebelum dipilih. AI cover ± 220 Neuron/gambar, kuota gratis 10.000 Neuron/hari ≈ 45 sampul/hari; batch > 45 muncul peringatan kuota.*

---

## Slide 6 — Halaman dari Excel/CSV (Instant Pages)

- Baca daftar isi/daftar bab dari Excel atau CSV → halaman terformat dalam hitungan detik.
- Pemetaan kolom fleksibel: Type, Number, Title.
- Preset tata letak (mis. `1 Row · 3 Columns`), lingkup baris, dan penempatan bisa dipilih.
- Kolom `file` bisa otomatis menyisipkan tabel per baris.
- Pendeteksi pemisah cerdas: koma, titik koma, tab — tanpa konversi file.

---

## Slide 7 — Tabel Statistik Standar BPS

Dari CSV/Excel ke tabel siap cetak:

- Gaya **Horizontal Rules (Booktabs)** standar BPS, Grid, atau Striped.
- **Header bertumpuk multi-level**: kolom bergrup lewat `--` (mis. `Usia 0-14--Laki-Laki`), digabung otomatis.
- **Nomor kolom** `(1), (2), (3)…` otomatis.
- **Baris footer & catatan/sumber** terdeteksi otomatis.
- **Condition rules**: penyorotan cerdas untuk `Jumlah`, `Tahun`, `Kab`, `Kec` (baris total diberi gaya khusus).
- Mode penempatan: At Page (di bawah judul), New Frame, At Cursor.
- Workbook multi-sheet dan ekspor ZIP didukung.

**Kenapa penting:** format tabel konsisten lintas bab dan lintas operator — mutu rata, revisi cepat.

---

## Slide 8 — Grafik Vektor & Infografis

- **9 arketipe grafik** native (bukan gambar): dari batang dan garis sampai piramida penduduk, gauge, dan peta GeoJSON.
- Sumber: sheet `CXX_XX` di Excel atau tabel yang sudah ada di halaman.
- Hasil grafik **bisa diedit** sebagai objek vektor DesignCraft — ubah warna, label, angka.
- Judul dwibahasa otomatis di mode Dual Lang.

---

## Slide 9 — Master Excel: Satu Workbook, Satu Tombol

Alur "satu tombol satu buku":

1. Siapkan satu workbook: sheet `COVER`, sheet bab `RXX`, sheet tabel `XX_XX`, sheet grafik `CXX_XX`, dsb.
2. Panel PubGen ▸ **1. Data Source & Generate** → pilih file → **Generate**.
3. Halaman, tabel, grafik, dan sampul dibangun sekaligus.
4. **Add TOC / Rebuild TOC** → daftar isi lengkap dengan leader dots.
5. **File ▸ Export PDF** (X-4 / X-1a / A-2b, bleed, tanda potong, CMYK).

**Untuk buku besar (8–12 bab):** *Publication Compiler* — satu manifest `pubgen_project.json` merajut banyak workbook bab menjadi satu dokumen final, urutan lengkap: sampul → front matter → bab per bab → daftar isi → penomoran → header lari → PDF.

---

## Slide 10 — Alat Editorial Sehari-hari

- Toggle **Single-sided / Double-sided spreads** (halaman menghadap).
- **Renumbering halaman & seksi** (Romawi/Arab), header & footer.
- **Page from RTF** — impor narasi panjang dengan autoflow.
- **Page from Image** — objek atau latar full-bleed.
- **Blank page**, margin standar BPS (`Ctrl+Shift+M`), profil publikasi (BPS DDA dsb.).

---

## Slide 11 — Mode Dua Bahasa & AI Terjemahan

**Dual Language Mode (`Ctrl+Shift+L`):**

- Output dwibahasa Indonesia–Inggris sesuai standar statistik BPS: judul 2 baris, header tabel `Tabel` / *Table*, bab `RXX` jadi spread berurutan ID→EN.

**AI Translate (opsional, online):**

- Terjemahkan halaman, tabel, atau seluruh worksheet lewat Groq; sampul AI lewat Cloudflare.
- **Glosarium istilah resmi** (`Kecamatan` → *Subdistrict*, `PDRB` → *GRDP*) diterapkan deterministik — AI tidak bisa mengganti istilah standar.
- **Translation memory** di dalam paket `.pubgen`: unit yang sudah diterjemahkan dipakai ulang — eksekusi kedua biaya nol.
- **Gerbang review**: draf AI masuk tab *Translation Review* — setujui, tolak, atau sunting sebelum dipakai. Entri yang sudah direview tidak pernah tertimpa AI lagi.
- **Sensus angka**: angka dimasking dan dibandingkan byte-identik — `1.234,56` dan `12,5%` tidak pernah berubah oleh AI.
- Privasi: judul dan data statistik tetap lokal; hanya teks yang perlu diterjemahkan dikirim, nama & data wilayah dilindungi.

---

## Slide 12 — Audit Publication (QA Pracetak)

Satu klik (`Ctrl+Shift+Alt+A`) memeriksa:

- Overset sel tabel, sumber tabel yang hilang, celah penomoran.
- Paritas dwibahasa, DPI gambar.
- Untuk cetak: spine dan bleed.
- Tiap baris temuan bisa **diklik untuk langsung lompat** ke lokasinya.
- Temuan yang disetujui manual bisa ditandai *false positive / ignored* — bertahan lintas re-run.

*Catatan presenter: tunjukkan satu audit di dokumen demo dengan hasil sengaja diisi kesalahan (sumber hilang, overset).*

---

## Slide 13 — Bukan Cuma GUI: CLI, MCP, Kontrol

- **Headless CLI**: `pgs-cli` / `designcraft-cli run|script` — bangun dan ekspor dokumen dari baris perintah, CI, atau skrip batch.
  - Terjemahan headless: `pgs-cli translate PROJECT.pubgen --provider groq --model MODEL`
- **MCP**: agen AI (Claide/agen lain) bisa mengendalikan aplikasi — semua aksi adalah command yang bisa direplay.
- **Control channel**: kendalikan aplikasi berjalan via JSON-lines TCP (port 7979).
- Setiap perintah terdokumentasi: `designcraft-cli commands`, `designcraft-cli describe <id>`.

**Kenapa penting:** otomasi berulang (ribuan publikasi serumpun) tidak perlu manusia mengklik.

---

## Slide 14 — Demo Langsung (15 menit)

**Publikasi lengkap dalam 3 menit** (Tutorial 1 pada panduan):

1. `Ctrl+N` → dokumen A4, Facing Pages.
2. **Publication ▸ Publication Cover** → gaya Hexagon → judul `KARAWANG TIMUR`, tahun `2026` → **Generate Cover Page**.
3. **Publication Tools ▸ Page from CSV** → `samples/KBDA2026_chapters.csv` → preset `1 Row · 3 Columns` → **Generate Pages** (28 halaman).
4. **Table from CSV** → `samples/kbda_2005.csv` → Booktabs + column numbers + condition rules → **Insert Table**.
5. **Publication ▸ Table of Contents** → judul `DAFTAR TABEL` → **Add TOC**.
6. **File ▸ Export PDF (Print)** — selesai.

*Catatan presenter: siapkan file sample lebih dulu; cadangan: screenshot tiap langkah bila demo langsung gagal (kondisi ruangan).*

---

## Slide 15 — Apa yang Berubah bagi Tim

| Sebelum | Sesudah |
|---|---|
| Hari-berhari menata tabel dan sampul per buku | Menit per buku; struktur dari Excel |
| Mutu tergantung operator yang menata | Konsisten lewat profil & gaya baku |
| Revisi struktur = kerja ulang | Regenerasi; audit QA sekali klik |
| Dwibahasa = dua kali kerja | Dual Lang + AI + glosarium resmi + review manual |
| Terkunci di satu aplikasi berbayar per lisensi | Desktop native (Windows x64 portable), berjalan juga di web (WASM) |
| Rapor cetak manual | Audit precetak + PDF/X-4 terdivalidasi |

*Catatan presenter: sesuaikan angka waktu dengan pengalaman tim sendiri bila ada data internal.*

---

## Slide 16 — Cara Mendapatkan & Menjalankan

- Rilis: tag `v0.15.2-pubgen.0.8.3` — **DesignCraft 0.15.2-pubgen.0.8.3 – Windows x64 Portable** di halaman GitHub Releases.
- Portable: `portable.txt` membuat semua pengaturan & recovery tersimpan di `DesignCraftData/` sebelah `designcraft.exe` — tidak menyentuh registry/`%APPDATA%`.
- Sumber belajar:
  - `docs/pubgen-guide_id.md` / `docs/pubgen-guide.md` — panduan lengkap semua fitur
  - `docs/PANDUAN_PENGGUNA_PUBGEN.md`, `docs/user_complete_guide.md`
  - `docs/mcp.md`, `docs/agents.md` — otomasi via agen
- AI (opsional): kunci Cloudflare Workers AI untuk sampul AI; Groq untuk terjemahan. Kunci tersimpan lokal, tidak pernah masuk dokumen.

---

## Slide 17 — Batasan yang Perlu Diketahui (Transparansi)

- Fitur AI (terjemahan, sampul AI) hanya ada di build online; build offline tidak memuatnya.
- Header/footer sendiri belum diterjemahkan AI (token `{title_en}` tetap jalan).
- Compile manifest tidak membaca translation memory — gunakan Generate dari worksheet untuk hasil AI bahasa Inggris.
- Tabel BRS direct tetap satu bahasa.
- TLS publik saja: endpoint balik internal/private CA ditolak — pakai Local AI di `http://localhost` atau sertifikat publik.
- Compiler perlu aplikasi desktop (build web akan menolak, bukan berpura-pura jalan).

*Catatan presenter: sampaian slide ini jujur — membangun kepercayaan sebelum tanya jawab.*

---

## Slide 18 — Rencana Adopsi untuk Tim

1. **Minggu 1**: instal portable, jalankan Tutorial 1 (3 menit) per operator.
2. **Minggu 2–3**: migrasi 1–2 judul nyata ke Master Excel; kalibrasi profil & glosarium istilah daerah.
3. **Minggu 4**: audit vs alur lama; ukur waktu per judul.
4. **Bulan 2**: aktifkan Dual Lang + AI Translate dengan gerbang review; susun glosarium resmi instansi.
5. **Bulan 3**: compiler manifest untuk buku multi-bab; skrip CLI untuk judul berulang.

---

## Slide 19 — Tanya Jawab & Penutup

Pertanyaan yang sering muncul (siapkan jawaban):

- *"Apakah hasilnya bisa diedit?"* — Ya, 100% objek native DesignCraft.
- *"CSV saya pakai titik koma?"* — terdeteksi otomatis.
- *"Apakah AI mengubah angka statistik?"* — tidak; masking + sensus angka menolak unit bila angka berubah.
- *"Bisa jalan tanpa AI?"* — ya, semua fitur tata letak & audit offline.

**Penutup:**
> Pubgen mengubah publikasi statistik dari pekerjaan manual berhari-hari menjadi alur data-ke-dokumen yang menit-scale, konsisten, dan bisa diaudit — sambil tetap memberi kendali penuh editorial lewat objek yang bisa diedit.

---

## Lampiran A — Peta Menu Pubgen

| Aksi | Menu | Shortcut |
|---|---|---|
| Generate from Excel | Publication ▸ Generate from Excel | `Ctrl+Shift+G` |
| Compile Publication | Publication ▸ Compile Publication | `Ctrl+Shift+B` |
| Vector Chart | Publication ▸ Vector Chart | `Ctrl+Shift+V` |
| Table of Contents | Publication ▸ Table of Contents | `Ctrl+Alt+T` |
| Audit Publication | Publication ▸ Audit Publication | `Ctrl+Shift+Alt+A` |
| Margin standar BPS | Publication Tools ▸ Standard BPS Margins | `Ctrl+Shift+M` |
| Dual Language Mode | Publication Tools ▸ Dual Language Mode | `Ctrl+Shift+L` |
| Page/Table from CSV | Publication Tools ▸ Manual Ingest & Tables | — |

## Lampiran B — Daftar Istilah

| Istilah | Arti |
|---|---|
| **Pubgen** | Publication Generator — mesin tata letak otomatis di DesignCraft |
| **Master Excel** | satu workbook yang menjadi sumber seluruh buku (sheet COVER, RXX, XX_XX, CXX_XX) |
| **Manifest** | `pubgen_project.json` — daftar workbook bab untuk compiler multi-bab |
| **Dual Lang** | mode output dwibahasa Indonesia–Inggris standar BPS |
| **Translation memory** | memori terjemahan dalam paket `.pubgen`; unit dikenal dipakai ulang tanpa biaya |
| **Glosarium** | daftar istilah resmi ID→EN yang dipaksakan deterministik pada hasil AI |
| **Audit** | preflight QA: overset, sumber, penomoran, paritas bahasa, DPI, spine & bleed |
| **Booktabs** | gaya tabel garis horizontal standar publikasi statistik |
| **Condition rules** | penyorotan otomatis baris total (Jumlah, Tahun, Kab, Kec…) |
| **Portable** | build Windows x64 tanpa instalasi; data di `DesignCraftData/` sebelah exe |
