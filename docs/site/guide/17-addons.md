# Add-ons & Market (Paket Tambahan `.pgsaddon`)

PubGen Studio mendukung **paket tambahan (`.pgsaddon`)** agar Anda bisa menambah profil publikasi, templat sampul/halaman, gambar pratinjau, peta GeoJSON, tema warna, daftar istilah (glosarium), atau preset layanan AI **tanpa perlu menginstal ulang aplikasi**. Paket dapat dipasang dari **Add-ons & Market**, diunduh dari **Market** daring, atau dibuat sendiri lewat studio **Add-ons Maker** dan `pgs-cli addon`.

> **Ringkasnya:** Pengguna biasa cukup memasang file `.pgsaddon` dari halaman **Add-ons & Market** atau tab **Market**. Bagian struktur file JSON dan perintah otomatis di bawah diperlukan bagi pembuat templat/add-on atau tim teknis.

---

## 1. Membuka Halaman Add-ons & Market

Di aplikasi, halaman khusus **Add-ons & Market** dapat dibuka melalui:

- Tombol **Add-ons & Market** di halaman **Home** Orchestrator, atau
- Menu **Alat Publikasi ▸ Utilitas Halaman & Tata Letak ▸ Manage Add-ons (.pgsaddon)…** (mode Orchestrator) atau submenu yang sama di menu **PubGen** (mode DesignCraft).

Halaman ini memiliki 3 tab utama, ditambah kotak pencarian, tombol **Refresh**, dan tombol **Install Add-on (.pgsaddon)…**:

| Tab | Fungsi |
|---|---|
| **Installed** | Daftar add-on eksternal `.pgsaddon` yang sudah terpasang di folder `Addons/` beserta badge kapabilitas, catatan, dan tombol **Remove**. |
| **Built-in** | Daftar empat add-on bawaan aplikasi: `bps_dda`, `bps_general_report`, `corporate_annual`, dan `academic_monograph`. `bps_dda` membawa profil, aturan deklaratif, templat, thumbnail, dan glosarium; tiga lainnya berupa profil bawaan. |
| **Market** | Katalog **Add-ons Market** yang aktif. Aplikasi mengambil `registry.json` dari `https://diorz38.github.io/pgs-addons-market/registry.json` (disimpan sebagai cache `registry_cache.json` di folder `Addons/` agar tetap bisa dibaca saat offline), memvalidasi URL HTTPS dan SHA-256, lalu menampilkan filter kategori, akses **Free** / **Paid**, status **Installed** / **Not Installed** / **Updates**, pencarian, urutan **Featured** / **Name** / **Updated** / **Size**, thumbnail dan jendela pratinjau, tombol pasang/perbarui, **Update All**, serta unduh manual untuk paket gratis. Paket berbayar menautkan ke halaman pembelian (`buy_url`) dan tidak diunduh langsung. |

> **Catatan BPS BRS:** profil **BPS Berita Resmi Statistik (`bps_brs`)** bukan lagi add-on bawaan. Paket resminya (`bps_brs.pgsaddon`) tersedia di tab **Market**; pasang dulu dari sana sebelum memakai kartu **BRS BPS** atau profil `bps_brs`.

---

## 2. Lokasi Folder Add-ons

Add-on disimpan per subfolder di dalam folder konfigurasi aplikasi (otomatis *portable-aware*):

- **Mode terpasang / standar:** `<config_dir>/Addons/<id>/`
- **Mode portable (`portable.txt`):** `DesignCraftData/Addons/<id>/`

Saat dibuka, daftar paket tambahan disimpan sementara oleh aplikasi agar tetap ringan. Tekan tombol **Refresh** bila Anda baru saja menambahkan atau menghapus folder secara manual di Explorer. Cache registri Market disimpan sebagai `registry_cache.json` di folder `Addons/` yang sama.

---

## 3. Struktur Paket `.pgsaddon` — *Referensi Pembuat Add-on / Teknis*

Sebuah file `.pgsaddon` adalah arsip **ZIP** berisi `addon.json` di root ditambah aset opsional berikut:

```text
contoh-addon.pgsaddon (ZIP)
├── addon.json              # Manifest wajib (id, name, version, note)
├── profile.json            # Profil PubgenProfile (geometri, margin, routing sheet, styling tabel)
├── extensions.json         # Opsional: aturan deklaratif header_footer, page_numbering, paragraph_layout, slots
├── templates/
│   ├── covers/             # Template sampul (*.designcraft)
│   ├── dividers/           # Template pembatas bab (*.designcraft)
│   ├── data_tables/        # Template tabel (*.designcraft)
│   └── front_matter/       # Template halaman depan (*.designcraft)
├── thumbs/                 # Gambar preview thumbnail (*.png, *.jpg, *.jpeg, *.webp, *.gif)
├── maps/                   # Peta GeoJSON (*.geojson; akhiran _DESA.geojson untuk peta chart)
├── themes.json             # Preset palet warna sampul
├── glossary.json           # atau glossary.csv — glosarium istilah resmi
├── ai_providers.json       # Preset endpoint proxy AI (TANPA API key/secret)
├── ai_cover_presets.json   # Preset prompt gaya sampul AI
└── samples/                # Opsional: berkas contoh untuk pengujian
```

`extensions.json` dapat diletakkan sebagai berkas terpisah (dipakai bila blok deklaratif tidak ditulis di `profile.json`) atau digabung ke `profile.json`. Paket juga boleh menunjuk folder/berkas lain lewat field manifest seperti `templates_dir`, `thumbs_dir`, `maps_dir`, `themes`, `glossary`, `ai_providers`, `ai_cover_presets`, dan `samples_dir`.

### Contoh `addon.json`

Field `note` **wajib** dan tidak boleh kosong; `author` dan `provides` opsional. `id` memakai huruf kecil, angka, `-`, atau `_` (1–64 karakter, diawali huruf/angka).

```json
{
  "schema_version": 1,
  "id": "lppd-jabar",
  "name": "Template LPPD Jawa Barat",
  "version": "1.0.0",
  "min_pgs_version": "0.11.0",
  "author": "Tim LPPD",
  "provides": ["Publication"],
  "note": "Paket profil, sampul, tema warna, peta, dan glosarium untuk publikasi LPPD.",
  "description": "Profil, sampul, tema warna, peta, dan glosarium untuk publikasi LPPD.",
  "profile": "profile.json",
  "templates_dir": "templates",
  "thumbs_dir": "thumbs",
  "maps_dir": "maps",
  "themes": "themes.json",
  "glossary": "glossary.json",
  "ai_providers": "ai_providers.json",
  "ai_cover_presets": "ai_cover_presets.json"
}
```

### Contoh `themes.json`

Mendukung array langsung atau objek `{"themes": [...]}`:

```json
{
  "themes": [
    {
      "name": "Emerald Slate",
      "primary": "#0f766e",
      "accent": "#f59e0b",
      "dark": "#0f172a"
    }
  ]
}
```

### Contoh `ai_cover_presets.json`

Mendukung array langsung atau objek `{"presets": [...]}`:

```json
[
  {
    "name": "Botanical Grid",
    "style_words": "minimal botanical vector grid, clean editorial layout",
    "description": "Sampul vektor minimalis bernuansa grid botani."
  }
]
```

---

## 4. Aturan Keamanan Otomatis

Saat memasang file `.pgsaddon`, PGS memeriksa beberapa hal secara otomatis demi keamanan komputer Anda:

- **Menolak lokasi file tidak aman:** file di dalam arsip tidak boleh mencoba menulis ke luar folder Add-ons (misalnya memakai alamat lengkap Windows, drive letter, atau `..`).
- **Batas jumlah dan ukuran:** mencegah arsip berukuran ekstrem yang memenuhi penyimpanan (maks. 256 file, 32 MB per file, 128 MB total).
- **Melindungi profil bawaan:** add-on luar tidak boleh memakai ID bawaan yang dilindungi (`bps_dda`, `corporate_annual`, atau `academic_monograph`). ID lain seperti `bps_brs` dapat dipasang dari Market.
- **Tidak boleh menyimpan kunci rahasia:** file preset layanan AI (`ai_providers.json`) dilarang berisi API key, token, atau kata sandi. Simpan kunci AI hanya di pengaturan lokal aplikasi.
- **Verifikasi Market:** unduhan Market wajib HTTPS, dicocokkan dengan SHA-256 di registri, dan melewati batas ukuran yang sama sebelum diproses oleh pemasang `.pgsaddon`.

---

## 5. Integrasi Otomatis ke UI

Begitu sebuah `.pgsaddon` terpasang, asetnya otomatis muncul dan diprioritaskan di aplikasi:

- **Publication Profile:** muncul di pemilih profil dan menu Profil Publikasi.
- **Cover & Page Templates:** dicari di add-on sebelum fallback ke bawaan.
- **Thumbnails:** digabung ke pencarian thumbnail (override folder user `PubgenThumbs` tetap paling prioritas).
- **Color Theme & AI Cover Style:** digabung langsung ke dropdown tema sampul dan gaya AI.
- **Stock Maps (GeoJSON):** digabung otomatis ke picker peta sampul dan grafik peta (`*_DESA.geojson`).
- **Glossary:** dicari di glosarium add-on terpasang setelah path glosarium user dan sebelum glosarium bawaan.

---

## 6. Add-ons Maker (Studio Internal) — *Khusus Pembuat Add-on*

**Add-ons Maker** adalah studio di dalam PGS untuk membuat, memvalidasi, menguji kompilasi, dan mengemas paket `.pgsaddon` tanpa alat terpisah. Buka lewat menu **Tampilan ▸ Add-ons Maker** atau `Ctrl+4`; nama mode yang aktif akan tampil di tombol dropdown mode. Sebagian besar label antarmuka studio ini berbahasa Inggris.

Bilah atas berisi **New Add-on...**, **Open Folder...**, **Save**, **Validate**, dan **Preview & Export**, beserta jalur folder kerja. Tombol **New Add-on...** membuka dialog **Create New Add-on Package**: pilih jenis (Publication, Maps, Covers, Themes, Glossary, AI Presets), isi ID, Display Name, Author, lalu pilih folder induk untuk membuat kerangka paket.

Lima tab studio:

| Tab | Fungsi |
|---|---|
| **1. Package Info** | Metadata `addon.json` (ID, nama, versi semver, min PGS version, author, short note, description), kategori `provides` untuk Market, sektor profil, dan komponen paket yang dibundel (profil, templat sampul, tema warna, glosarium, peta GeoJSON, gambar pratinjau, AI provider, AI cover presets). |
| **2. Page & Structure** | Geometri halaman, facing pages, bilingual, empat margin, struktur bagian awal/pembatas/sampul, penomoran halaman, tipografi dan kolom narasi, aturan header/footer, serta gaya tabel dan palet tema. |
| **3. Templates & Themes** | Membuat templat sampul awal (*starter*), mengimpor templat `.designcraft`, mengimpor peta GeoJSON, membuka templat dengan **Edit in DesignCraft**, mengatur slot dan anggaran karakter, serta mengelola preset tema warna. |
| **4. Content & Glossary** | Pola regex perutean sheet (cover, divider, narrative, table, chart, graphic) dengan **Live Regex Tester**, nomenklatur (prefiks bab/tabel/grafik, judul TOC), daftar istilah glosarium ID↔EN, dan preset AI (provider endpoint dan prompt sampul, tanpa rahasia). |
| **5. Preview & Export** | **Run Validation Check** (validitas manifest, path, anggaran, regex, templat), pilihan bahasa sampel (ID/EN/Bilingual), **Test Compile Sample** yang mengompilasi sampel sintetis dan menampilkan pratinjau PDF, **Export .pgsaddon Archive...** dengan **Market Base URL**, SHA-256 hasil paket, dan **Copy registry.json Snippet**. |

Paket yang diekspor memakai alamat unduhan `<market-base-url>/addons/<id>.pgsaddon`, thumbnail `<market-base-url>/previews/<id>-thumb.png`, dan pratinjau `<market-base-url>/previews/<id>-preview.png`; sematkan entri `registry.json` tersebut ke registri Market Anda.

---

## 7. Perintah Otomasi & CLI — *Khusus Pengguna Teknis*

Fitur pengelolaan add-on juga terdaftar sebagai perintah aplikasi:

- `pubgen.manageAddons` — membuka halaman **Add-ons & Market**.
- `pubgen.listAddons` — mengembalikan daftar add-on terpasang dalam format JSON.
- `pubgen.installAddon` — memasang `.pgsaddon` (dengan parameter `path`, atau membuka file picker jika kosong).
- `pubgen.removeAddon` — menghapus add-on terpasang berdasarkan `id`.

Pipeline pembuatan add-on tersedia di `pgs-cli addon`:

```sh
pgs-cli addon new <ID> [--name <NAME>] [--kind <publication|maps|covers|themes|glossary|ai>] \
    [--author <AUTHOR>] [--out <DIR>] [--json]
pgs-cli addon check <DIR_OR_PGSADDON> [--strict] [--json]
pgs-cli addon preview <DIR_OR_PGSADDON> [--out <DIR>] [--lang <id|en|id_en>] [--json]
pgs-cli addon pack <DIR> [--out <DIR>] [--market-base-url <URL>] [--json]
```

- `new` membuat kerangka add-on sesuai jenis.
- `check` memvalidasi struktur, manifest, dan keamanan; `--strict` menggagalkan juga saat ada warning.
- `preview` mengompilasi sampel sintetis memakai paket tersebut tanpa membuka GUI.
- `pack` menjalankan validasi lebih dulu, lalu menghasilkan arsip `.pgsaddon`, SHA-256, dan potongan entri `registry.json`.

Saat mengompilasi, `pgs-cli build <PROJECT.pubgen>` otomatis membaca folder Add-ons pengguna; gunakan `--addons-dir <DIR>` untuk menunjuk folder lain atau `--no-addons` untuk mengompilasi hanya dengan profil dan aset bawaan.
