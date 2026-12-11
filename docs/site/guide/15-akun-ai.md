## 16. Mendaftar Akun AI: Kunci Groq & Cloudflare

Dua fitur PGS memakai layanan AI daring, dan keduanya memakai kredensial yang Anda buat sendiri di penyedianya (keduanya punya paket gratis):

| Fitur | Layanan | Yang Anda butuhkan | Di mana memasangnya |
|---|---|---|---|
| **Terjemahan AI** (§13) | [Groq](https://console.groq.com) | API key `gsk_…` | Dialog **Translate with AI — setup** |
| **Sampul gaya AI** (§3) | [Cloudflare Workers AI](https://dash.cloudflare.com/sign-up/workers-and-pages) | **Account ID** + API token | Dialog **AI Base Cover Setup** |

Kedua dialog itu masih berbahasa Inggris (labelnya sengaja dikutip apa adanya di bawah), sementara menu dan panel di sekitarnya berbahasa Indonesia. Fitur ini hanya ada pada build daring: aplikasi **PubGen Studio** sudah mengaktifkannya (`pubgen`, `ai-translate-online`, `ai-cover-online`); build DesignCraft biasa tanpa fitur itu menampilkan **`AI Offline`** dan menolak dengan pesan yang menyebut `--features ai-cover-online`.

### 16.1 Groq — API key untuk Terjemahan AI

1. **Daftar akun.** Buka [console.groq.com](https://console.groq.com), buat akun (email atau akun Google), lalu verifikasi emailnya. Paket gratisnya tidak memerlukan kartu kredit.
2. **Buat API key.** Buka halaman [console.groq.com/keys](https://console.groq.com/keys) — tautan yang sama dipakai tombol **Get a free key** di dalam aplikasi — pilih **Create API Key**, beri nama (misalnya `pgs`), lalu **salin nilainya saat itu juga**: kuncinya ditampilkan sekali dan tidak bisa dilihat lagi.
3. **Pasang di PGS.** Di panel PubGen, klik tombol **AI Translator** pada kepala panel, atau lewat menu **Alat Publikasi ▸ Terjemahan AI ▸ Setup…** (padanan **Pengaturan…**). Dialog **Translate with AI — setup** terbuka dengan tab `Setup` dan `Terminology`; pilih tab `Setup`.
4. **Isi penyedianya.** Pilih radio **Online — Groq (free account)**, tempel kunci ke kolom **API key:** (petunjuk isiannya `gsk_…`), lalu tekan **Refresh models**. PGS memanggil `GET https://api.groq.com/openai/v1/models` dan menyembunyikan model yang bukan untuk terjemahan (speech-to-text, text-to-speech, embedding, safety). Pilih **Model:** — bila dibiarkan, bawaannya `llama-3.3-70b-versatile`.
5. **Uji dan simpan.** Tekan **Use AI**. PGS menjalankan satu terjemahan percobaan (`"tes"`). Bila berhasil, kunci, model, dan penyedia tersimpan, dialog menutup, dan tombol panel berubah menjadi **AI Translator ✓**; label kuota `Groq: ~N requests left today` muncul dari header `x-ratelimit-remaining-requests`. Bila gagal, muncul `Setup check failed: … — fix the key or model and try again.`

Catatan penting:

- Kunci dan model disimpan di preferensi aplikasi (`prefs.json` di folder `DesignCraftData` untuk instalasi portabel) **apa adanya, tanpa enkripsi**. Jangan pakai kunci bersama di komputer bersama, dan cabut kunci di konsol Groq bila komputer berpindah tangan.
- Teks katalog yang belum dikenal dikirim ke cloud Groq; unit yang sudah ada di memori terjemahan atau cocok dengan glosarium resmi tidak pernah dikirim.
- Batas paket gratis membuat pekerjaan besar berjalan lebih lambat (jeda dan percobaan ulang setelah `429`), bukan gagal. Kunci tidak pernah ditulis ke dokumen, paket `.pubgen`, memori terjemahan, log, atau pesan kesalahan.

### 16.2 Cloudflare — Account ID & API token untuk Sampul AI Base

1. **Daftar akun.** Buka [dash.cloudflare.com/sign-up/workers-and-pages](https://dash.cloudflare.com/sign-up/workers-and-pages), buat akun, dan verifikasi emailnya. Workers AI memakai paket gratis harian; tidak perlu domain sendiri.
2. **Buat token dan salin Account ID.** Di dasbor, buka halaman **Workers AI** ([tautan langsung](https://dash.cloudflare.com/?to=/:account/ai/workers-ai)) lalu pilih **Use REST API**:
   - tekan **Create a Workers AI API Token**, tinjau izin yang sudah terisi, **Create API Token**, lalu **Copy API Token** dan simpan;
   - pada bagian **Get Account ID**, salin nilai **Account ID** (32 karakter heksadesimal).
   - Bila Anda membuat token sendiri di **My Profile ▸ API Tokens ▸ Create Token** ([tautan](https://dash.cloudflare.com/profile/api-tokens)), izin yang dibutuhkan hanyalah **`Workers AI - Edit`** — di dalam aplikasi izin ini ditulis **`Workers AI · Edit`** pada petunjuk kolom token. Jangan pakai token dengan izin administrator menyeluruh, dan batasi token ke akun Anda sendiri.
3. **Pasang di PGS.** Buka dialog sampul: **Publikasi ▸ Sampul Publikasi** (mode DesignCraft: panel PubGen, bagian **Cover Images**), judul dialognya **Publication Cover Generator**. Pada bagian **Publication Cover (Style, Theme & Overrides)**, pilih salah satu gaya daring seperti **`AI Retro Waves (online)`**, **`AI Geometric Business (online)`**, **`AI Dynamic Waves Spread (online)`**, atau **`AI Vibrant S-Curve Spread (online)`**, lalu tekan tombol **AI Setup…** pada baris itu (petunjuk: *Connect a Cloudflare account (free tier) to generate AI backgrounds*).
4. **Pilih sumber kredensial.** Dialog **AI Base Cover Setup** menawarkan dua pilihan:
   - **Simentor Account (@bps.go.id) — Default** — tanpa akun Cloudflare; PGS menarik konfigurasi 9router milik layanan Simentor setelah Anda masuk dengan akun `@bps.go.id` dan mendaftarkan perangkat. Hanya tersedia di Windows.
   - **Direct Cloudflare (Account ID & API Key)** — pilih ini untuk memakai akun Anda sendiri: isi **Account ID:** dan **API Key / Token:**, lalu tekan **Verify & Use**. PGS melakukan satu pembuatan gambar kecil sebagai uji coba; bila berhasil tombol berubah menjadi **AI Ready ✓**. Bila gagal: `Enter both Cloudflare Account ID and API Key / Token.` atau `…check the account id and the token's Workers AI Edit permission.`
5. **Generate.** Gaya AI memanggil `POST https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/@cf/black-forest-labs/flux-1-schnell` dengan model **`@cf/black-forest-labs/flux-1-schnell`** dan menghasilkan gambar JPEG 1024 × 1024. Kuota gratisnya 10.000 neuron per hari (reset 00:00 UTC); satu gambar ± 96 neuron, sehingga aman untuk sekitar 45 gambar per hari. Bila kuota habis, PGS berhenti dan menampilkan pesan kuota penyedia, bukan mengganti penyedia.

Catatan penting:

- **Account ID** dan token disimpan di preferensi aplikasi seperti kunci Groq — lokal dan tanpa enkripsi; token hanya dikirim ke `api.cloudflare.com`.
- Bila penyaring konten Cloudflare menolak sebuah prompt, PGS mencoba ulang dua kali dengan prompt yang sama; penolakan tetap bisa terjadi pada permintaan yang tidak berbahaya.
- Kegagalan lain yang mungkin terlihat: `Cloudflare rejected the credentials — check Account ID and Token in AI Setup…`, `image generation is not available in this build (compile with the cloudflare feature)`, dan `AI Base needs a credential: pick AI Setup… under Cover Images and verify (own Cloudflare key, or Simentor Managed).`

### 16.3 Ringkasan jalur tercepat

1. Groq: [console.groq.com/keys](https://console.groq.com/keys) → **Create API Key** → salin `gsk_…`.
2. Cloudflare: [Workers AI](https://dash.cloudflare.com/?to=/:account/ai/workers-ai) → **Use REST API** → **Create a Workers AI API Token** → salin token, dan salin **Account ID**.
3. PGS: **AI Translator** → `Online — Groq (free account)` → **Refresh models** → **Use AI**.
4. PGS: **Sampul Publikasi** → gaya `AI … (online)` → **AI Setup…** → `Direct Cloudflare` → **Verify & Use**.
5. Simpan salinan kunci di tempat aman (pengelola kata sandi instansi); bila kunci bocor, cabut di konsol penyedianya dan buat yang baru.

Lihat juga: §13 Terjemahan AI & Memori Terminologi untuk perilaku penyedia dan tahap **Translate Worksheet**, serta §3 Sampul Publikasi untuk gaya sampul dan pilihan tema.
