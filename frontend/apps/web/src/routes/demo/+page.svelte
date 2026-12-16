<script lang="ts">
	import { db } from "../../lib/demo/data/db.svelte";
	import { SCHEMA } from "../../lib/demo/data/schema";
	import { MODULES } from "../../lib/demo/modules/registry";
	import Icon from "../../lib/demo/ui/Icon.svelte";

	const student = $derived(db.get("mod_students", db.persona.studentId));
	const teacher = $derived(db.get("mod_employees", db.persona.teacherEmployeeId));
	const guardian = $derived(db.get("core_persons", db.persona.guardianPersonId));
	const viewCount = MODULES.reduce((n, m) => n + m.views.length, 0);

	const personas = $derived([
		{ href: "/demo/admin", icon: "settings", title: "Panel admin", who: "Siti Rahmawati, S.Pd. — Admin Lembaga", text: "Ruang kerja, pengguna & peran, katalog 34 modul, domain, server, audit, dan semua layar modul. Ganti peran (Bendahara, SDM, Kepala Sekolah, Guru BK, Humas, Kasir) dari panel demo." },
		{ href: "/demo/teacher", icon: "school", title: "Ruang guru", who: `${String(teacher?.full_name ?? "Guru")} — Matematika, wali kelas X-1`, text: "Jadwal, presensi kelas, buku nilai, LMS, CBT & pengawasan, modul ajar AI, rapor wali kelas, cuti, klaim, slip gaji." },
		{ href: "/demo/student", icon: "graduation", title: "Portal siswa", who: `${String(student?.full_name ?? "Siswa")} — X-1`, text: "Jadwal, kelas daring & tugas, ruang ujian, nilai & rapor, presensi, perpustakaan, dompet, e-vote, BK, asrama." },
		{ href: "/demo/guardian", icon: "users", title: "Portal wali", who: `${String(guardian?.full_name ?? "Wali")} — 2 anak`, text: "Tagihan & pembayaran, dompet anak & mandat auto-debit, kehadiran, nilai & rapor, izin, BK, kesiswaan, asrama." },
		{ href: "/demo/public", icon: "globe", title: "Halaman publik", who: "Pengunjung & calon peserta didik", text: "Website sekolah, berita, PPDB daring, verifikasi dokumen bertanda tangan, repositori, jurnal, lowongan BKK." },
	]);
</script>

<svelte:head><title>Postren — UI demo</title></svelte:head>

<div class="mx-auto max-w-6xl px-4 py-10 sm:py-14">
	<p class="text-sm font-semibold text-teal-800">Postren · UI lengkap (data contoh)</p>
	<h1 class="mt-2 text-3xl font-semibold tracking-tight text-slate-900">Pilih sudut pandang</h1>
	<p class="mt-3 max-w-3xl text-sm text-slate-600">
		Seluruh layar berjalan di peramban dengan data contoh fiktif, tanpa panggilan ke server. Nama kolom dan status mengikuti database Postren
		sehingga layar ini bisa dihubungkan ke API tanpa mengubah tampilan. Gunakan tombol <strong>Demo</strong> di pojok kanan bawah untuk mengganti peran,
		jenis lembaga, dan memaksa kondisi (memuat, kosong, galat, tanpa izin, luring, modul nonaktif).
	</p>
	<dl class="mt-6 grid max-w-2xl grid-cols-3 gap-3 text-center">
		<div class="rounded-lg border border-slate-200 bg-white p-3"><dt class="text-xs text-slate-500">Modul</dt><dd class="text-xl font-semibold">{MODULES.length}</dd></div>
		<div class="rounded-lg border border-slate-200 bg-white p-3"><dt class="text-xs text-slate-500">Layar modul</dt><dd class="text-xl font-semibold">{viewCount}</dd></div>
		<div class="rounded-lg border border-slate-200 bg-white p-3"><dt class="text-xs text-slate-500">Tabel data</dt><dd class="text-xl font-semibold">{Object.keys(SCHEMA).length}</dd></div>
	</dl>

	<ul class="mt-8 grid gap-4 md:grid-cols-2 lg:grid-cols-3">
		{#each personas as p (p.href)}
			<li>
				<a href={p.href} class="group flex h-full flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
					<span class="grid size-11 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name={p.icon} size={22} /></span>
					<h2 class="mt-4 text-lg font-semibold text-slate-900 group-hover:text-teal-800">{p.title}</h2>
					<p class="text-sm font-medium text-slate-700">{p.who}</p>
					<p class="mt-2 flex-1 text-sm text-slate-600">{p.text}</p>
					<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Masuk sebagai ini <Icon name="arrow-right" size={15} /></span>
				</a>
			</li>
		{/each}
		<li>
			<div class="flex h-full flex-col rounded-xl border border-dashed border-slate-300 bg-white p-5">
				<span class="grid size-11 place-items-center rounded-lg bg-slate-100 text-slate-700"><Icon name="layers" size={22} /></span>
				<h2 class="mt-4 text-lg font-semibold text-slate-900">Alur akun & kondisi</h2>
				<ul class="mt-2 flex-1 space-y-1.5 text-sm">
					<li><a class="text-teal-800 hover:underline" href="/demo/login">Masuk (sandi salah, terkunci, sesi habis)</a></li>
					<li><a class="text-teal-800 hover:underline" href="/demo/activate">Aktivasi akun undangan</a></li>
					<li><a class="text-teal-800 hover:underline" href="/demo/setup">Setup instans & ruang kerja</a></li>
					<li><a class="text-teal-800 hover:underline" href="/demo/states">Galeri semua kondisi & komponen</a></li>
				</ul>
			</div>
		</li>
	</ul>
</div>
