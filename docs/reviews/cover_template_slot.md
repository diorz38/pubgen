Saat ini memang **belum ada form/dropdown khusus untuk mengedit `item.label`**.

Tapi ada satu trik penting yang sudah didukung oleh engine di [template/mod.rs](file:///f:/GitHub/designcraft-pubgen/crates/engine/src/cmd/template/mod.rs#L263):
```rust
parse_slot_tag(&it.label).or_else(|| parse_slot_tag(&it.name))
```
Engine membaca tag slot dari **`item.label` ATAU `item.name`**.

---

### Cara yang Sudah Bisa Dipakai Sekarang
Saat mendesain sampul di DesignCraft, cukup **rename nama item/frame** di panel **Layers** menjadi salah satu tag slot standar:

- **Slot teks:** `#slot:text:title`, `#slot:text:title#2`, `#slot:text:title_en`, `#slot:text:year`, `#slot:text:volume`, `#slot:text:catalogue`, `#slot:text:code`, `#slot:text:agency`
- **Slot gambar:** `#slot:image:hero`, `#slot:image:landscape`, `#slot:image:logo`

---

### Solusi Agar Tidak Membingungkan ke Depannya
Ada 2 opsi ringan yang sangat cocok:
1. **Dropdown `Template Slot` kecil di UI (di dalam PubGen / panel frame terpilih):** user tinggal memilih frame lalu pilih dari dropdown (`title`, `title#2`, `year`, `hero`, `logo`, dll.) — aplikasi otomatis mengisi `item.label` lewat command engine terdaftar, tanpa rawan typo.
2. **Di `pgs-addon-maker` (untuk komunitas):** tool membaca isi file `.designcraft`, menampilkan daftar text/image frame yang ada, lalu user cukup memetakan mana frame judul/tahun/hero/logo sebelum dikemas menjadi `.pgsaddon`.

Kalau Anda mau, saya bisa buatkan **dropdown `Template Slot` kecil** itu sekarang di `pgs-dev`!