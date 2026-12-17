## 1. Apa itu PubGen Studio (PGS)?

**PubGen Studio (PGS)** adalah aplikasi pembuat publikasi untuk Windows yang berjalan di atas mesin tata letak DesignCraft. Satu jendela, tiga ruang kerja utama: **Orchestrator** untuk menyusun publikasi dari data, **Workbook** untuk mengedit tabel, grafik, dan naskah langsung di dalam proyek, serta **DesignCraft** untuk merapikan halaman secara manual di kanvas — ditambah studio **Add-ons Maker** untuk membuat paket `.pgsaddon`.

Rilis terbaru adalah **v0.22.0-pgs.0.11.2** (`designcraft-0.22.0-pgs.0.11.2-windows-x64-portable.zip`), tersedia sebagai aplikasi portabel Windows dengan file utama **`pgs.exe`**, dan juga lewat Microsoft Store (`pgs-0.11.2.0-windows-x64.msix`). Di folder versi portabel juga terdapat alat bantu baris perintah (`pgs-cli.exe`, `pgs-export.exe`, dan `designcraft-cli.exe`) untuk kebutuhan otomatis/lanjutan — pengguna sehari-hari cukup membuka `pgs.exe`. Pada versi portabel, seluruh pengaturan dan riwayat disimpan di folder `DesignCraftData/` persis di samping `pgs.exe` tanpa perlu instalasi.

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

## 2. Mengenal PubGen Studio: ruang kerja dan bilah menunya

Saat PGS dibuka tanpa file proyek, aplikasi langsung masuk ke **mode Orchestrator** — beranda tempat publikasi dimulai. Di kiri bilah atas, setelah ikon Home, ada tombol dropdown mode yang menampilkan mode aktif (`DesignCraft`, `Orchestrator`, `Workbook`, atau `Add-ons Maker`). Membuka dropdown menampilkan tiga pilihan utama: **DesignCraft Layout Studio**, **Publication Orchestrator**, dan **Content Workbook**. **Add-ons Maker** dibuka lewat menu **Tampilan ▸ Add-ons Maker** atau `Ctrl+4`. Pintasan mode lain: `Ctrl+1` DesignCraft, `Ctrl+2` Orchestrator, `Ctrl+3` Workbook. Memilih **Orchestrator** menampilkan daftar kartu halaman dan panel PubGen, sedangkan memilih **Workbook** membuka editor isi (tabel, grafik, data sampul, dan naskah) langsung di dalam proyek (lihat [§17 Content Workbook](/guide/16-workbook)).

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
| **Alat Publikasi** | **Impor Manual & Tabel** (Page from CSV…, Table from CSV…), **Profil Publikasi**, **Utilitas Halaman & Tata Letak** (Publication Profile…, Manage Add-ons (.pgsaddon)…, Apply Profile Margins, Standard BPS Margins `Ctrl+Alt+Shift+M`, Page Margins & Renumbering Options…), centang **Mode Dua Bahasa** (`Ctrl+Shift+L`), dan **Terjemahan AI** (Translate Selected Page, Translate Review Pages, Translate Table Pages…, Setup…). |
| **Otomasi & Konten** | **Automation** (Sampul Publikasi, Vector Chart, Table of Contents), **Penerjemahan AI & Glosarium**, dan **Pembuatan Masal (Batch)** (Import Manifest (XLSX)). |
| **Workbook** | **Open Content Workbook**, **New Table Sheet**, **New Chart Sheet**, **New Rich Document (WYSIWYG)**, **Cover & Metadata Sheet**, dan **Sync Workbook to Cards** (`§17`). |
| **Tampilan** | Baris mode yang bisa dicentang (**Orkestrator Publikasi**, **Workbook Konten**, **Add-ons Maker**, **Studio Tata Letak DesignCraft**), **Panel ▸ PubGen Panel**, **Bahasa / Language** (Bahasa Indonesia / English), dan **Tema / Theme**. |
| **Pintasan** | Akses cepat: **Ekspor PDF…**, **Save Publication (.pubgen)**, **Open Publication (.pubgen)…**, **Preflight Document**, **Paket…**. |
| **Bantuan** | Baris Help bawaan DesignCraft, lalu **Tentang PubGen…** dan pengalih bilah menu **Show DesignCraft Menus** / **Show PubGen Menus**. |

Nama menu, submenu, dan sebagian besar label memang diterjemahkan ke Bahasa Indonesia; label perintah yang belum punya terjemahan (misalnya **Audit Publication**, **Standard BPS Margins**, **Header & Footer Setup**, **Vector Chart**, **Import Manifest (XLSX)**, **FP/IG**, **hide tagged**) tetap tampil dalam bahasa Inggris di kedua bahasa. Ubah bahasa lewat **Tampilan ▸ Bahasa / Language**.

Alur terpendek di mode Orchestrator: **Buka Berkas (.pubgen)** atau **Impor Manifest (XLSX)** di beranda → pilih profil di kartu beranda → periksa kartu di tab **Struktur Halaman** → tekan **Generate & Rilis PDF** di dock **Profil & Eksekusi**.

Jalur menu **Publikasi** tetap lengkap untuk kerja per bagian: **Compile Publication** (§10), **Vector Chart** (§8), **Header & Footer Setup** (§9), **Publication Profile** (§12), dan **Audit Publication** (§11). Tindakan editorial (sebaran satu sisi, halaman kosong, halaman RTF dan gambar, penomoran ulang halaman) ada di **Alat Publikasi ▸ Utilitas Halaman & Tata Letak**, sedangkan jalur manual dari **Alat Publikasi ▸ Impor Manual & Tabel**.

### Beranda Orchestrator

Beranda muncul saat aplikasi dibuka tanpa proyek dan saat tombol **Home** di workspace ditekan.

![Halaman awal aplikasi](../../images/wellcome-page.png)

- **Aksi**: **Buka Berkas (.pubgen)**, **Impor Manifest (XLSX)**, **Sampel BRS**, **Sampel DDA**, **Buka Studio Aktif** (hanya tampil bila sesi sudah memiliki kartu), dan **Add-ons & Market** (membuka halaman pengelolaan paket `.pgsaddon` dan Pasar).
- **Profil Publikasi**: kartu profil siap pakai — **DDA BPS** (*Daerah Dalam Angka*, A4, halaman berhadapan), **BRS BPS** (*Berita Resmi Statistik*, A4), **General** (laporan umum, A4), serta **BPS General Report** (lihat rinciannya di [§12 Profil Publikasi](/guide/11-profil)). Mengklik salah satu kartu langsung memilih profil, menyetel tata letak, dan membuka ruang kerja Studio. Kartu **BRS BPS** memakai profil `bps_brs` yang sekarang dikirim sebagai add-on Market; pasang `bps_brs` dulu lewat **Add-ons & Market** bila belum terpasang.
- **Recent Opened Documents (\*.pubgen)**: daftar proyek yang terakhir dibuka; bila kosong, akan tertulis pesan bahwa belum ada file `.pubgen` terbaru. Klik barisnya untuk langsung membuka kembali proyek tersebut.
- Bilah status di bagian bawah menampilkan mode aktif, nama publikasi, jumlah kartu/item, dan tampilan saat ini — misalnya `Orkestrator Publikasi · JUDUL · 14 items · Home`.

### Studio Orchestrator: tiga panel

Setelah proyek dibuka, jendela menampilkan tab strip dokumen, kolom tengah **Eksekusi & Verifikasi**, dan **dock kanan** yang bisa dilipat.

![Studio Orchestrator: daftar kartu halaman, strip QA Preflight, dan dock Sumber & Konten](../../images/pgs-orchestrator-workspace.png)

*Studio Orchestrator dengan paket contoh: kartu halaman di tab **Struktur Halaman**, strip **Daftar Periksa Mutu (QA Preflight)**, dan dock kanan pada tab **Sumber & Konten**.*

**Kolom tengah — Eksekusi & Verifikasi**

- Header memuat **Daftar Periksa Mutu (QA Preflight)**, tombol **Jalankan Audit QA**, tombol **Lihat Hasil PDF Terakhir** (muncul setelah ada keluaran), dan chip status **● Bersih (QA Fit 100%)** (hijau) atau **● Terdeteksi Kendala** (merah).
- Tiga tab: **Struktur Halaman** | **Visual Live Preview** | **Log Eksekusi**.
- **Struktur Halaman** menampilkan **Publication Content List (N items)** berupa grid kartu. Ada delapan jenis kartu: **Sampul**, **Paragraf**, **Grafik**, **Peta Tematik**, **Tabel**, **Gambar**, **Daftar Isi**, dan **Pembatas**. Setiap kartu menunjukkan chip lingkup **Halaman Baru** atau **Objek Baru**, judul, sumber (`Source: csv/…`, `md/…`), dan tautan **Klik untuk edit** yang membuka modal edit kartu dengan tab **Konten/Sumber**, **Tata Letak/Seksi**, serta **Header & Footer**.
- **Log Eksekusi** menampilkan baris log bertimestamp — profil aktif, geometri halaman, jumlah berkas sumber yang dimuat, struktur kartu, dan hasil audit.
- Tombol **Jalankan Audit QA** di strip ini saat ini hanya menandai status ringkas di log; untuk pemeriksaan mutu yang sebenarnya (teks terpotong, nomor loncat, ketajaman gambar, dan lainnya), gunakan menu **Publikasi ▸ Audit Publication** (lihat [§11 Audit Publication](/guide/10-audit)).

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

Proyek `.pubgen` adalah satu file arsip (sebenarnya berupa ZIP) yang berisi seluruh keperluan publikasi Anda: data sampul, buku kerja isi (Content Workbook), daftar istilah, tabel (CSV), naskah (RTF/MD), gambar/aset, dan opsional templat `.designcraft`. Karena semuanya berada di satu file, proyek ini sangat mudah dikirim atau dibuka di komputer lain. Gunakan **Berkas ▸ Save Publication (.pubgen)** untuk menyimpan, **Open Publication (.pubgen)…** untuk membuka kembali, dan **Import/Export Excel Workbook (.xlsx)** bila ingin mengedit data lewat Microsoft Excel.

> **Catatan istilah:** Istilah *manifest* (`pubgen_project.json`) hanya dipakai pada fitur penyusunan otomatis multi-bab dan alat baris perintah (lihat [§10 Publication Compiler](/guide/09-compiler)). Untuk pemakaian sehari-hari, Anda cukup menyimpan proyek sebagai `.pubgen`.

### Mode DesignCraft

Memilih **DesignCraft** dari dropdown mode (atau membuka berkas `.designcraft`, atau `Ctrl+1`) menampilkan kanvas tata letak penuh: bilah menu bawaan, panel **Properties** dan **Pages**, penggaris, thumbnail halaman, kotak dokumen, **Adjust Layout**, **Quick Actions** (Import File, Insert Page), serta zoom dokumen.

![Mode DesignCraft: bilah menu bawaan dengan menu PubGen sebelum Help, panel Properties/Pages, dan kanvas](../../images/pgs-layout-mode.png)

*Mode **DesignCraft** — bilah bawaan `File Edit Layout Type Object Table View Window PubGen Help`, panel Properties/Pages, dan kanvas halaman. Menu **PubGen** di sini membawa seluruh aksi generator.*

Semua yang dihasilkan generator adalah dokumen DesignCraft biasa yang bisa diedit. Dokumen yang disimpan di samping sebuah `.pubgen` menjadi tata letak sidecar paket itu (`NAMA.designcraft`).

### Beralih mode

- Cara utama: dropdown mode di kiri bilah atas (**DesignCraft Layout Studio** / **Publication Orchestrator** / **Content Workbook**), atau baris mode di menu **Tampilan** (**Orkestrator Publikasi**, **Workbook Konten**, **Add-ons Maker**, **Studio Tata Letak DesignCraft**).
- Pintasan mode: `Ctrl+1` DesignCraft, `Ctrl+2` Orchestrator, `Ctrl+3` Workbook, `Ctrl+4` Add-ons Maker.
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

Baris **Mode Dua Bahasa** pada menu **Alat Publikasi** (`Ctrl+Shift+L`) mencentang atau melepas keluaran dwi bahasa. Baris ini aktif secara bawaan untuk profil DDA; profil yang `structure.bilingual = false` (misalnya add-on **BPS Berita Resmi Statistik (BRS)**) mematikannya, dan Anda bisa mencentang ulang untuk keluaran Indonesia–Inggris.

- **`Single Lang`**: Pembuatan publikasi satu bahasa (monolingual) standar seperti sebelumnya.
- **`Dual Lang`**: Menghasilkan publikasi dwi bahasa Indonesia-Inggris sesuai standar publikasi BPS:
  - **Sampul Depan**: Menampilkan judul bahasa Inggris di bingkai judul kedua yang tersedia pada templat sampul.
  - **Halaman Pembatas Bab (`DIV`)**: Menampilkan judul ganda dengan subjudul bahasa Inggris menggunakan warna aksen.
  - **Bab Ulasan (`RXX`) & Bagian Depan (`BXX`)**: Membuat sebaran berurutan (halaman Indonesia diikuti halaman Inggris).
  - **Tabel Statistik (`XX_XX`)**: Menggunakan tajuk 2 baris (`Tabel` / `Table` miring) dan judul 2 baris dengan teks Inggris dicetak miring.
  - **Grafik (`CXX_XX`)**: Memformat judul dwi bahasa (baris Indonesia, lalu `Figure NN.NN …` miring) dengan tipografi Inggris yang benar.

### AI dalam satu paragraf

Fitur AI bersifat opsional dan dapat diatur lewat **Alat Publikasi ▸ Terjemahan AI ▸ Setup…**. Penyedia yang didukung antara lain **Groq** (punya paket gratis), layanan AI lain yang kompatibel dengan format OpenAI, AI lokal yang berjalan di komputer sendiri (seperti Ollama atau LM Studio), serta **Simentor Managed** khusus akun `@bps.go.id`. Hasil terjemahan disimpan di dalam proyek `.pubgen` dan bisa Anda tinjau dulu di tab **Ulasan Terjemahan**. Untuk latar sampul AI, PGS memakai **Cloudflare Workers AI** atau **Simentor Managed** (§3). Konsistensi istilah dijaga oleh daftar istilah (glosarium) yang bisa Anda edit sendiri. Penyiapan lengkapnya ada di [§13 Terjemahan AI](/guide/12-ai-translate) dan [§16 Mendaftar Akun AI](/guide/15-akun-ai).
