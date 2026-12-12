## 1. Apa itu PubGen Studio (PGS)?

**PubGen Studio (PGS)** adalah aplikasi generator publikasi untuk Windows x64 yang berjalan di atas mesin tata letak DesignCraft. Satu jendela, dua mode: **Orchestrator** untuk menyusun publikasi dari sumber data, dan **DesignCraft** untuk merapikan halaman secara manual.

Rilis terbaru adalah **v0.22.0-pgs.0.10.0** (`designcraft-0.22.0-pgs.0.10.0-windows-x64-portable.zip`), dipaketkan sebagai aplikasi portabel Windows x64 dengan berkas program **`pgs.exe`**, dan tersedia pula paket Microsoft Store (`pgs-0.10.0.0-windows-x64.msix`). Di folder yang sama terdapat `pgs-cli.exe` (kompilasi dan terjemahan tanpa antarmuka), `pgs-export.exe` (paket `.pubgen`/XLSX menjadi manifest), dan `designcraft-cli.exe` (penjalan skrip mesin DesignCraft). Preferensi, log, dan pemulihan disimpan di folder `DesignCraftData/` persis di samping `pgs.exe`; tidak ada installer dan tidak ada tulisan ke `%APPDATA%`.

Dalam aplikasi tata letak konvensional (seperti Adobe InDesign atau QuarkXPress), pembuatan publikasi statistik setebal ratusan halaman (seperti buku *Kecamatan Dalam Angka*, *Kabupaten Dalam Angka*, atau Laporan Tahunan) menuntut ratusan langkah manual yang memakan waktu: menggambar kotak teks satu per satu, mengatur gaya judul, merapikan batas tabel, memasukkan logo, dan menyusun titik-titik daftar isi.

PGS mengotomatiskan seluruh alur kerja tersebut:

- **Sampul Instan**: Membangun sampul korporat eksekutif lengkap dengan geometri modern, bayangan lembut, foto terpotong rapi, dan tipografi resmi — depan, dalam, dan belakang.
- **Halaman Otomatis**: Membaca daftar bab atau tabel dari Excel/CSV dan menyusun puluhan halaman rapi dalam hitungan detik.
- **Tabel Standar Penerbitan**: Memformat tabel data mengikuti standar baku BPS (garis horizontal tipis-tebal *booktabs*, header bertingkat, penomoran kolom resmi, serta penyorotan baris Jumlah/Total secara otomatis).
- **Grafik Vektor**: Mengubah sheet `CXX_XX` (atau tabel yang sudah ada) menjadi grafik asli yang bisa diedit — dua belas arketipe, dari batang dan garis sampai piramida penduduk, gauge, dan peta GeoJSON.
- **Generate & Publish**: Satu daftar kartu halaman menghasilkan seluruh publikasi; **Generate Publikasi** mengompilasi halaman, **Generate & Rilis PDF** sekaligus mengekspor PDF rilis.
- **Workspace Kartu**: Sumber diimpor menjadi kartu halaman (Sampul, Paragraf, Grafik, Peta Tematik, Tabel, Gambar, Daftar Isi, Pembatas) yang bisa diperiksa dan diubah per kartu.
- **Satu Berkas Proyek**: Seluruh publikasi tersimpan dalam paket **`.pubgen`** — metadata, sumber, aset, glosarium, memori terjemahan, dan tata letak hasil kompilasi.
- **Audit Mutu**: Preflight statistik memeriksa sel tabel terpotong, sumber yang hilang, nomor tabel yang loncat, kesetaraan dwibahasa, DPI gambar, dan — untuk cetak — spine serta bleed, dengan baris yang bisa diklik.
- **Profil & Terminologi**: Profil publikasi mengganti perutean sheet, penamaan, geometri, dan gaya tabel; glosarium yang bisa diedit menjaga terjemahan AI memakai istilah statistik resmi.
- **Alat Editorial Praktis**: Memudahkan pengelolaan halaman bolak-balik (ganda), penomoran angka Romawi dan Arab, header dan footer, pengaliran teks dokumen RTF, serta peremajaan Daftar Isi secara dinamis.

---

## 2. Mengenal PubGen Studio: dua mode dan bilah menunya

Saat PGS dibuka tanpa berkas, aplikasi masuk ke **mode Orchestrator** — beranda tempat publikasi dimulai. Di kiri bilah atas, setelah ikon Home, ada tiga **pil mode**: `DesignCraft | Orchestrator | Workbook`. Pil yang aktif ditandai seleksi terisi dan bingkai aksen; arahkan kursor ke pil untuk melihat keterangannya (*Studio Tata Letak DesignCraft* / *Orkestrator Publikasi* / *Content Workbook*). Memilih **Orchestrator** juga mengaktifkan panel PubGen, sedangkan memilih **Workbook** membuka editor isi native terpisah dari kartu publikasi (lihat [§17 Content Workbook](/guide/16-workbook)).

Aturan peluncuran aplikasi:

- tanpa argumen → mode **Orchestrator** (beranda);
- berkas `*.pubgen` → mode **Orchestrator**, paket dibuka di tab workspace;
- berkas `*.designcraft` → mode **DesignCraft** dengan dokumen tersebut;
- jalur berkas lain → mode **Orchestrator**.

Klik dua kali sebuah `.pubgen` di Explorer juga membukanya di PGS (asosiasi berkas per pengguna didaftarkan saat aplikasi mulai).

Mode yang aktif menentukan bilah menu. Bar bawaan **Orchestrator** berisi delapan menu:

![Menu Orchestrator](../../images/menu-orchestrstor.png)

Sedangkan mode **DesignCraft** mengembalikan bilah bawaan mesin tata letak, dengan satu menu **PubGen** tepat sebelum **Help**:

![Menu Designcraft](../../images/menu-designcraft.png)

| Menu (mode Orchestrator, tampilan Bahasa Indonesia) | Isinya |
|---|---|
| **Berkas** | Proyek publikasi: **New Publication** (`Ctrl+N`), **Buka Berkas (.pubgen)** (`Ctrl+Shift+S` menyimpan), **Save Publication (.pubgen)**, **Save Publication As (.pubgen)…**, **Import Excel Workbook (.xlsx)...**, **Export Excel Workbook (.xlsx)...**; **Buka…** (templat `.designcraft`, `Cmd+O`); **Ekspor PDF…**; **Quit DesignCraft** (`Cmd+Q`). Baris-baris ini datar — pengelompokan "Output"/"Template" hanya metadata menu, bukan submenu yang tampil. |
| **Publikasi** | Alur kompilasi: **Import Manifest (XLSX)** (`Ctrl+Shift+G`, dulu “Generate from Excel”), **Compile Publication** (`Ctrl+Shift+B`), **Publication Profile…**, **Vector Chart** (`Ctrl+Shift+V`), **Table of Contents** (`Ctrl+Alt+T`), **Sampul Publikasi**, **Header & Footer Setup**, **Audit Publication** (`Ctrl+Shift+Alt+A`) — baris yang sedang berjalan ditandai `●` — lalu submenu **Profil Publikasi** (profil aktif bertanda ✓, **Sesuaikan Profil Aktif…**, **Terapkan Margin Profil**). |
| **Alat Publikasi** | **Impor Manual & Tabel** (Page from CSV…, Table from CSV…), **Profil Publikasi**, **Utilitas Halaman & Tata Letak** (Publication Profile…, Apply Profile Margins, Standard BPS Margins `Ctrl+Alt+Shift+M`, Page Margins & Renumbering Options…), centang **Mode Dua Bahasa** (`Ctrl+Shift+L`), dan **Terjemahan AI** (Translate Selected Page, Translate Review Pages, Translate Table Pages…, Setup…). |
| **Otomasi & Konten** | **Automation** (Sampul Publikasi, Vector Chart, Table of Contents), **Penerjemahan AI & Glosarium**, dan **Pembuatan Masal (Batch)** (Import Manifest (XLSX)). |
| **DesignCraft** | **Beralih ke Studio DesignCraft**, **Dokumen Tata Letak** (Buka…, Simpan, Simpan Sebagai…), dan **Pengaturan DesignCraft** (Keyboard Shortcuts…, Preferensi…). |
| **Tampilan** | Baris mode yang bisa dicentang (**Orkestrator Publikasi** / **Studio Tata Letak DesignCraft**), **Panel ▸ PubGen Panel**, **Bahasa / Language** (Bahasa Indonesia / English), dan **Tema / Theme**. |
| **Pintasan** | Akses cepat: **Ekspor PDF…**, **Save Publication (.pubgen)**, **Open Publication (.pubgen)…**, **Preflight Document**, **Paket…**. |
| **Bantuan** | Baris Help bawaan DesignCraft, lalu **Tentang PubGen…** dan pengalih bilah menu **Show DesignCraft Menus** / **Show PubGen Menus**. |

Nama menu, submenu, dan sebagian besar label memang diterjemahkan ke Bahasa Indonesia; label perintah yang belum punya terjemahan (misalnya **Audit Publication**, **Standard BPS Margins**, **Header & Footer Setup**, **Vector Chart**, **Import Manifest (XLSX)**, **FP/IG**, **hide tagged**) tetap tampil dalam bahasa Inggris di kedua bahasa. Ubah bahasa lewat **Tampilan ▸ Bahasa / Language**.

Alur terpendek di mode Orchestrator: **Buka Berkas (.pubgen)** atau **Impor Manifest (XLSX)** di beranda → pilih profil di kartu beranda → periksa kartu di tab **Struktur Halaman** → tekan **Generate & Rilis PDF** di dock **Profil & Eksekusi**.

Jalur menu **Publikasi** tetap lengkap untuk kerja per bagian: **Compile Publication** (§10), **Vector Chart** (§8), **Header & Footer Setup** (§9), **Publication Profile** (§12), dan **Audit Publication** (§11). Tindakan editorial (sebaran satu sisi, halaman kosong, halaman RTF dan gambar, penomoran ulang halaman) ada di **Alat Publikasi ▸ Utilitas Halaman & Tata Letak**, sedangkan jalur manual dari **Alat Publikasi ▸ Impor Manual & Tabel**.

### Beranda Orchestrator

Beranda muncul saat aplikasi dibuka tanpa proyek dan saat tombol **Home** di workspace ditekan.

![Halaman awal aplikasi](../../images/wellcome-page.png)

- **Aksi**: **Buka Berkas (.pubgen)**, **Impor Manifest (XLSX)**, **Sampel BRS**, **Sampel DDA**, dan **Buka Studio Aktif** (hanya tampil bila sesi sudah memiliki kartu).
- **Profil Publikasi**: tiga kartu profil — **DDA BPS** (*Daerah Dalam Angka*, A4, halaman berhadapan), **BRS BPS** (*Berita Resmi Statistik*, A4, satu halaman), dan **General** (*Generic Publication Report*, A4, satu halaman). Mengklik kartu memilih profil, menyetel tata letak, dan langsung membuka Studio.
- **Recent Opened Documents (\*.pubgen)**: daftar paket terakhir; bila kosong, tertulis “No recent .pubgen files yet. Open a project file or import an XLSX to begin.” Baris yang diklik membuka `.pubgen` di tab, mengimpor `.xlsx`/`.xlsm`, atau membuka Studio.
- Bilah status di bawah menampilkan mode, nama publikasi, jumlah item, dan tampilan aktif — misalnya `Orkestrator Publikasi · JUDUL · 14 items · Home`.

### Studio Orchestrator: tiga panel

Setelah proyek dibuka, jendela menampilkan tab strip dokumen, kolom tengah **Eksekusi & Verifikasi**, dan **dock kanan** yang bisa dilipat.

![Studio Orchestrator: daftar kartu halaman, strip QA Preflight, dan dock Sumber & Konten](../../images/pgs-orchestrator-workspace.png)

*Studio Orchestrator dengan paket contoh: kartu halaman di tab **Struktur Halaman**, strip **Daftar Periksa Mutu (QA Preflight)**, dan dock kanan pada tab **Sumber & Konten**.*

**Kolom tengah — Eksekusi & Verifikasi**

- Header memuat **Daftar Periksa Mutu (QA Preflight)**, tombol **Jalankan Audit QA**, tombol **Lihat Hasil PDF Terakhir** (muncul setelah ada keluaran), dan chip status **● Bersih (QA Fit 100%)** (hijau) atau **● Terdeteksi Kendala** (merah).
- Tiga tab: **Struktur Halaman** | **Visual Live Preview** | **Log Eksekusi**.
- **Struktur Halaman** menampilkan **Publication Content List (N items)** berupa grid kartu. Ada delapan jenis kartu: **Sampul**, **Paragraf**, **Grafik**, **Peta Tematik**, **Tabel**, **Gambar**, **Daftar Isi**, dan **Pembatas**. Setiap kartu menunjukkan chip lingkup **Halaman Baru** atau **Objek Baru**, judul, sumber (`Source: csv/…`, `md/…`), dan tautan **Klik untuk edit** yang membuka modal edit kartu dengan tab **Konten/Sumber**, **Tata Letak/Seksi**, serta **Header & Footer**.
- **Log Eksekusi** menampilkan baris log bertimestamp — profil aktif, geometri halaman, jumlah berkas sumber yang dimuat, struktur kartu, dan hasil audit.
- Tombol **Jalankan Audit QA** tidak menjalankan pemeriksaan apa pun: ia hanya menandai status QA bersih dan menulis satu baris log `Audit QA selesai: 0 error, 0 warning. Standar cetak lolos.` Audit sesungguhnya dibuka lewat **Publikasi ▸ Audit Publication** (§11), yang menyediakan tab **Print**/**Web**, opsi **Hide**/`hide tagged`, dan `min ppi`.

**Dock kanan**

Tiga tab: **Sumber & Konten**, **Profil & Eksekusi**, dan **Translation Review**. Panel bisa dilipat menjadi ikon dan lebarnya diatur lewat pembatas yang bisa digeser.

- **Sumber & Konten** — baris `Source: <jalur>`, jumlah berkas tertanam, tombol **Home** dan **Simpan**; baris impor **+ Impor Sumber**, **Import Excel**, **Impor Meta**; kotak **General Settings** (misalnya *BRS BPS Profile*) berisi **Page Layout** (Double Page (Facing) / Single Page (Non-Facing)), **Document Language** (Indonesian / English / Indonesian-English), **Paper Size** (A4 / Letter / B5), dan **Margins (mm)** T/R/B/L; bagian **Pengaturan Dokumen** (Judul Publikasi, Subtitle, Nomor Rilis / Katalog, Tanggal Rilis, Bulan Terbit, Instansi Penerbit); serta **Pohon Konten** berisi grup **Data Tabel (CSV)** dan **Narrative (RTF)** beserta jalur dan ukuran berkas.
- **Profil & Eksekusi** — combo **Publication Profile**, tombol **Terjemahkan dengan AI** beserta progresnya, tombol **Generate Publikasi** dan **Generate & Rilis PDF**, blok **Mesin Tata Letak** (*● Integrated (DesignCraft Native OK)*), serta **Slot Terdeteksi** berisi kartu slot dengan chip `● OK` / `● Over` untuk anggaran karakter.
- **Translation Review** — daftar draf terjemahan AI yang belum diulas, dengan tombol **Accept** dan **Reject**; keputusan disimpan di memori terjemahan paket (§13).

**Generate dan pengamannya**

- **Generate Publikasi** dan **Generate & Rilis PDF** berada di dock **Profil & Eksekusi**. Bila dokumen aktif belum punya halaman, kompilasi langsung berjalan dengan modal progres; bila sudah punya halaman dan suntingan manual, muncul **Konfirmasi Kompilasi Ulang** lebih dulu.
- **Konfirmasi Kompilasi Ulang** menjelaskan bahwa rekompilasi membangun ulang setiap halaman dari data worksheet dan dapat menimpa penyesuaian tipografi, posisi bingkai, atau gaya manual dari mode DesignCraft. Pilihannya: **Simpan Versi Baru (v2)** (menyimpan tata letak saat ini sebagai `outputs/JUDUL_v2.designcraft` lalu mengompilasi), **Timpa Tata Letak** (memulai dokumen baru lalu mengompilasi), atau **Batal**.
- Modal progres kompilasi menyebut setiap langkah — dokumen, halaman induk, sampul, bagian depan, placeholder daftar isi, tiap bab, sampul belakang, daftar isi, penomoran halaman, running header, simpan, dan PDF — dengan tombol **Batal**.
- Menutup tab publikasi yang belum disimpan memunculkan konfirmasi **Close publication workspace?** dengan pilihan **Close without saving** / **Batal**.

**Paket `.pubgen`**

Proyek `.pubgen` adalah paket portabel: berkas ZIP berisi `pubgen.json`, `metadata.json`, `workbook.json` (Content Workbook native mulai v0.10.0), `glossary.json`, folder `csv/`, `md/` (atau `rtf/`), `assets/`, dan opsional `template.designcraft`. Tata letak hasil kompilasi dapat disimpan di samping paket. Gunakan **Berkas ▸ Save Publication (.pubgen)** untuk menyimpan workspace ke paketnya, **Open Publication (.pubgen)…** untuk membuka, serta **Import/Export Excel Workbook (.xlsx)** (dialog file native non-blocking) untuk bolak-balik data dengan Excel. Manifest `pubgen_project.json` tetap dipakai sebagai kontrak compiler/CLI (§10), bukan sebagai berkas proyek sehari-hari.

### Mode DesignCraft

Memilih pil **DesignCraft** (atau membuka berkas `.designcraft`) menampilkan kanvas tata letak penuh: bilah menu bawaan, panel **Properties** dan **Pages**, penggaris, thumbnail halaman, kotak dokumen, **Adjust Layout**, **Quick Actions** (Import File, Insert Page), serta zoom dokumen.

![Mode DesignCraft: bilah menu bawaan dengan menu PubGen sebelum Help, panel Properties/Pages, dan kanvas](../../images/pgs-layout-mode.png)

*Mode **DesignCraft** — bilah bawaan `File Edit Layout Type Object Table View Window PubGen Help`, panel Properties/Pages, dan kanvas halaman. Menu **PubGen** di sini membawa seluruh aksi generator.*

Semua yang dihasilkan generator adalah dokumen DesignCraft biasa yang bisa diedit. Dokumen yang disimpan di samping sebuah `.pubgen` menjadi tata letak sidecar paket itu (`NAMA.designcraft`).

### Beralih mode

- Cara utama: pil **DesignCraft | Orchestrator | Workbook** di kiri bilah atas, atau baris mode di menu **Tampilan** (**Orkestrator Publikasi** / **Studio Tata Letak DesignCraft**).
- **Bantuan ▸ Show DesignCraft Menus / Show PubGen Menus** masih ada, tetapi hanya menukar bilah menu dalam mode Orchestrator — bukan pengalih mode. Aplikasi yang baru dibuka selalu mulai di mode **Orchestrator**.

### Panel PubGen (mode DesignCraft)

Panel klasik masih tersedia untuk kerja manual dan dibuka dari **Tampilan ▸ Panels ▸ PubGen Panel**. Di mode Orchestrator, permukaan kerja utamanya adalah **Studio** (tiga panel di atas); panel ini hanya relevan saat Anda bekerja di kanvas DesignCraft.

| Area | Fungsinya |
|---|---|
| **Header panel** | Pemilih profil dengan ringkasan satu baris, **AI Translator**, **Translate this Page** (atau *Translate Review / Translate Table on this Page*), **Fix Terms**, **Retranslate (Glossary)**, **Translate Tables…**, **Audit Publication**, **Atur Margin Halaman**, dan lencana `Single Lang` / `Dual Lang`. |
| **Publication Compiler** | Satu manifest menjadi seluruh publikasi (§10), khusus desktop. |
| **1. Data Source & Generate (Master Excel)** | Alur buku kerja satu tombol (§7). |
| **2. Table of Contents** | Gaya, judul, tata letak ToC, dan **Add TOC / Rebuild TOC** (§6). |
| **3. Manual Import & Fine-Tuning** | Grup yang bisa dilipat berisi **Page from CSV…** (§4) dan **Table from CSV…** (§5) untuk kerja manual. |
| **4. Page Utilities** | Sakelar sebaran, halaman kosong, penomoran ulang halaman dan seksi (§6). |

Dialog yang terbuka di atasnya: Master Excel, Sampul Publikasi, Table of Contents, Header & Footer, Vector Chart, Audit Publication, kustomisasi profil, penyiapan AI, **Konfirmasi Kompilasi Ulang**, modal edit kartu, **Terjemahkan dengan AI — setup**, **AI Base Cover Setup**, dan About PubGen.

### Tombol Mode Dwi Bahasa (`Single Lang` / `Dual Lang`)

Baris **Mode Dua Bahasa** pada menu **Alat Publikasi** (`Ctrl+Shift+L`) mencentang atau melepas keluaran dwi bahasa. Di 0.9 baris ini **aktif secara bawaan**; memilih profil **BPS Berita Resmi Statistik (BRS)** mematikannya, dan Anda bisa mencentang ulang untuk keluaran Indonesia–Inggris.

- **`Single Lang`**: Pembuatan publikasi satu bahasa (monolingual) standar seperti sebelumnya.
- **`Dual Lang`**: Menghasilkan publikasi dwi bahasa Indonesia-Inggris sesuai standar publikasi BPS:
  - **Sampul Depan**: Menautkan judul bahasa Inggris ke bingkai `#slot:text:title_en` bila templat menyediakannya, dan bila tidak ke baris judul kedua (`title#2`).
  - **Halaman Pembatas Bab (`DIV`)**: Menampilkan judul ganda dengan subjudul bahasa Inggris menggunakan warna aksen.
  - **Bab Ulasan (`RXX`) & Bagian Depan (`BXX`)**: Membuat sebaran berurutan (halaman Indonesia diikuti halaman Inggris).
  - **Tabel Statistik (`XX_XX`)**: Menggunakan tajuk 2 baris (`Tabel` / `Table` miring) dan judul 2 baris dengan teks Inggris dicetak miring.
  - **Grafik (`CXX_XX`)**: Memformat judul dwi bahasa (baris Indonesia, lalu `Figure NN.NN …` miring) dengan tipografi Inggris yang benar.

### AI dalam satu paragraf

AI bersifat opsional dan diatur lewat **Alat Publikasi ▸ Terjemahan AI ▸ Setup…** (dialog **Terjemahkan dengan AI — setup**). Penyedia yang didukung: **Groq**, endpoint kustom yang kompatibel OpenAI, server lokal (Ollama, LM Studio), dan **Simentor Managed** (`@bps.go.id`). Terjemahan disimpan di memori terjemahan paket `.pubgen` dan bisa ditinjau di tab **Ulasan Terjemahan**. Sampul AI Base memakai **Cloudflare Workers AI** (§3), dengan kredensial Cloudflare sendiri atau lewat **Simentor Managed**, dan konsistensi istilah dijaga oleh glosarium yang bisa diedit. Penyiapan, tombol terjemahan halaman dan massal, editor glosarium, serta batasannya ada di §13.
