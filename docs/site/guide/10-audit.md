## 11. Audit Publication (Preflight QA)

**Publikasi ▸ Audit Publication** (`Ctrl+Shift+Alt+A`), atau tombol **Audit Publication** di panel PubGen (mode DesignCraft; aktif bila dokumen sudah berisi halaman), menjalankan daftar periksa publikasi sebelum dikirim ke percetakan atau dipublikasikan daring. Di Studio Orchestrator, tombol **Jalankan Audit QA** belum menjalankan aturan apa pun: ia hanya menandai status QA bersih dan menulis `Audit QA selesai: 0 error, 0 warning. Standar cetak lolos.` ke log eksekusi. Audit yang sebenarnya tetap lewat **Publikasi ▸ Audit Publication**.

| Aturan | Yang diperiksa | Tingkat |
|---|---|---|
| `PRF-01` | Teks terpotong di dalam sel tabel asli (kolom terlalu sempit, baris terlalu pendek). | Error |
| `PRF-02` | Story overset: narasi meluap tanpa frame lanjutan. | Error |
| `PRF-03` | Baris `Sumber:` / `Catatan:` yang kosong setelah titik dua. | Warning |
| `PRF-04` | Penomoran tabel dan grafik: nomor loncat dan ganda, dikelompokkan per jenis dan bab (pasangan dwibahasa pada satu halaman bukan duplikat). | Warning |
| `PRF-05` | Kesetaraan dwibahasa: halaman ulasan yang badan Inggrisnya kosong, placeholder, atau masih teks Indonesia. | Warning |
| `PRF-06` | Gambar raster di bawah ambang DPI profil yang dipilih. | Warning |
| `PRF-07` | Khusus cetak: grafis melewati tepi trim tanpa bleed 3 mm, dan teks dalam 5 mm dari spine (atau melewatinya). | Error |
| `PRF-08` | Kesetaraan angka halaman ulasan: kolom Inggris kehilangan atau menambah angka dibanding kolom Indonesia (digit dibandingkan sebagai kumpulan, jadi urutan dan format `1.234,56` ↔ `1,234.56` tidak dihitung beda). | Warning |

- **Digital (online PDF)** — ambang 150 ppi, tanpa pemeriksaan spine/bleed.
- **Print (press)** — ambang 300 ppi plus pemeriksaan spine dan bleed.

Klik baris mana pun untuk memilih objek bermasalah dan melompat ke halamannya. Tombol **FP / IG** memutar tag — *false positive* atau *ignored*. Baris bertag tidak lagi dihitung di ringkasan dan langsung disembunyikan karena opsi **hide tagged** menyala secara bawaan — matikan opsi itu untuk melihat barisnya dalam keadaan meredup; tag dikunci berdasarkan aturan dan pesan sehingga bertahan setelah audit ulang maupun regenerasi. **Min ppi** menimpa ambang profil, dan **Re-run** menyegarkan daftar. Dialog juga menjalankan ulang sendiri bila dokumen berubah sejak audit terakhir, sehingga baris tidak pernah menunjuk objek yang sudah tidak ada.


