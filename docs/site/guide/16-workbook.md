## 17. Content Workbook (Mode Workbook & Editor WYSIWYG)

Mulai **v0.22.0-pgs.0.10.0**, PubGen Studio menyediakan **Content Workbook** — ruang kerja terpisah di dalam paket `.pubgen` (`workbook.json`) yang menggantikan kebutuhan berkas `.xlsx` dan `.rtf` eksternal.

Content Workbook sengaja dipisahkan dari **Publication Cards** di Orchestrator:

- **Content Workbook** adalah *sumber data & naskah* (metadata sampul, tabel, grafik, dan dokumen narasi WYSIWYG).
- **Publication Cards** di Orchestrator mengatur *urutan halaman, tata letak, dan penerbitan PDF*.

---

### 17.1 Membuka Mode Workbook

Ada dua cara masuk ke **Content Workbook**:

1. Klik pil mode **`Workbook`** pada bilah atas (`DesignCraft | Orchestrator | Workbook`).
2. Dari modal edit kartu di **Orchestrator**, klik tautan **Open in Workbook →** untuk langsung melompat ke sheet yang terkait.

Saat **Workbook** aktif, bilah menu menampilkan menu top-level **Workbook**, dan bagian bawah jendela menampilkan strip tab sheet bergaya Excel untuk berpindah antar sheet.

---

### 17.2 Jenis Sheet di Dalam Workbook

Setiap sheet memiliki tipe (`SheetKind`) tersendiri:

| Jenis Sheet | Fungsi |
|---|---|
| **`CoverMeta`** | Metadata sampul publikasi (judul, subjudul, tahun, volume, katalog, ISSN/ISBN, instansi). |
| **`Table`** | Data tabel terstruktur native dengan header kolom dan baris yang siap disinkronkan ke kartu Tabel. |
| **`Chart`** | Data seri grafik native yang terhubung ke kartu Grafik. |
| **`RichDoc`** | Dokumen narasi **WYSIWYG** (pengganti berkas `.rtf` eksternal) yang langsung memakai mesin tipografi DesignCraft. |

Saat membuat proyek baru dari profil, workbook otomatis di-seed sesuai profil aktif (`Workbook::seed_for_profile`). Saat membuka paket `.pubgen` versi lama (v1/v2/v3), workbook otomatis dihidrasi dari konten yang ada (`Workbook::from_project_content`).

---

### 17.3 Editor WYSIWYG Rich Document

Sheet **`RichDoc`** menggunakan `Document` + `Story` + `TypeTool` asli milik DesignCraft, sehingga tampilannya sesuai hasil cetak (print-fidelity):

- **Style Paragraf Standar:** `Body`, `Heading 1`, `Heading 2`, dan `Heading 3` dengan pintasan cepat:
  - `Ctrl+Alt+1` → **Heading 1**
  - `Ctrl+Alt+2` → **Heading 2**
  - `Ctrl+Alt+3` → **Heading 3**
  - `Ctrl+Alt+0` → **Body**
- **Formatting Inline & Paragraf:** Tebal (**B**), miring (**I**), garis bawah (**U**), ukuran font, perataan teks, daftar bullet/bernomor, dan page break.
- **Dwibahasa `ID | EN`:** Toggle bahasa di bilah editor memungkinkan penyuntingan naskah Indonesia dan Inggris di sheet yang sama.
- **Impor `.rtf`:** Tombol **Import .rtf…** memuat dokumen RTF lama ke dalam `RichDoc` native sambil mempertahankan format paragraf.

---

### 17.4 Sinkronisasi dengan Excel & Orchestrator

- **Impor Manifest `.xlsx`:** Menekan **Import Manifest (XLSX)** di beranda Orchestrator (atau menu **Berkas ▸ Import Excel Workbook (.xlsx)…**) membuka dialog file native non-blocking (perbaikan v0.10.0) dan otomatis mengisi `workbook.json` dari sheet yang diimpor.
- **Ekspor `.xlsx`:** Menu **Berkas ▸ Export Excel Workbook (.xlsx)…** menyimpan kembali isi workspace ke format Excel melalui dialog simpan native.
- **Sinkronisasi ke Kartu (`Sync Workbook -> Cards`):** Tombol **`Sync Workbook -> Cards`** di bilah Workbook memperbarui kartu publikasi dari isi workbook secara **non-destruktif** tanpa menghapus pengaturan tata letak kartu yang sudah Anda sesuaikan.

---

### 17.5 Persistensi dalam Paket `.pubgen`

Setiap kali proyek disimpan (**Berkas ▸ Save Publication (.pubgen)**), seluruh sheet Content Workbook ikut tersimpan sebagai **`workbook.json`** di dalam arsip ZIP `.pubgen`. Paket tetap portabel dan dapat dibuka kembali di komputer lain tanpa ketergantungan path `.xlsx` atau `.rtf` lokal.

Lihat juga: [§1 Pengenalan PGS](/guide/01-pengenalan) untuk gambaran tiga mode (`DesignCraft | Orchestrator | Workbook`) dan [§13 Tutorial Praktis](/guide/13-tutorial) untuk alur kerja end-to-end.
