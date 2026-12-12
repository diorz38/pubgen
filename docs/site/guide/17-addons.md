# Add-ons & Market (`.pgsaddon`)

PubGen Studio mendukung paket **add-on berbasis data (`.pgsaddon`)** agar profil publikasi, template sampul/halaman, thumbnail, peta GeoJSON, tema warna, glosarium istilah, dan preset proxy AI dapat ditambahkan atau diperbarui **tanpa perlu mengompilasi ulang (`rebuild`) `pgs.exe`**.

---

## 1. Membuka Halaman Add-ons & Market

Di aplikasi, halaman khusus **Add-ons & Market** dapat dibuka melalui:

- Tombol **Add-ons & Market** di halaman **Home** Orchestrator, atau
- Menu bar **PubGen → Manage Add-ons…** (perintah `pubgen.manageAddons`).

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

Saat pertama kali dibutuhkan, daftar add-on di-cache sehingga tidak membaca disk di setiap frame UI. Gunakan tombol **Refresh** jika Anda mengubah isi folder `Addons/` secara manual.

---

## 3. Struktur Paket `.pgsaddon`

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

## 4. Aturan Keamanan Paket

Saat menginstal `.pgsaddon`, PGS menerapkan validasi otomatis:

- **Anti Zip Slip / path traversal:** path absolut, `..`, dan prefix drive Windows ditolak.
- **Batas ukuran & jumlah file:** mencegah arsip berbahaya/zip bomb (maks. 256 entry, 32 MiB/file, 128 MiB total).
- **Proteksi ID bawaan:** add-on eksternal tidak boleh menimpa ID `bps_brs`, `bps_dda`, `corporate_annual`, atau `academic_monograph`.
- **Tanpa kredensial di add-on:** `ai_providers.json` menolak field rahasia (`api_key`, `apikey`, `token`, `access_token`, `secret`, `password`, `authorization`). Simpan API key di pengaturan lokal / OS keyring.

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

## 6. Perintah Otomasi / CLI

Fitur pengelolaan add-on juga terdaftar sebagai perintah:

- `pubgen.manageAddons` — membuka halaman **Add-ons & Market**.
- `pubgen.listAddons` — mengembalikan daftar add-on terpasang dalam format JSON.
- `pubgen.installAddon` — memasang `.pgsaddon` (dengan parameter `path`, atau membuka file picker jika kosong).
- `pubgen.removeAddon` — menghapus add-on terpasang berdasarkan `id`.
