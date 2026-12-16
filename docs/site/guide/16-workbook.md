## 17. Buku Kerja Isi (Content Workbook & Editor Naskah)

Mulai **v0.22.0-pgs.0.10.0**, PubGen Studio menyediakan **Content Workbook** — ruang kerja khusus di dalam file proyek `.pubgen` yang memungkinkan Anda menyimpan dan mengedit isi publikasi langsung di aplikasi, tanpa harus selalu mengandalkan file Excel (`.xlsx`) dan RTF terpisah.

Content Workbook sengaja dipisahkan dari **Kartu Halaman** di Orchestrator:

- **Content Workbook** adalah tempat menyimpan *bahan mentah* (data sampul, tabel, grafik, dan naskah).
- **Kartu Halaman** di Orchestrator mengatur *urutan halaman, tata letak, dan penerbitan PDF*.

---

### 17.1 Membuka Mode Workbook

Ada dua cara masuk ke **Content Workbook**:

1. Klik dropdown mode di kiri bilah atas, lalu pilih **Content Workbook** (atau tekan `Ctrl+3`).
2. Dari jendela edit kartu di **Orchestrator**, klik tautan **Open in Workbook →** untuk langsung melompat ke lembar kerja yang terkait.

Saat **Workbook** aktif, bilah menu menampilkan menu **Workbook**, dan di bagian bawah jendela muncul deretan tab lembar kerja bergaya Excel untuk berpindah antar bagian.

---

### 17.2 Jenis Lembar Kerja di Dalam Workbook

Setiap lembar kerja (*sheet*) memiliki fungsi masing-masing:

| Jenis Sheet | Fungsi |
|---|---|
| **`CoverMeta`** | Informasi sampul publikasi (judul, subjudul, tahun, volume, nomor katalog, ISSN/ISBN, nama instansi). |
| **`Table`** | Data tabel dengan baris dan kolom yang siap disinkronkan menjadi kartu Tabel. |
| **`Chart`** | Data grafik yang terhubung ke kartu Grafik. |
| **`RichDoc`** | Editor naskah visual (WYSIWYG — tampilan sesuai hasil cetak), pengganti file `.rtf` terpisah. |

Saat membuat proyek baru dari profil, lembar kerja awal otomatis dibuatkan sesuai profil yang dipilih. Saat membuka file `.pubgen` versi lama, isinya juga otomatis dimuat ke dalam Workbook.

---

### 17.3 Editor Naskah Visual (Rich Document)

Sheet **`RichDoc`** langsung memakai mesin tata letak teks DesignCraft, sehingga tampilannya mendekati hasil cetak sebenarnya:

- **Gaya Paragraf Standar:** `Body` (teks biasa), `Heading 1`, `Heading 2`, dan `Heading 3` dengan pintasan cepat:
  - `Ctrl+Alt+1` → **Heading 1**
  - `Ctrl+Alt+2` → **Heading 2**
  - `Ctrl+Alt+3` → **Heading 3**
  - `Ctrl+Alt+0` → **Body**
- **Format Teks & Paragraf:** Tebal (**B**), miring (**I**), garis bawah (**U**), ukuran huruf, perataan teks, daftar poin/bernomor, dan pemisah halaman (*page break*).
- **Dwibahasa `ID | EN`:** Tombol pilihan bahasa di bilah editor memudahkan Anda mengedit naskah Indonesia dan Inggris di satu tempat.
- **Impor `.rtf`:** Tombol **Import .rtf…** memuat dokumen RTF lama ke dalam editor sambil tetap menjaga format paragrafnya.

---

### 17.4 Sinkronisasi dengan Excel & Orchestrator

- **Impor dari Excel (`.xlsx`):** Tombol **Import Manifest (XLSX)** di beranda Orchestrator (atau menu **Berkas ▸ Import Excel Workbook (.xlsx)…**) memungkinkan Anda memilih file Excel dan langsung mengisi Workbook di dalam proyek.
- **Ekspor ke Excel (`.xlsx`):** Menu **Berkas ▸ Export Excel Workbook (.xlsx)…** menyimpan kembali isi proyek ke format Excel.
- **Sinkronisasi ke Kartu (`Sync Workbook -> Cards`):** Tombol **`Sync Workbook -> Cards`** di bilah Workbook memperbarui isi kartu halaman dari data Workbook **tanpa menghapus** pengaturan tata letak kartu yang sudah Anda sesuaikan sebelumnya.

---

### 17.5 Penyimpanan di Dalam Proyek `.pubgen`

Setiap kali proyek disimpan (**Berkas ▸ Save Publication (.pubgen)**), seluruh isi Content Workbook ikut tersimpan di dalam satu file `.pubgen` (sebagai data `workbook.json` di dalam arsip proyek). Dengan begitu, file proyek mudah dipindahkan dan dibuka di komputer lain tanpa khawatir kehilangan file Excel atau RTF lokal.

Lihat juga: [§1 Pengenalan PGS](/guide/01-pengenalan) untuk gambaran mode workspace (DesignCraft, Orchestrator, Workbook, dan Add-ons Maker) dan [§14 Tutorial Praktis](/guide/13-tutorial) untuk panduan langkah demi langkah.
