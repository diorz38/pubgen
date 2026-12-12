## 4. Bagian 2: Page from CSV / Excel (Otomasi Pembuatan Halaman & Bab)

Jika Anda memiliki daftar isi atau matriks katalog publikasi di Excel atau CSV, alat ini akan membuatkan puluhan hingga ratusan halaman isi lengkap dengan judulnya secara otomatis.

Alat manual ini tetap ada di **Alat Publikasi ▸ Impor Manual & Tabel** (mode DesignCraft: **PubGen ▸ Impor Manual & Tabel**). Untuk alur utama sehari-hari, impor buku kerja lewat **Impor Manifest (XLSX)** di beranda Orchestrator — kartu halamannya terbentuk otomatis dan bisa diperiksa di tab **Struktur Halaman** (§2).

### Cara Kerja
Daripada menambah halaman baru secara manual satu demi satu lalu mengetik "Tabel 1.1.1 Luas Wilayah Menurut Desa...", PGS membaca data tabel Anda dan menghasilkan halaman-halaman tersebut secara instan.

### Format Berkas Input (CSV & Excel)
- Kartu **Page from CSV** tidak punya tombol **Browse**: berkas `.csv`/`.tsv`/`.xlsx` disiapkan lewat **Excel to CSV Data (.xlsx)…** lalu dipilih pada dialog **Manual CSV & Table Ingest**.
- **Deteksi Pemisah Otomatis**: PGS secara cerdas mengenali apakah berkas Anda menggunakan koma (`,`), titik koma (`;`, format umum pada sistem operasi Indonesia), atau tab.

### Pemetaan Kolom (Type, Number, Title)
PGS membutuhkan tiga informasi pokok dari setiap baris data:
1. **Type (Tipe/Kategori)**: Tingkatan atau jenis judul (contoh: `Tabel`, `BAB`, `Grafik`, `Subbab`).
2. **Number (Nomor)**: Penomoran atau kode judul (contoh: `1.1.1`, `BAB I`, `Grafik 2.1`).
3. **Title (Judul)**: Teks deskripsi isi halaman (contoh: `Luas Wilayah Menurut Desa/Kelurahan`).

Jika berkas Anda memiliki nama kolom seperti `type`, `number`, `title` (atau `kategori`, `nomor`, `judul`), PGS akan memilihnya secara otomatis. Anda juga dapat mengubah dropdown pemetaan secara manual.

### Preset Tata Letak (Layout Presets)
Dropdown **Layout:** berisi tujuh preset:
- **1 Row · 3 Columns** (bawaan, disarankan):
  - Menyusun judul menjadi 1 baris horizontal rapi:
    `Tabel` (kiri) | `1.1.1` (tengah) | `Luas Wilayah Menurut Desa...` (kanan).
  - Lebar kolom disesuaikan secara otomatis dengan panjang teks sehingga tidak ada rongga kosong yang janggal.
- **1 Row · 3 Equal Cols**: satu baris dengan tiga kolom sama lebar.
- **Editorial Chapter (Stacked)**:
  - Menyusun kategori di atas, angka bab besar di tengah, dan judul panjang di bawah. Sangat cocok untuk halaman pembatas bab (contoh: *BAB 1 GEOGRAFI*).
- **Technical Spec Card** dan **Minimal Zine**:
  - Tata letak alternatif bergaya kartu teknis atau minimalis modern.
- **TOC Line (1 paragraph/record)**: satu baris daftar isi untuk setiap baris data.
- **Modular Template**: memakai berkas templat `.designcraft` sendiri; isi kolom **Template:**

### Cakupan Data & Penempatan Halaman
- **All**: Memproses seluruh baris data dari awal hingga akhir.
- **Range**: Hanya memproses baris tertentu saja; isi **From:** dan **To:** untuk menentukan rentangnya.
- **Append to document**: Menambahkan halaman-halaman baru ke bagian paling belakang buku. Hapus centang jika ingin menyisipkan halaman persis setelah halaman yang sedang aktif.

### Menyisipkan Tabel Otomatis dari Kolom 'file'
Jika berkas katalog CSV Anda memiliki kolom ke-4 bernama `file` yang berisi nama berkas tabel (contoh: `01_01.csv`, `01_02.csv`), centang opsi:
`[x] Auto-insert table from 'file' col (e.g. 02_01.csv)`
Maka PGS akan **sekaligus membuat halamannya DAN memasang tabel data statistik yang terformat rapi persis di bawah judul halaman** dalam satu proses!

### Halaman Catatan Publikasi (`Note`)
Baris katalog ber-type `Note` memakai tata letak khusus, bukan preset: kotak judul Arial di tengah yang sepenuhnya
transparan (`Keterangan Publikasi`, atau judul baris tersebut bila ada) dan berkas RTF dari kolom `file` ditempatkan
di bawahnya. Konverter Excel → CSV Data membuat baris ini secara otomatis untuk setiap sheet yang dianggap sheet
catatan: nama `A01`–`A99` atau `A_01`–`A_99`, nama `KETERANGAN` / `KETERANGAN PUBLIKASI` / `CATATAN` /
`CATATAN PUBLIKASI` / `PUBNOTE` / `PUBLICATION_NOTE`, serta setiap sheet yang namanya diawali `G` (`G00`, `G01`, …)
yang dipakai untuk naskah naratif. Sheet seperti itu tidak menghasilkan CSV tabel — hanya baris katalognya
(baris 1: `title;Keterangan Publikasi`, baris 2: `file;notes/A02.rtf`).

RTF halaman catatan boleh memuat penanda yang diisi saat **Generate Publikasi**: `[no_catalogue]`, `[issn]`,
`[volume]`, `[last_roman]` (halaman romawi terakhir), `[last_arabic]`, dan `[last_page]` (jumlah halaman akhir);
bentuk panjang `[last roman page number]`, `[last arabic page number]`, dan `[last page number]` juga dikenali.


