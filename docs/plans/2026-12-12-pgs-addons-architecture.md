# Rencana Arsitektur Add-on PubGen Studio (`.pgsaddon`)

Tanggal: 2026-12-12  
Branch referensi: `pgs-0.10.X` (`v0.22.0-pgs.0.10.0`)  
Status: **Rancangan / Draft** (belum diimplementasikan)

---

## 1. Tujuan

Memungkinkan penambahan fitur spesifik di **PubGen Studio (PGS)** tanpa harus melakukan kompilasi ulang (`rebuild`) aplikasi utama `pgs.exe`, seperti:

- Template publikasi baru (LPPD, RPJMD, Statistik Sektoral, Laporan Tahunan, dll.)
- Profil publikasi khusus (`PubgenProfile`: geometri, margin, routing sheet Excel, gaya tabel)
- Palet warna/tema dan glosarium istilah resmi instansi
- Preset **proxy AI** (mis. 9router, LiteLLM, OpenRouter, Ollama internal, atau gateway instansi)
- Konektor/otomasi eksternal opsional (bila suatu saat dibutuhkan logika kustom)

## 2. Batasan Arsitektur Repo

Sesuai `AGENTS.md`:

- **Rust-only:** tanpa runtime JavaScript/TypeScript, Electron, atau webview.
- **`unsafe_code = "forbid"`:** tidak menggunakan dynamic library loading (`libloading`/DLL/`.so`) karena membutuhkan `unsafe`, rentan ABI mismatch antar rilis Rust, dan berisiko saat review Microsoft Store (MSIX).
- **Headless-first:** setiap fitur harus bekerja melalui `pubgen-core` / perintah engine terdaftar, bukan hanya GUI.
- **Keamanan rahasia:** API key/token tidak boleh disimpan di dalam paket add-on, log, atau repositori.

---

## 3. Arsitektur Add-on Berlapis (3 Tier)

### Tier 1 — Data-Driven Add-on Pack (`.pgsaddon` / ZIP) *(Prioritas Utama)*

Satu arsip ZIP (atau subfolder di `config_dir/Addons/<id>/`, otomatis portable-aware di `DesignCraftData/Addons/<id>/`) tanpa kode executable:

```text
addon-lppd-jabar.pgsaddon (ZIP)
├── addon.json          # manifest: id, name, version, min_pgs_version, capabilities
├── profile.json        # skema PubgenProfile (geometri, margin, sheet_routing, table_styling)
├── templates/          # file .designcraft (cover, divider, table, front_matter)
├── themes.json         # palet warna tabel & sampul
├── glossary.csv        # istilah resmi instansi/sektor
├── ai_providers.json   # preset endpoint proxy AI (non-rahasia)
└── samples/            # (opsional) contoh .xlsx / .pubgen
```

**Contoh draf `addon.json`:**

```json
{
  "schema_version": 1,
  "id": "lppd-jabar",
  "name": "Template LPPD Jawa Barat",
  "version": "1.0.0",
  "min_pgs_version": "0.10.0",
  "description": "Profil, template sampul/pembatas, tema warna, dan glosarium untuk publikasi LPPD.",
  "profile": "profile.json",
  "templates_dir": "templates",
  "themes": "themes.json",
  "glossary": "glossary.csv",
  "ai_providers": "ai_providers.json",
  "samples_dir": "samples"
}
```

**Keunggulan Tier 1:**
- Langsung memanfaatkan schema yang sudah ada (`PubgenProfile` di `crates/pubgen-core/src/profiles.rs`, template slot `#slot:text:*` / `#slot:story:*`, `themes.rs`, dan format glosarium CSV).
- Aman untuk **Microsoft Store (MSIX)** maupun distribusi **portable** (tidak mengeksekusi kode asing).
- Mencakup ±80% kebutuhan add-on tanpa rebuild `pgs.exe`.

### Tier 2 — Preset Proxy AI / Kredensial Terkelola (Deklaratif)

File `ai_providers.json` hanya menyimpan konfigurasi **non-rahasia**:

```json
{
  "providers": [
    {
      "id": "bps-internal-proxy",
      "label": "Proxy AI Internal (OpenAI-compatible)",
      "kind": "openai_compatible",
      "base_url": "https://ai-proxy.example.internal/v1",
      "default_model": "llama-3.3-70b-versatile",
      "auth_type": "bearer"
    }
  ]
}
```

- Memanfaatkan transport OpenAI-compatible yang sudah tersedia (`custom_base_url`).
- **API key / token** tidak pernah disimpan di file add-on — tetap dikelola lewat **Windows Credential Manager** / `designcraft-simentor` (terenkripsi ChaCha20-Poly1305) atau input manual pengguna di dialog setup.
- Untuk endpoint dengan autentikasi khusus (mis. SSO instansi/OAuth), gunakan Tier 3.

### Tier 3 — Out-of-Process Add-on (CLI / MCP / Sidecar) *(Opsional, Lanjutan)*

Hanya untuk kebutuhan yang benar-benar memerlukan kode/logika kustom (mis. konektor langsung ke database/API eksternal, validator QA khusus, atau transformasi tabel kompleks):

- Dijalankan sebagai **proses terpisah** (CLI/sidecar eksternal) yang berkomunikasi melalui JSON stdio, HTTP lokal, atau **MCP**.
- Memanfaatkan kontrak perintah yang sudah ada (`engine.commands`, `pgs-cli`, `designcraft-cli mcp`).
- Tetap mematuhi `unsafe_code = "forbid"`, isolasi crash, dan pembatasan root akses (`--automation-read-root` / `--automation-write-root`).

---

## 4. Tahapan Implementasi Minimal (Fase 1)

1. **`crates/pubgen-core/src/addons.rs`:**
   - Struct `AddonManifest`, `AiProviderPreset`, dan `InstalledAddon`.
   - Scanner direktori `config_dir/Addons/` (portable-aware di `DesignCraftData/Addons/`).
   - Installer/uninstaller `.pgsaddon` ZIP dengan validasi ketat: tolak path traversal (`..`), batas ukuran total/per-file, batas jumlah entry ZIP, dan validasi JSON strict.
   - Unit test untuk parsing manifest, penolakan zip berbahaya (zip slip / path traversal), dan resolusi aset.
2. **Integrasi Resolver (`pubgen-core` & `designcraft-ui-egui`):**
   - `ProfileManager`: mendaftarkan profil dari add-on aktif ke daftar **Publication Profile** (di Orchestrator dan panel PubGen).
   - `resolve_template_path_spec`: mencari template di `templates/` milik add-on aktif sebelum fallback ke `assets/templates/`.
   - Glosarium add-on dapat digabung ke glosarium aktif (dengan prioritas istilah yang sudah direview pengguna).
   - `ai_providers.json`: menampilkan preset proxy AI di dropdown penyedia pada dialog **AI Translator Setup**.
3. **UI Minimal & Perintah Terdaftar:**
   - Daftarkan perintah UI/engine untuk `install`, `list`, `enable/disable`, dan `remove` add-on agar bisa dipakai dari GUI maupun CLI.
   - Tambahkan tombol **Install Add-on (.pgsaddon)...** (memakai `DesignApp::ask_open` non-blocking) dan daftar add-on aktif (enable/disable/hapus) di dialog pengaturan.
4. **Distribusi:**
   - Paket `.pgsaddon` dapat didistribusikan mandiri (mis. via GitHub Release terpisah atau drive internal instansi) tanpa merilis ulang `pgs.exe`.

---

## 5. Menjadikan BRS & DDA sebagai Built-in Default Add-on

Tujuan jangka panjangnya adalah menjadikan **PGS inti sebagai mesin tata letak publikasi yang netral**, sementara **BRS (`bps_brs`)** dan **DDA (`bps_dda`)** (serta preset `corporate_annual` dan `academic_monograph`) menjadi **built-in default add-on** yang memakai **schema yang sama persis** dengan add-on eksternal `.pgsaddon`.

### 5.1 Lokasi & Bundling Default Add-on

- Disimpan di `assets/addons/bps_brs/` dan `assets/addons/bps_dda/` (dan dapat di-embed saat build atau ikut terpaket di distribusi portable/MSIX).
- Pengguna tetap langsung memiliki BRS & DDA saat pertama kali membuka aplikasi.
- Add-on eksternal baru cukup menyalin struktur folder `bps_brs/` atau `bps_dda/`, menyesuaikan file JSON dan template `.designcraft`, lalu mengemasnya sebagai `.pgsaddon`.

### 5.2 Empat Blok Schema Tambahan pada `profile.json` / `addon.json`

Saat ini `PubgenProfile` (`crates/pubgen-core/src/profiles.rs`) baru memuat `geometry`, `structure`, `nomenclature`, `sheet_routing`, `table_styling`, dan `typography`. Untuk menghilangkan branching hardcoded (`if profile == "bps_brs" | "bps_dda"`), schema diperluas dengan 4 blok deklaratif berikut:

1. **`header_footer`:**
   - `style` (`hf-brs`, `hf-dda`, atau custom), `sided` (single/double-sided)
   - Template teks `header_single`, `header_left`, `header_right`, `footer_single`, `footer_left`, `footer_right` (placeholder `{section}`, `{page}`, `{title}`, `{nopub}`)
   - Tipografi (family, style, size, color), `header_rule` / `footer_rule`, `top_accent_bar`, offset, dan posisi folio (mis. folio di luar margin dalam untuk BRS)
2. **`page_numbering`:**
   - Aturan seksi *front matter* (mis. `lowerRoman`, mulai `1`)
   - Aturan seksi isi (mis. `arabic`, mulai `1`)
   - Format `section_marker` (mis. `BAB {num} {title_id} / {title_en}`)
   - Flag pengecualian sampul belakang dari penomoran akhir (`exclude_back_cover`)
3. **`paragraph_layout`:**
   - Mode kolom narasi (1 kolom BRS vs 2 kolom dwibahasa DDA `RXX`)
   - Style heading & isi (`family`, `size`, `style`, `space_before`, `space_after`, `align`)
   - Flag kemampuan engine untuk layout khusus (mis. overflow dua kolom sinkron ID+EN, penempatan foto *tight wrap*, dan penjangkaran tanda tangan) — logika geometris rumit tetap hidup di engine Rust dan dipanggil secara deklaratif lewat flag
4. **`slots`:**
   - Daftar slot wajib/opsional beserta anggaran karakter maksimum (mis. `cover_headline: 60`, `cover_agency: 80`) untuk menggantikan logika hardcoded di `workspace/panels.rs`

### 5.3 Pemetaan Branching Hardcoded Saat Ini

Area non-test utama di `crates/ui-egui/src/panels/pubgen/` yang masih memeriksa `"bps_brs"` / `"bps_dda"`:

| File | Jumlah titik | Area |
|---|---|---|
| `workspace/panels.rs` | 37 | Deteksi slot, anggaran karakter, label default |
| `workspace/ingest.rs` | 6 | Hidrasi kartu saat impor manifest |
| `workspace/home.rs` | 6 | Default profil & sinkronisasi beranda |
| `excel/panel.rs` / `excel/sheets.rs` | 4 / 2 | Routing & default panel Excel |
| `tables/mod.rs` | 3 | Ukuran font & footer tabel BRS vs DDA |
| `state.rs` / `workbook.rs` | 3 / 3 | Nilai awal state & seed workbook |
| `pages/generate.rs` | 2 | Dispatch mode narasi BRS vs DDA & header/footer akhir |
| `toc/engine.rs` / `translate_stage.rs` | 2 / 2 | Format TOC & aturan terjemahan |
| `covers/brs_and_ai.rs` / `compile/mod.rs` | 1 / 1 | Default sampul & kompilasi |

### 5.4 Rencana Migrasi Bertahap (Tanpa *Big-Bang Rewrite*)

1. **Langkah 1 — `slots`:** Pindahkan aturan deteksi slot & budget karakter dari `workspace/panels.rs` ke blok `slots` di profil/add-on.
2. **Langkah 2 — `header_footer` & `page_numbering`:** Pindahkan konfigurasi `hf-brs`/`hf-dda` dan aturan seksi Romawi/Arab dari `pages/generate.rs` dan `header_footer.rs`.
3. **Langkah 3 — `paragraph_layout` & `table_styling`:** Pindahkan parameter kolom, font, dan footer tabel dari `tables/mod.rs` dan `pages/narrative.rs`.
4. **Langkah 4 — `cover` & `toc` defaults:** Pindahkan preset sampul dan tata letak daftar isi bawaan ke masing-masing folder default add-on `assets/addons/bps_brs/` dan `assets/addons/bps_dda/`.

Setiap langkah wajib menjaga seluruh unit test BRS dan DDA yang ada tetap hijau sebelum lanjut ke langkah berikutnya.

---

## 6. Risiko & Mitigasi

- **Path traversal / Zip Slip saat install `.pgsaddon`:** wajib memvalidasi setiap path entry (relatif, tanpa `..`, tanpa drive prefix) sebelum ekstraksi.
- **Konflik ID add-on / profil:** gunakan namespace atau tolak instalasi ID yang menimpa profil bawaan (`bps_dda`, `bps_brs`, `corporate_annual`, `academic_monograph`).
- **Kebocoran kredensial di `ai_providers.json`:** validasi skema agar menolak field sensitif (seperti `api_key`, `token`, `secret`, `password`) di dalam manifest add-on.
- **Kompatibilitas versi:** periksa `min_pgs_version` terhadap versi aplikasi saat mengaktifkan add-on.
