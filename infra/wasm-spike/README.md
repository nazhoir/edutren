# Spike WASM (T-301)

Prototipe satu ekstensi validasi aturan dalam WebAssembly inti, dijalankan Node
tanpa build dan tanpa dependensi. Modul dirakit langsung sebagai byte `.wasm`
oleh `validate.mjs`, tidak mengimpor host apa pun (tidak ada SQL/berkas/jaringan),
dan memorinya dibatasi satu halaman (64 KiB).

```
node infra/wasm-spike/validate.mjs
```

Keluaran yang diharapkan: `{"wasm_bytes":...,"memory_bytes":65536,"imports":0,"cases":7,"status":"PASS"}`.

`validator.wit` adalah kontrak calon untuk Component Model; prototipe inti di
`validate.mjs` hanya membuktikan batas sandbox dan validasi masukan. Embedding
Wasmtime (`fuel`, epoch, `StoreLimits`, WIT) belum dibangun karena spike ini
dijalankan tanpa build dan tanpa host Linux; rincian keputusan dan rencana
pengukuran ada di `docs/1797419000_WP112_SPIKE_WASM_GERBANG_PIHAK_KETIGA.md`.
