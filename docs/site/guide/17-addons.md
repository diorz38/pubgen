# Add-ons & Market (Paket Tambahan `.pgsaddon`)

PubGen Studio mendukung **paket tambahan (`.pgsaddon`)** agar Anda bisa menambah profil publikasi, templat sampul/halaman, gambar pratinjau, peta GeoJSON, tema warna, daftar istilah (glosarium), atau preset layanan AI **tanpa perlu menginstal ulang aplikasi**.

> **Ringkasnya:** Pengguna biasa cukup memasang file `.pgsaddon` lewat menu aplikasi. Bagian struktur file JSON dan perintah otomatis di bawah hanya diperlukan bagi pembuat templat/add-on atau tim teknis.

---

## 1. Membuka Halaman Add-ons & Market

Di aplikasi, halaman khusus **Add-ons & Market** dapat dibuka melalui:

- Tombol **Add-ons & Market** di halaman **Home** Orchestrator, atau
- Menu bar **PubGen → Manage Add-ons…**.

Halaman ini memiliki 3 tab utama:

| Tab | Fungsi |
|---|---|
| **Installed** | Daftar add-on eksternal `.pgsaddon` yang sudah terpasang di folder `Addons/` beserta badge kapabilitas dan tombol **Remove**. |
| **Built-in** | Daftar add-on bawaan aplikasi (`bps_brs`, `bps_dda`, `bps_general_report`, `corporate_annual`, `academic_monograph`) yang menggunakan skema yang sama. |
| **Market (Coming Soon)** | Ruang yang disiapkan untuk registri **Add-ons Market** mendatang; sementara ini menyediakan pintasan **Install Local .pgsaddon…**. |

---

## 2. Lokasi Folder Add-ons

Add-on disimpan per subfolder di dalam folder konfigurasi aplikasi (otomatis *portable-aware*):

- **Mode terpasang / standar:** `<config_dir>/Addons/<id>/`
- **Mode portable (`portable.txt`):** `DesignCraftData/Addons/<id>/`

Saat dibuka, daftar paket tambahan disimpan sementara oleh aplikasi agar tetap ringan. Tekan tombol **Refresh** bila Anda baru saja menambahkan atau menghapus folder secara manual di Explorer.

---

## 3. Struktur Paket `.pgsaddon` — *Referensi Pembuat Add-on / Teknis*

Sebuah file `.pgsaddon` adalah arsip **ZIP** berisi `addon.json` di root ditambah aset opsional berikut:

```text
contoh-addon.pgsaddon (ZIP)
├── addon.json              # Manifest wajib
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
└── ai_cover_presets.json   # Preset prompt gaya sampul AI
```

### Contoh `addon.json`

```json
{
  "schema_version": 1,
  "id": "lppd-jabar",
  "name": "Template LPPD Jawa Barat",
  "version": "1.0.0",
  "min_pgs_version": "0.10.0",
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

- **Menolak lokasi file tidak aman:** file di dalam arsip tidak boleh mencoba menulis ke luar folder Add-ons (misalnya memakai alamat lengkap Windows atau `..`).
- **Batas jumlah dan ukuran:** mencegah arsip berukuran ekstrem yang memenuhi penyimpanan (maks. 256 file, 32 MB per file, 128 MB total).
- **Melindungi profil bawaan:** add-on luar tidak boleh menimpa profil standar aplikasi (`bps_brs`, `bps_dda`, `corporate_annual`, atau `academic_monograph`).
- **Tidak boleh menyimpan kunci rahasia:** file preset layanan AI (`ai_providers.json`) dilarang berisi API key, token, atau kata sandi. Simpan kunci AI hanya di pengaturan lokal aplikasi.

---

## 5. Integrasi Otomatis ke UI

Begitu sebuah `.pgsaddon` terpasang, asetnya otomatis muncul dan diprioritaskan di aplikasi:

- **Publication Profile:** muncul di switcher profil.
- **Cover & Page Templates:** dicari di add-on sebelum fallback ke bawaan.
- **Thumbnails:** digabung ke pencarian thumbnail (override folder user `PubgenThumbs` tetap paling prioritas).
- **Color Theme & AI Cover Style:** digabung langsung ke dropdown tema sampul dan gaya AI.
- **Stock Maps (GeoJSON):** digabung otomatis ke picker peta sampul dan grafik peta (`*_DESA.geojson`).
- **Glossary:** dicek setelah path glosarium user dan sebelum glosarium bawaan.

---

## 6. Perintah Otomasi / CLI — *Khusus Pengguna Teknis*

Fitur pengelolaan add-on juga terdaftar sebagai perintah:

- `pubgen.manageAddons` — membuka halaman **Add-ons & Market**.
- `pubgen.listAddons` — mengembalikan daftar add-on terpasang dalam format JSON.
- `pubgen.installAddon` — memasang `.pgsaddon` (dengan parameter `path`, atau membuka file picker jika kosong).
- `pubgen.removeAddon` — menghapus add-on terpasang berdasarkan `id`.
