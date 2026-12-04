# Handoff Developer Aplikasi Desktop — Integrasi Konfigurasi `9router`

Dokumen ini berisi informasi teknis yang dibutuhkan developer aplikasi desktop (`Simentor.Desktop`) untuk mengambil konfigurasi bersama **`9router`** (`proxy_url` dan `api_key`) dengan batas maksimal **2 instalasi desktop aktif per pengguna** dan enkripsi lokal di PC user.

---

## 1. Konfigurasi Proyek (`appsettings.json`)

Siapkan file `appsettings.json` di direktori aplikasi (mengikuti [desktop/Simentor.Desktop/appsettings.example.json](../desktop/Simentor.Desktop/appsettings.example.json)):

```json
{
  "SupabaseUrl": "https://gwkowacuvtnaapzkqcnf.supabase.co",
  "PublishableKey": "<VITE_SUPABASE_ANON_KEY>"
}
```

- **`SupabaseUrl`**: Wajib `https://`.
- **`PublishableKey`**: Gunakan Anon / Publishable key proyek Supabase (**jangan** pernah menyertakan `service_role` key di aplikasi desktop).

---

## 2. Kontrak API & Alur Autentikasi

Semua pemanggilan Edge Function wajib menyertakan header berikut:
- `apikey: <PublishableKey>`
- `Authorization: Bearer <access_token>` (diperoleh dari Supabase Auth `/auth/v1/token?grant_type=password` atau `refresh_token`).

Syarat akun pengguna:
- Email domain `@bps.go.id` yang sudah terverifikasi (`email_confirmed_at` tidak kosong).
- Terhubung dengan profil pada tabel `public.users`.

### A. Registrasi / Cek Slot Instalasi (`device-enroll`)

- **Endpoint**: `POST {SupabaseUrl}/functions/v1/device-enroll`
- **Request Body**:
  ```json
  {
    "action": "register",
    "device_label": "NAMA-PC",
    "device_fingerprint": "<hash-unik-instalasi>",
    "app_version": "1.0.0"
  }
  ```
- **Aturan penting**:
  - Tidak perlu mengirim `public_key` atau `libsodium`.
  - Jangan menyertakan field `private_key`, `secret_key`, `credential`, `plaintext`, atau `api_key` (server akan menolak dengan `400`).
  - `device_fingerprint` harus **persisten per instalasi** (misalnya `SHA256(MachineGuid + InstallUUID)` yang disimpan terenkripsi lokal) agar login ulang pada instalasi yang sama memakai ulang slot aktif (`reused: true`) dan tidak memakan slot baru.
  - Maksimal **2 instalasi aktif** per pengguna. Upaya registrasi instalasi ke-3 akan ditolak dengan HTTP `409`.
  - Untuk melepas slot dari sisi aplikasi desktop:
    ```json
    {
      "action": "unregister",
      "device_id": "<device_id-uuid>"
    }
    ```

### B. Mengambil Konfigurasi `9router` (`service-credentials`)

- **Endpoint**: `POST {SupabaseUrl}/functions/v1/service-credentials`
- **Request Body**:
  ```json
  {
    "action": "fetch_mine",
    "device_id": "<device_id-dari-device-enroll>"
  }
  ```
- **Response (`200 OK`)**:
  ```json
  {
    "success": true,
    "config": {
      "proxy_url": "https://...",
      "api_key": "...",
      "key_version": 1,
      "updated_at": "2026-12-04T00:00:00.000Z"
    }
  }
  ```
- **Error umum**:
  - `403`: `device_id` sudah dicabut (`admin_revoke` / `unregister`) atau akun belum memenuhi syarat `@bps.go.id`.
  - `404`: Konfigurasi `9router` belum diisi oleh `super-admin` di halaman web `/admin/desktop-credentials`.

---

## 3. Keamanan Lokal & Build (Pendekatan A)

- **Enkripsi lokal**: Simpan `device_fingerprint`, token sesi, dan `{ proxy_url, api_key }` menggunakan **Windows DPAPI (`DataProtectionScope.CurrentUser`) + `optionalEntropy` khusus aplikasi** (lihat [AppDpapi.cs](../desktop/Simentor.Desktop/AppDpapi.cs)), sehingga file cache hanya dapat didekripsi oleh aplikasi ini pada akun Windows tersebut.
- **Distribusi binary**: Untuk rilis produksi ke user, compile/publish aplikasi `.NET 8` menggunakan **NativeAOT** (atau *obfuscation*) agar nilai `optionalEntropy` di dalam binary tidak mudah dibaca lewat IL decompiler.
- **Referensi implementasi**: Contoh kode client yang sudah disesuaikan tersedia di [desktop/Simentor.Desktop](../desktop/Simentor.Desktop):
  - [AppDpapi.cs](../desktop/Simentor.Desktop/AppDpapi.cs)
  - [InstallationStore.cs](../desktop/Simentor.Desktop/InstallationStore.cs)
  - [ProtectedSessionStore.cs](../desktop/Simentor.Desktop/ProtectedSessionStore.cs)
  - [RouterConfigCache.cs](../desktop/Simentor.Desktop/RouterConfigCache.cs)
  - [ServiceCredentialClient.cs](../desktop/Simentor.Desktop/ServiceCredentialClient.cs)


  ### Generate Cover Image
  
  ```
  curl -X POST https://ai.simentor.id/v1/images/generations \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-c61e69f1e519b2bc-ioi2ds-1e203b5c" \
  -d '{"model":"cf/@cf/black-forest-labs/flux-1-schnell","prompt":"A cute cat wearing a hat","n":1,"size":"auto","quality":"auto","background":"auto","image_detail":"high","output_format":"png","watermark":true,"prompt_extend":true}'
  ```
