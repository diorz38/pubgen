# Rencana Implementasi Add-ons Market (`.pgsaddon`)

Tanggal: 2026-12-12  
Branch referensi: `pgs-dev` (`v0.22.0-pgs.0.10.0`)  
Dokumen terkait: [2026-12-12-pgs-addons-architecture.md](./2026-12-12-pgs-addons-architecture.md)  
Status: **Rancangan / Draft**

---

## 1. Tujuan

Mengaktifkan tab **Market** pada halaman **Add-ons & Market** (`OrchestratorView::Addons`) agar pengguna dapat mencari, memasang, dan memperbarui paket `.pgsaddon` satu klik langsung dari dalam aplikasi — **tanpa backend, tanpa database, dan tanpa mengorbankan keamanan maupun kompatibilitas Microsoft Store (MSIX)**.

---

## 2. Arsitektur: Static Registry berbasis GitHub (Zero-Ops)

```text
GitHub Pages / Repo `pgs-addons`
├── registry.json                      # Katalog statis seluruh add-on
└── GitHub Releases                    # Hosting aset `.pgsaddon` (CDN gratis, immutable)
          │
          ▼  (HTTPS GET, background thread)
PubGen Studio (`config_dir/Addons/`)
├── registry_cache.json                # Cache offline katalog terakhir
└── <id>/                              # Add-on terpasang (reuse `install_addon_zip`)
```

**Keunggulan pendekatan ini:**
- **Biaya operasional nol** (tidak perlu server, API, atau database).
- **Review transparan** lewat Pull Request biasa.
- **Reuse ±90% kode yang sudah ada** di `crates/pubgen-core/src/addons.rs` dan `crates/ui-egui/src/panels/pubgen/addons.rs`.
- **Aman untuk Microsoft Store (MSIX)** dan mode **portable** karena paket murni data (tanpa kode executable).

---

## 3. Schema `registry.json`

```json
{
  "schema_version": 1,
  "updated_at": "2026-12-12",
  "addons": [
    {
      "id": "lppd-jabar",
      "name": "Template LPPD Jawa Barat",
      "version": "1.0.0",
      "min_pgs_version": "0.10.0",
      "author": "BPS Jabar",
      "description": "Profil, template sampul, peta GeoJSON, tema warna, dan glosarium LPPD.",
      "provides": ["Profile", "Covers", "Maps", "Themes", "Glossary"],
      "download_url": "https://github.com/<owner>/pgs-addons/releases/download/lppd-jabar-v1.0.0/lppd-jabar.pgsaddon",
      "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
      "size_bytes": 1245678
    }
  ]
}
```

### Aturan Validasi Registry
- `schema_version` wajib `1`.
- `id` wajib lolos `validate_addon_id(id, false)` (tidak boleh menimpa ID bawaan `bps_brs`, `bps_dda`, `corporate_annual`, `academic_monograph`).
- `download_url` wajib menggunakan **`https://`**.
- `sha256` wajib string heksadesimal 64 karakter (huruf kecil/besar dinormalisasi).
- `size_bytes` wajib ≤ `MAX_ADDON_TOTAL_BYTES` (`128 MiB`).

---

## 4. Rencana Perubahan Kode (Minimal & Terisolasi)

### 4.1 Core: `crates/pubgen-core/src/addons_market.rs` *(baru)*
- Struct:
  - `MarketRegistry { schema_version: u32, updated_at: String, addons: Vec<MarketAddonEntry> }`
  - `MarketAddonEntry { id, name, version, min_pgs_version, author, description, provides, download_url, sha256, size_bytes }`
  - `MarketStatus { NotInstalled, UpToDate, UpdateAvailable { installed: String, latest: String }, Incompatible { min_pgs: String } }`
- Fungsi murni & dapat diuji unit:
  - `parse_registry_json(bytes: &[u8]) -> Result<MarketRegistry, AddonError>`
  - `compare_status(entry: &MarketAddonEntry, installed: &[InstalledAddon], current_pgs_version: &str) -> MarketStatus`
  - `verify_sha256(path: &Path, expected_hex: &str) -> Result<(), AddonError>`
  - `load_cached_registry(cache_path: &Path) -> Option<MarketRegistry>`
  - `save_cached_registry(cache_path: &Path, registry: &MarketRegistry) -> Result<(), AddonError>`
- Dependensi: **tidak perlu crate baru** bila `sha2` / `ureq` (atau HTTP client yang sudah dipakai `craft-update` / `designcraft-imagegen`) sudah ada di workspace. Cek dulu `Cargo.toml` sebelum menambah dependensi (patuhi `standards/licences.md`).

### 4.2 UI & Background Worker: `crates/ui-egui/src/panels/pubgen/addons.rs`
- Konstanta default URL registry (bisa dioverride via env `PGS_ADDONS_REGISTRY_URL` atau `Prefs` untuk pengujian internal/instansi):
  ```rust
  pub const DEFAULT_MARKET_REGISTRY_URL: &str = "https://diorz38.github.io/pubgen/addons/registry.json";
  ```
- State UI di `egui` temp data (atau `PubgenState`):
  - `loading: bool`, `registry: Option<MarketRegistry>`, `error: Option<String>`
  - `downloading_id: Option<String>`
  - `rx` channel hasil fetch / download dari background thread (agar UI tidak pernah freeze).
- Tab **Market** di `show_addons_page`:
  - Saat pertama kali dibuka, tampilkan `registry_cache.json` jika ada lalu trigger fetch background.
  - Tombol **Refresh Market** + pencarian terintegrasi dengan search box yang sudah ada.
  - Kartu per add-on menampilkan nama, versi, author, ukuran, deskripsi, badge `provides`, dan tombol aksi sesuai `MarketStatus`:
    - `NotInstalled` → **Install**
    - `UpdateAvailable` → **Update (`v1.0.0 → v1.1.0`)**
    - `UpToDate` → label **Installed**
    - `Incompatible` → badge **Requires PGS ≥ `x.y.z`** (tombol nonaktif)
- Alur tombol **Install / Update**:
  1. Download `.pgsaddon` ke file sementara (`tempfile`).
  2. Verifikasi ukuran & `sha256` dengan `verify_sha256`.
  3. Panggil `install_addon_zip(tmp_path, addons_dir)`.
  4. Hapus file sementara, `reload_addons()`, tampilkan status sukses/gagal.

### 4.3 Perintah Terdaftar (Headless-first)
- `pubgen.refreshMarket` — fetch ulang `registry.json` dan perbarui cache.
- `pubgen.installFromMarket` — param `{"id": "..."}` → download, verifikasi SHA-256, dan pasang dari registry.

### 4.4 Registry Awal (MVP)
- Sediakan contoh awal `docs/site/addons/registry.json` (kosong atau 1–2 add-on contoh) sehingga URL default langsung valid saat di-deploy GitHub Pages.

---

## 5. Tahapan Implementasi

### Fase 1 — Core Parser, Validasi & Test
1. Buat `crates/pubgen-core/src/addons_market.rs` (export di `lib.rs`).
2. Tambahkan unit test untuk:
   - parsing `registry.json` valid & penolakan `http://`, ID reserved, dan `sha256` invalid,
   - perbandingan status (`NotInstalled`, `UpToDate`, `UpdateAvailable`, `Incompatible`),
   - verifikasi SHA-256 cocok vs tidak cocok,
   - roundtrip cache lokal.

### Fase 2 — Integrasi Tab Market di UI
1. Tambahkan fetch background + cache offline di `addons.rs`.
2. Tambahkan download + verifikasi SHA-256 + `install_addon_zip` di background thread.
3. Ganti konten placeholder tab **Market** di `show_addons_page`.
4. Daftarkan perintah `pubgen.refreshMarket` dan `pubgen.installFromMarket`.

### Fase 3 — Otomasi Registry (CI, Opsional)
1. Buat repository terpisah `pgs-addons` (atau folder rilis khusus).
2. Tambahkan 1 workflow GitHub Actions yang di setiap PR/release:
   - memvalidasi setiap `.pgsaddon` (struktur ZIP, `addon.json`, tanpa secret),
   - menghitung `sha256` dan `size_bytes`,
   - menghasilkan `registry.json` otomatis dan mempublikasikannya ke GitHub Pages.

---

## 6. Risiko & Mitigasi

| Risiko | Mitigasi |
|---|---|
| Jaringan offline / firewall instansi | Gunakan `registry_cache.json` + tetap tampilkan tombol **Install Local .pgsaddon…** |
| File `.pgsaddon` korup atau dimodifikasi saat transfer | Wajib verifikasi `sha256` sebelum `install_addon_zip` |
| URL berbahaya / downgrade protokol | Hanya izinkan `https://` pada `download_url` |
| Versi add-on tidak cocok dengan versi `pgs.exe` | Cek `min_pgs_version` sebelum mengaktifkan tombol Install |
| Konflik ID dengan add-on bawaan | Reuse `validate_addon_id(id, false)` |

---

## 7. Kriteria Selesai (Fase 1 & 2)

- Tab **Market** menampilkan daftar dari `registry.json` (dan fallback ke cache offline).
- Install dan Update bekerja satu klik di background thread tanpa membekukan UI.
- Unduhan dengan `sha256` tidak cocok ditolak dan tidak menyentuh folder `Addons/`.
- Seluruh unit test `pubgen-core`, `clippy --all-targets -- -D warnings`, `xtask layers`, dan `xtask assets` lulus.
