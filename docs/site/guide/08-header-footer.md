## 9. Header & Footer Setup

**Publikasi ▸ Header & Footer Setup** membuka dialog templat. Header dan footer adalah objek dokumen, jadi milik halaman, bukan kotak teks.

- **Style** — bawaan **Modern Minimal**, **Editorial Book**, dan **Corporate Report**, ditambah templat yang Anda simpan sendiri (bertanda **★**). Arahkan kursor ke baris atau tombol mata untuk pratinjau.
- **Sided** — dua sisi (kiri/kanan bercermin) atau satu sisi.
- **H. Off / F. Off** — jarak header dan footer dari tepi halaman, dalam poin.
- **Scope** — seluruh dokumen, satu seksi (**Sections…**), atau rentang halaman.
- **Teks Header / Footer** — kolom tunggal, kiri, dan kanan. Menerima `{page}`, `{section}`, `{chapter}`, `{filename}`, `{title}`, `{nopub}`, `{runningHeader}`, dan `{tab}`; karakter tab memisahkan dua bagian pada kolom tunggal.
- **Objects** — garis header dan garis footer beserta ketebalannya, serta bilah aksen atas (tinggi dan bleed).
- **Warna** — primary, accent, dark, rule, dan text.
- **Save As New Template…** menyimpan pengaturan saat ini sebagai templat baru; tombol hapus menghapus templat kustom.
- **Apply Header & Footer** menerapkannya ke dokumen; **Remove from Document** menghapusnya.

Publication Compiler dapat menerapkan preset untuk Anda: `"headerFooter": { "preset": "book", "scope": "body" }` (§10). Manifest `pubgen_project.json` adalah kontrak compiler/CLI; proyek sehari-hari di Orchestrator disimpan sebagai paket `.pubgen`.


