# Panduan Pengelolaan Versi & Branch (PubGen Studio)

Dokumen ini menjelaskan alur kerja pengembangan, pengarsipan versi, dan rilis untuk **PubGen Studio (PGS)** agar riwayat versi tetap rapi tanpa harus membuat rilis publik setiap kali ada perubahan baru.

---

## 1. Struktur Branch

| Branch | Peran | Aturan |
|---|---|---|
| `main` | Cermin `upstream/main` (DesignCraft) | Jangan dipakai untuk dev fitur PGS. Hanya di-sync dari `upstream/main`. |
| `pgs-dev` | **Branch pengembangan aktif PGS** | Semua commit harian, fitur, refactor, dan merge cabang fitur masuk ke sini. |
| `pgs-0.9.X`, `pubgen-0.8.X`, dll. | Arsip / maintenance lini lama | Hanya dipakai bila perlu *hotfix* ke versi lama. |
| `feat/*` *(opsional)* | Branch fitur sementara | Dibuat untuk eksperimen besar; setelah selesai, merge ke `pgs-dev` lalu hapus. |

> **Prinsip utama:** jangan membuat branch baru untuk setiap patch/minor (seperti `pgs-0.9.9`). Gunakan **Git tag** untuk mengarsipkan titik versi.

---

## 2. Format Versi & Tag

Mengikuti format yang sudah berjalan:

```text
v<versi-upstream>-pgs.<major>.<minor>.<patch>[-<suffix>]
```

- **Arsip internal / checkpoint (tanpa rilis publik):**
  - `v0.22.0-pgs.0.10.1-dev.1`
  - `v0.22.0-pgs.0.10.1-rc.1`
- **Rilis publik (portable zip / Microsoft Store MSIX):**
  - `v0.22.0-pgs.0.10.1` *(tanpa suffix)*

---

## 3. Arsip vs Rilis (Tag ≠ Release)

1. **Arsip Kode (setiap checkpoint penting):**
   ```powershell
   git tag -a v0.22.0-pgs.0.10.1-rc.1 -m "Ringkasan perubahan checkpoint"
   git push origin v0.22.0-pgs.0.10.1-rc.1
   ```
   Tag bersifat *immutable* dan dapat di-checkout atau di-build ulang kapan saja tanpa perlu bump `Cargo.toml` atau menerbitkan rilis.

2. **Arsip Binary Internal (opsional, jika perlu diuji tanpa rilis publik):**
   Buat GitHub Release berstatus **Draft** atau **Pre-release** (tidak menjadi *Latest Release* dan tidak perlu di-upload ke Microsoft Store).

3. **Rilis Publik:**
   Hanya dilakukan ketika fitur sudah cukup matang dan stabil:
   1. Bump versi di `Cargo.toml` workspace.
   2. Commit & buat annotated tag final (mis. `v0.22.0-pgs.0.10.1`).
   3. Build portable x64 zip & MSIX.
   4. Publish GitHub Release & upload ke Microsoft Store.

---

## 4. Versi Add-on (`.pgsaddon`)

Perubahan konten yang tidak mengubah engine Rust — seperti template sampul, template halaman, thumbnail, tema warna, glosarium, atau aturan deklaratif BRS/DDA di `assets/addons/` — dapat dinaikkan versinya langsung di `addon.json` masing-masing tanpa harus menaikkan versi atau merilis ulang `pgs.exe`.

---

## 5. Ringkasan Alur Harian

1. Bekerja & commit harian di **`pgs-dev`**.
2. Saat perlu update dari upstream: sync `upstream/main` → `main` lokal, lalu `git merge main` ke `pgs-dev`.
3. Saat mencapai titik stabil internal: buat **tag arsip** (`-dev.x` / `-rc.x`) dan push tag saja (**tanpa rilis**).
4. Saat siap rilis publik: bump `Cargo.toml` → tag final → build & publish.
