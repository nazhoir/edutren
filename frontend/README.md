# Frontend For Edutren
Containing:
- Website: Svelte-Kit
- Website Documentation: Tanstack static SPA

## UI demo (tanpa server)

`apps/web` memuat UI lengkap semua modul dan persona di rute **`/demo`** dengan data contoh di
memori peramban (tidak memanggil API). Rincian struktur dan cara menghubungkannya ke API nyata:
[`apps/web/src/lib/demo/README.md`](apps/web/src/lib/demo/README.md).

```
bun run dev:web          # buka http://localhost:5173/demo
```

Yayasan contoh punya lima lembaga berdata (SMA, SMP, Pondok, STAI, LKP). Tautan langsung per lembaga/persona:
`/demo/admin?lembaga=pondok`, `/demo/guru?lembaga=stai`, `/demo/siswa?persona=zaki`, `/demo/wali?lembaga=pondok`.
