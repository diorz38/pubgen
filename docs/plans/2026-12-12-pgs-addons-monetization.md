# Rencana Monetisasi & Pembayaran Add-ons Market (`.pgsaddon`)

Tanggal: 2026-12-12  
Branch referensi: `pgs-dev` (`v0.22.0-pgs.0.10.0`)  
Dokumen terkait:
- [2026-12-12-pgs-addons-architecture.md](./2026-12-12-pgs-addons-architecture.md)
- [2026-12-12-pgs-addons-market.md](./2026-12-12-pgs-addons-market.md)

Status: **Rancangan / Draft**

---

## 1. Tujuan

Menyediakan strategi penjualan paket `.pgsaddon` yang **efisien, biaya operasional minimal, dan mudah dirawat**, baik untuk pasar Indonesia (QRIS / Virtual Account / e-Wallet) maupun global, dengan tetap mematuhi kebijakan **Microsoft Store (MSIX)** serta menjaga kenyamanan pengguna offline/instansi.

---

## 2. Pilihan Pembayaran Paling Efisien

| Target Pasar | Penyedia | Keunggulan Utama |
|---|---|---|
| **Indonesia (MVP cepat, tanpa backend)** | **Mayar** / **Lynk.id** | Langsung mendukung QRIS, VA, e-wallet, halaman checkout siap pakai, dan pengiriman file/link otomatis. |
| **Indonesia (integrasi custom / webhook)** | **Midtrans** / **Xendit** | Standar pembayaran Indonesia untuk QRIS, VA bank, e-wallet, dan webhook otomatis ke endpoint verifikasi. |
| **Global (kartu kredit + pajak)** | **Lemon Squeezy** / **Paddle** | *Merchant of Record (MoR)* — otomatis mengurus pajak/VAT global dan menyediakan API **License Key** bawaan. |

> **Catatan Microsoft Store (MSIX):** untuk transaksi digital langsung di dalam aplikasi MSIX, Microsoft menerapkan aturan *in-app purchase (IAP)*. Pendekatan paling aman untuk MVP adalah melakukan transaksi di **web**, lalu pengguna memasang file `.pgsaddon` secara lokal (atau mengaktifkan kode lisensi). Bila nanti membutuhkan transaksi native di dalam aplikasi Store, gunakan Microsoft Store Add-ons API.

---

## 3. Arsitektur Pengiriman (2 Tahap)

### Tahap 1 — Zero-Backend (Paling Cepat Mulai)

Tidak membutuhkan server, database, atau sistem lisensi.

1. Tambahkan field opsional pada item berbayar di `registry.json`:
   ```json
   {
     "id": "pack-cover-premium-2026",
     "name": "Paket 15 Sampul Premium 2026",
     "version": "1.0.0",
     "access": "paid",
     "price_label": "Rp49.000",
     "buy_url": "https://mayar.id/..."
   }
   ```
2. Di tab **Market**:
   - Item gratis (`access: "free"` atau tanpa field `access`) → tombol **Install**.
   - Item berbayar (`access: "paid"`) → tombol **Buy** (membuka browser ke `buy_url`).
3. Setelah pembayaran selesai di Mayar / Lynk.id / Lemon Squeezy, pembeli mengunduh `.pgsaddon` lalu memasangnya melalui tombol **Install Local .pgsaddon…** yang sudah tersedia di aplikasi.

### Tahap 2 — Auto-Download & Update Berbayar (Saat Volume Naik)

Gunakan stack ringan dan hemat biaya: **Cloudflare Workers + Cloudflare R2** (untuk menyimpan `.pgsaddon` privat) + **KV / D1** (untuk tabel `license_key`).

```text
Checkout (Midtrans / Xendit / Lemon Squeezy)
        │  (webhook pembayaran sukses)
        ▼
Cloudflare Worker  ──▶  terbitkan `license_key` (KV / D1)
        ▲
        │  GET /download?id=... + Header Authorization: Bearer <license_key>
        │  returns Signed URL (berlaku beberapa menit)
PubGen Studio (tab Market)
        │  download → verify SHA-256 → `install_addon_zip()`
```

**Keamanan & penyimpanan kredensial:**
- `license_key` disimpan di **OS keyring** / pengaturan lokal pengguna — **tidak pernah** disimpan di dalam file `.pgsaddon` atau `registry.json`.
- Unduhan tetap wajib menggunakan **`https://`** dan lolos verifikasi **`sha256`** sebelum ekstraksi.

---

## 4. Prinsip Proteksi yang Realistis

Karena paket `.pgsaddon` berisi data (JSON, template `.designcraft`, gambar, GeoJSON):

- **Hindari DRM keras** karena sulit dijaga pada aplikasi portable/offline dan justru mengganggu pengguna resmi di instansi.
- Fokuskan nilai jual pada:
  - **Update berkala** lewat tab Market (pembeli resmi mendapat update satu klik).
  - **Paket bundle** (mis. 15 sampul + peta GeoJSON + tema warna + glosarium).
  - **Jasa kustomisasi** template khusus instansi atau daerah.

---

## 5. Urutan Langkah yang Disarankan

1. **Validasi pasar dulu (Tahap 1):** siapkan 1–2 paket `.pgsaddon` berbayar di Mayar / Lynk.id (atau Lemon Squeezy) dan tampilkan di `registry.json` dengan `access: "paid"` dan `buy_url`.
2. **Otomasi saat penjualan konsisten (Tahap 2):** tambahkan endpoint **Cloudflare Workers + R2** untuk validasi `license_key` dan signed URL download langsung di tab Market.
