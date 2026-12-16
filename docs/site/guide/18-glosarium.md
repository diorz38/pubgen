## 18. Glosarium Istilah (Bahasa Sederhana)

Halaman ini menjelaskan istilah-istilah yang sering muncul di panduan **PubGen Studio (PGS)** dengan bahasa sehari-hari. Jika Anda menemukan istilah yang terasa asing saat membaca panduan lain, silakan cari di sini.

### Istilah File & Proyek

| Istilah | Arti Sederhana |
|---|---|
| **`.pubgen`** | File proyek utama PGS. Satu file ini menyimpan seluruh bahan publikasi Anda (sampul, tabel, grafik, naskah, gambar, daftar istilah, dan hasil terjemahan), sehingga mudah dipindahkan atau dikirim ke komputer lain. |
| **`.designcraft`** | File dokumen tata letak hasil jadi yang bisa dibuka dan dirapikan secara manual di ruang kerja **DesignCraft** (mirip file desain halaman di aplikasi penerbitan lain). |
| **`.xlsx` / Workbook Excel** | File Microsoft Excel berisi lembar kerja (*sheet*) yang menjadi sumber data tabel, grafik, sampul, dan daftar bab publikasi. |
| **`.csv`** | File tabel teks sederhana (biasanya dipisahkan koma atau titik koma). PGS otomatis mengenali pemisah yang dipakai. |
| **`.rtf`** | Format dokumen teks yang bisa disimpan dari Microsoft Word (*Rich Text Format*). Dipakai untuk naskah panjang seperti Kata Pengantar atau Ulasan Bab agar format tebal, miring, dan judul tetap terjaga. |
| **`.geojson`** | File peta digital berisi batas wilayah (desa, kecamatan, kabupaten) yang dipakai untuk membuat peta tematik atau hiasan peta di sampul. |
| **`.pgsaddon`** | Paket tambahan untuk menambah profil, templat sampul, warna, peta, atau daftar istilah ke PGS tanpa perlu menginstal ulang aplikasi. |
| **Manifest (`pubgen_project.json`)** | File daftar proyek untuk fitur penggabungan banyak bab sekaligus (*Publication Compiler*). Pengguna sehari-hari tidak wajib membuatnya — cukup gunakan file `.pubgen`. |
| **Path relatif** | Alamat file singkat yang dihitung dari folder proyek (contoh: `images/logo.png`). Cara ini membuat proyek tetap bisa dibuka di komputer lain, berbeda dengan *path absolut* seperti `F:\FolderPribadi\logo.png`. |

### Ruang Kerja & Tata Letak

| Istilah | Arti Sederhana |
|---|---|
| **Orchestrator** | Beranda dan ruang kerja utama PGS untuk mengimpor data, memilih profil, menyusun kartu halaman, dan menerbitkan PDF. |
| **Content Workbook** | Ruang kerja di dalam PGS untuk mengedit tabel, grafik, info sampul, dan naskah langsung di dalam proyek `.pubgen`. |
| **DesignCraft** | Ruang kerja kanvas tata letak penuh untuk merapikan teks, gambar, posisi kotak, dan sentuhan akhir sebelum cetak. |
| **Add-ons Maker** | Studio di dalam PGS (`Ctrl+4`) untuk membuat, memvalidasi, menguji kompilasi, dan mengemas paket tambahan `.pgsaddon`. |
| **Add-ons Market** | Katalog daring paket `.pgsaddon` (profil, templat, tema, peta, glosarium, preset AI) dengan verifikasi SHA-256 dan pembaruan dari dalam aplikasi. |
| **Profil Publikasi** | Paket pengaturan tampilan standar (ukuran kertas, margin, format tabel, aturan nama lembar Excel). Contoh: *BPS Daerah Dalam Angka (DDA)* atau *BPS BRS*. |
| **Facing Pages (Halaman Ganda)** | Tampilan buku terbuka (halaman kiri dan kanan berhadapan) dengan ruang lebih besar di bagian dalam untuk jilid. Cocok untuk buku cetak. |
| **Single-sided (Halaman Tunggal)** | Tampilan satu halaman berurutan ke bawah. Cocok untuk file PDF digital yang dibaca di layar. |
| **Bleed** | Area lebihan gambar/warna sekitar 3 mm di luar tepi potong kertas, agar hasil cetak tidak menyisakan garis putih di pinggir halaman. |
| **Spine** | Bagian lipatan tengah/punggung buku pada hasil cetak. Teks sebaiknya tidak diletakkan terlalu dekat dengan garis lipatan ini. |
| **DPI / PPI** | Ukuran ketajaman gambar. Untuk PDF digital cukup 150 ppi; untuk cetak percetakan disarankan minimal 300 ppi agar gambar tidak pecah. |
| **Booktabs / Horizontal Rules** | Gaya tabel ilmiah yang hanya memakai garis mendatar (tanpa garis tegak) sehingga lebih bersih dan mudah dibaca. |
| **Preflight / Audit Publication** | Pemeriksaan otomatis sebelum publikasi diterbitkan — misalnya mengecek sel tabel terpotong, sumber kosong, nomor tabel loncat, atau gambar kurang tajam. |
| **WYSIWYG** | Singkatan dari *"apa yang Anda lihat adalah apa yang akan tercetak"* — editor naskah yang tampilannya mendekati hasil cetak sebenarnya. |

### Istilah AI & Otomasi

| Istilah | Arti Sederhana |
|---|---|
| **API Key / Token** | Kode rahasia pribadi dari penyedia layanan AI (seperti Groq atau Cloudflare) agar PGS bisa memakai akun Anda untuk menerjemahkan teks atau membuat latar sampul AI. |
| **Glosarium (Terminologi)** | Daftar padanan istilah resmi Indonesia–Inggris (misalnya *Kecamatan* → *Subdistrict*) agar hasil terjemahan AI selalu seragam. |
| **Memori Terjemahan** | Daftar kalimat yang sudah pernah diterjemahkan atau disetujui sebelumnya di dalam proyek `.pubgen`, sehingga PGS tidak perlu menerjemahkannya ulang. |
| **Local AI** | Layanan AI yang berjalan di komputer Anda sendiri (seperti Ollama atau LM Studio) sehingga teks tidak dikirim ke internet. |
| **CLI (*Command Line*)** | Alat baris perintah untuk pengguna teknis yang ingin menjalankan proses secara otomatis lewat skrip tanpa membuka jendela aplikasi. |
