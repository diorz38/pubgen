## 10. Publication Compiler (Penggabung Banyak Bab Sekaligus)

Fitur ini dipakai bila publikasi Anda terdiri dari banyak file Excel bab (misalnya `BAB_01.xlsx` sampai `BAB_10.xlsx`) dan ingin disusun sekaligus dalam satu proses lewat file daftar proyek **`pubgen_project.json`**. Buka dari **Publikasi ▸ Compile Publication** (`Ctrl+Shift+B`) atau kartu **Publication Compiler** di panel PubGen (mode DesignCraft).

> **Untuk pemakaian sehari-hari:** Anda tidak wajib membuat file `pubgen_project.json`. Di mode **Orchestrator**, cukup simpan proyek sebagai **`.pubgen`** lalu klik **Generate Publikasi** atau **Generate & Rilis PDF** di tab **Profil & Eksekusi** (§2).

- **Manifest** — ketik jalurnya atau pakai **Buka…**. Manifest terakhir yang dibuka diingat dan dipakai saat kolom kosong.
- **New…** — formulir pembuat proyek bertab: judul publikasi, mode dwibahasa, berkas keluaran (dokumen dan PDF), daftar bab, buku kerja bagian awal, sampul (gaya, tema, sampul dalam/belakang), daftar isi (penempatan dan daftar mana saja), penomoran halaman, serta preset header/footer. Margin dan halaman berhadapan tidak diisi di sini — keduanya diambil dari profil. Hasilnya `pubgen_project.json` yang siap dijalankan.
- **Compile** — menjalankan alur dengan bilah progres dan tombol **Batal** yang berfungsi. Tanda titik menandai baris menu Publication selama proses berjalan.
- Build yang gagal atau dibatalkan tidak menyentuh dokumen sebelumnya: berkas hasil disimpan pada langkah kedua terakhir. Dokumen yang sudah terbuka di tab tidak pernah ditimpa — build dilewati.

### Contoh Isi File Daftar Proyek (`pubgen_project.json`) — *Referensi Lanjutan*

Anda biasanya tidak perlu mengetik file ini secara manual karena tombol **New…** di atas akan membuatnya otomatis. Contoh di bawah ini disediakan bagi pengguna lanjutan yang ingin memeriksa atau mengedit strukturnya:

```json
{
  "version": 1,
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

#### Menjalankan lewat Baris Perintah (CLI) — *Khusus Pengguna Teknis*

Compiler juga bisa dijalankan tanpa membuka jendela aplikasi lewat `pgs-export` dan `pgs-cli`: `pgs-export project.pubgen --workbook sources.xlsx` membuat file daftar proyek dari `.pubgen`, lalu `pgs-cli compile pubgen_project.json` menghasilkan dokumen dan PDF. Untuk integrasi otomatis, tersedia perintah `{"command":"pubgen.compileProject","params":{"path":"…/pubgen_project.json","pdf":"…/out.pdf"}}` (tambahkan `"sync": false` agar berjalan bertahap di panel).

PDF yang dihasilkan adalah ekspor biasa. Preset **Print (PDF/X-4)** dan **Web** khusus PGS belum tersedia — untuk sekarang ekspor lewat **Berkas ▸ Ekspor PDF…** di kedua mode. **Generate & Rilis PDF** di Studio menulis PDF rilis itu langsung setelah kompilasi.


