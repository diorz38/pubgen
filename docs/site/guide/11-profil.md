## 12. Profil Publikasi

Profil adalah gaya rumah publikasi yang dideklarasikan sekali: sheet mana berperan sebagai apa, apa namanya, geometri halaman, struktur bagian awal, dan gaya tabel. Ganti profil, buku kerja yang sama menghasilkan publikasi berbeda.

| Profil | Untuk | Geometri | Tabel |
|---|---|---|---|
| **BPS Daerah Dalam Angka** (`bps_dda`) | Buku tahunan KDA/KCDA resmi (bawaan) | A4, halaman berhadapan, 20,2 / 20 / 17 / 17 mm | baris nomor kolom, palet tema, pembatas bab |
| **BPS Berita Resmi Statistik** (`bps_brs`) | Rilis pers dan rilis berkala (add-on Market `bps_brs`; pasang lewat **Add-ons & Market** bila belum ada) | A4, halaman berhadapan (`"facing_pages": true` di berkas profil; kartu beranda masih menulis *Single Page*), atas/bawah 18 mm, dalam/luar 20 mm; memilih profil ini mematikan keluaran dwi bahasa | baris nomor kolom, baris zebra |
| **BPS General Report** (`bps_general_report`) | Laporan publikasi umum dengan lembar kerja gaya BRS | A4, halaman berhadapan, 18 / 18 / 20 / 20 mm, sampul gaya DDA; footer hitam dari judul publikasi, judul `BAB` dua baris rata tengah | nomor kolom, tanpa baris total, teks paragraf hitam |
| **Laporan Tahunan Korporat** (`corporate_annual`) | Laporan tahunan dan keberlanjutan | A4, berhadapan, 25 / 25 / 22 / 18 mm, label `Section` / `Table` / `Figure` | hanya garis horizontal, corporate navy |
| **Monograf Akademik & Riset** (`academic_monograph`) | Kertas kerja, policy brief, LKIP/LAKIP | A4, berhadapan, 25 / 25 / 25 / 20 mm, `Gambar` untuk figur | tabel tiga garis gaya APA, monokrom |

Cara memakainya:

- **Beranda Orchestrator** — empat kartu profil (**DDA BPS**, **BRS BPS**, **General**, **BPS General Report**) memilih profil, menyetel tata letak, dan langsung membuka Studio. Kartu **General** memakai profil `generic_report`, kartu **BPS General Report** memakai `bps_general_report`. Empat profil bawaan aplikasi adalah `bps_dda`, `bps_general_report`, `corporate_annual`, dan `academic_monograph`; profil tambahan (termasuk `bps_brs`) berasal dari add-on terpasang dan muncul di pemilih profil setelah dipasang lewat **Add-ons & Market**.
- **Dock Profil & Eksekusi** — combo **Publication Profile** di Studio, tempat profil aktif bisa diganti saat proyek terbuka.
- **Alat Publikasi ▸ Profil Publikasi** — daftar yang sama dengan tanda centang, **Customize Active Profile…**, dan **Apply Profile Margins**.
- **Alat Publikasi ▸ Utilitas Halaman & Tata Letak ▸ Standard BPS Margins** (`Ctrl+Alt+Shift+M`) — menerapkan margin **profil aktif** (untuk DDA: 20,2 / 20 / 17 / 17 mm); nilai itu hanya cadangan saat dijalankan tanpa konteks GUI.
- Compiler mematuhi `"profile"` di manifest (§10).

**Kustomisasi** — dibuka lewat **Sesuaikan Profil Aktif…** — mengubah profil aktif di tempat: ukuran halaman dan halaman berhadapan, empat margin, tiga opsi gaya tabel (baris nomor kolom, hanya garis horizontal, baris zebra), prefiks bab/tabel/grafik, serta judul daftar isi. Dialog **Sesuaikan Profil Publikasi** memakai tombol **Terapkan Sesi Ini** untuk menyimpan perubahan dan **Reset ke BPS DDA** untuk kembali ke bawaan. Label sumber dan catatan, penomoran bagian awal, pembatas bab, sampul dalam/belakang, dan judul daftar tabel/grafik tidak ada di dialog ini; aturlah lewat berkas profilnya.

Dua hal yang perlu diketahui: pilihan profil aktif hanya berlaku selama aplikasi sedang dibuka (saat dibuka ulang kembali ke profil bawaan). Sementara itu, profil khusus yang Anda ubah akan ikut tersimpan di dalam proyek saat disimpan bersama konfigurasi proyek; ekspor/impor profil sebagai file terpisah belum tersedia.


