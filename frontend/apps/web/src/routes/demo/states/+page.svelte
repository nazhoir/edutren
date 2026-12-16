<script lang="ts">
	// Galeri kondisi: semua kondisi halaman, semua status entitas, dan semua komponen UI dalam satu tempat.
	import type { FieldDef, InputKind, Tone } from "../../../lib/demo/core/types";
	import { enumLabel } from "../../../lib/demo/core/labels";
	import { SCHEMA } from "../../../lib/demo/data/schema";
	import { statusField } from "../../../lib/demo/data/workflows";
	import { MODULES, viewForTable } from "../../../lib/demo/modules/registry";
	import { demo } from "../../../lib/demo/state/demo.svelte";
	import { ApiError, SCENARIOS } from "../../../lib/demo/state/query.svelte";
	import Banner from "../../../lib/demo/ui/Banner.svelte";
	import BarChart from "../../../lib/demo/ui/BarChart.svelte";
	import Button from "../../../lib/demo/ui/Button.svelte";
	import Dialog from "../../../lib/demo/ui/Dialog.svelte";
	import DonutChart from "../../../lib/demo/ui/DonutChart.svelte";
	import EmptyState from "../../../lib/demo/ui/EmptyState.svelte";
	import ErrorState from "../../../lib/demo/ui/ErrorState.svelte";
	import FieldInput from "../../../lib/demo/ui/form/FieldInput.svelte";
	import IdCard from "../../../lib/demo/ui/IdCard.svelte";
	import PageHeader from "../../../lib/demo/ui/PageHeader.svelte";
	import Progress from "../../../lib/demo/ui/Progress.svelte";
	import Skeleton from "../../../lib/demo/ui/Skeleton.svelte";
	import Sparkline from "../../../lib/demo/ui/Sparkline.svelte";
	import StatCard from "../../../lib/demo/ui/StatCard.svelte";
	import StatusBadge from "../../../lib/demo/ui/StatusBadge.svelte";

	const PAGES = [
		["Daftar (admin)", "/demo/admin/modules/students/siswa"],
		["Detail (admin)", "/demo/admin/modules/invoicing/tagihan"],
		["Form (admin)", "/demo/admin/modules/employees/pegawai/baru"],
		["Dasbor admin", "/demo/admin"],
		["Buku nilai (guru)", "/demo/teacher/nilai"],
		["Ujian (siswa)", "/demo/student/ujian"],
		["Tagihan (wali)", "/demo/guardian/tagihan"],
		["Berita (publik)", "/demo/public/berita"],
	];
	const statusTables = $derived(
		Object.values(SCHEMA)
			.map((t) => ({ t, field: statusField(t.name) }))
			.filter((x) => x.field)
			.map(({ t, field }) => ({ name: t.name, field: field as string, values: t.columns.find((c) => c.name === field)?.enum ?? [], label: viewForTable(t.name)?.view.label ?? t.name, module: MODULES.find((m) => m.code === t.module)?.label ?? t.module }))
			.sort((a, b) => a.module.localeCompare(b.module)),
	);
	const KINDS: InputKind[] = ["text", "textarea", "number", "decimal", "money", "date", "datetime", "time", "select", "radio", "switch", "person", "entity", "file", "tags", "json", "email", "tel", "url", "password"];
	let values = $state<Record<string, unknown>>({ text: "Teks contoh", money: 75_000_000, select: "A", radio: "L", switch: true, person: "", date: "2026-12-11" });
	let dialog = $state(false);
	const ERRORS = [new ApiError(500, "INTERNAL_ERROR", "Server sedang mengalami gangguan."), new ApiError(403, "PERMISSION_DENIED", "Peran Anda tidak memiliki izin untuk data ini."), new ApiError(404, "NOT_FOUND", "Data tidak ditemukan."), new ApiError(0, "NETWORK_OFFLINE", "Perangkat tidak terhubung ke internet."), new ApiError(403, "MODULE_NOT_ACTIVE", "Modul belum dipasang di ruang kerja."), new ApiError(409, "INVALID_TRANSITION", "Aksi tidak berlaku untuk status saat ini.", { ruleRef: "BR-FIN-01" })];
	const TONES: Tone[] = ["neutral", "info", "success", "warning", "danger", "accent"];

	function fieldOf(kind: InputKind): FieldDef {
		return { name: kind, label: `Jenis ${kind}`, kind, required: kind === "text", options: kind === "select" || kind === "radio" ? [{ value: "A", label: "Pilihan A" }, { value: "L", label: "Laki-laki" }, { value: "P", label: "Perempuan" }] : undefined, ref: kind === "person" ? "mod_students" : kind === "entity" ? "edu_study_groups" : undefined, hint: kind === "money" ? "Diketik rupiah, disimpan sen." : undefined, span: kind === "textarea" || kind === "json" ? 2 : 1 };
	}
</script>

<svelte:head><title>Galeri kondisi · Postren (demo)</title></svelte:head>

<div class="mx-auto max-w-6xl px-4 py-8">
	<PageHeader title="Galeri kondisi & komponen" description="Satu halaman untuk meninjau semua kondisi halaman, semua status entitas, dan komponen standar." crumbs={[{ label: "Demo", href: "/demo" }, { label: "Galeri kondisi" }]} />

	<section class="mb-8">
		<h2 class="mb-2 text-lg font-semibold">1. Kondisi halaman</h2>
		<p class="mb-3 text-sm text-slate-600">Setiap halaman mendukung parameter <code>?kondisi=</code>. Klik sel untuk membuka halaman pada kondisi tersebut.</p>
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[900px] text-sm">
				<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Halaman</th>{#each SCENARIOS as s}<th class="px-2 py-2" title={s.description}>{s.label}</th>{/each}</tr></thead>
				<tbody>{#each PAGES as [label, href]}<tr class="border-t border-slate-100"><th scope="row" class="px-3 py-2 text-left font-medium">{label}</th>{#each SCENARIOS as s}<td class="px-2 py-2"><a class="text-teal-800 hover:underline" href={s.value === "normal" ? href : `${href}?kondisi=${s.value}`}>buka</a></td>{/each}</tr>{/each}</tbody>
			</table>
		</div>
		<p class="mt-2 text-xs text-slate-500">Kondisi lain yang muncul alami: validasi form, tombol nonaktif beralasan, hasil massal sebagian gagal, impor dengan galat, sesi habis (<a class="text-teal-800" href="/demo/login?sesi=habis">masuk</a>), token kedaluwarsa (<a class="text-teal-800" href="/demo/activate?token=kedaluwarsa">aktivasi</a>), aturan ruang kerja (<a class="text-teal-800" href="/demo/setup?ada=yayasan">setup</a>).</p>
	</section>

	<section class="mb-8">
		<h2 class="mb-2 text-lg font-semibold">2. Semua status ({statusTables.length} entitas berstatus)</h2>
		<div class="grid gap-3 md:grid-cols-2">
			{#each statusTables as t (t.name)}
				<div class="rounded-lg border border-slate-200 bg-white p-3">
					<p class="text-sm font-medium">{t.label} <span class="text-xs text-slate-500">· {t.module} · <span class="font-mono">{t.name}.{t.field}</span></span></p>
					<div class="mt-2 flex flex-wrap gap-1.5">{#each t.values as v}<StatusBadge value={v} />{/each}</div>
				</div>
			{/each}
		</div>
	</section>

	<section class="mb-8">
		<h2 class="mb-2 text-lg font-semibold">3. Tombol</h2>
		<div class="flex flex-wrap items-center gap-2 rounded-lg border border-slate-200 bg-white p-4">
			<Button variant="primary" icon="plus">Utama</Button><Button>Sekunder</Button><Button variant="subtle">Halus</Button><Button variant="ghost">Ghost</Button><Button variant="danger" icon="trash">Bahaya</Button><Button size="sm">Kecil</Button><Button loading>Memuat</Button><Button reason="Tagihan lunas tidak dapat diubah.">Nonaktif beralasan</Button><Button icon="printer" label="Cetak" /><Button href="/demo" iconRight="arrow-right">Tautan</Button>
		</div>
	</section>

	<section class="mb-8 grid gap-3 md:grid-cols-2">
		<h2 class="text-lg font-semibold md:col-span-2">4. Pemberitahuan & toast</h2>
		{#each TONES as tone}<Banner {tone} title="Banner {tone}">Pesan contoh dengan nada {tone}.</Banner>{/each}
		<div class="flex flex-wrap gap-2 md:col-span-2">{#each [["success", "Berhasil"], ["info", "Info"], ["warning", "Peringatan"], ["danger", "Gagal"]] as [tone, l]}<Button onclick={() => demo.toast(`Toast ${l}`, tone as Tone, "Detail singkat toast.")}>Toast {l.toLowerCase()}</Button>{/each}<Button onclick={() => (dialog = true)}>Buka dialog</Button></div>
	</section>

	<section class="mb-8">
		<h2 class="mb-2 text-lg font-semibold">5. Kosong, galat, memuat</h2>
		<div class="grid gap-3 md:grid-cols-2">
			<EmptyState compact title="Belum ada data" description="Penggunaan pertama: ajak menambah data."><Button variant="primary" icon="plus">Tambah</Button></EmptyState>
			<EmptyState compact icon="search" title="Tidak ada hasil" description="Filter terlalu sempit."><Button icon="x">Reset filter</Button></EmptyState>
			{#each ERRORS as e (e.code + e.status)}<ErrorState error={e} compact onRetry={() => demo.toast("Mencoba lagi…", "info")} />{/each}
			{#each ["table", "cards", "detail", "form", "list", "stats"] as v}<div><p class="mb-1 text-xs text-slate-500">Skeleton {v}</p><Skeleton variant={v as "table"} rows={3} /></div>{/each}
		</div>
	</section>

	<section class="mb-8">
		<h2 class="mb-2 text-lg font-semibold">6. Semua jenis input</h2>
		<div class="grid gap-4 rounded-lg border border-slate-200 bg-white p-4 sm:grid-cols-2">
			{#each KINDS as kind (kind)}<FieldInput field={fieldOf(kind)} value={values[kind]} onChange={(v) => (values = { ...values, [kind]: v })} idPrefix="g" />{/each}
			<FieldInput field={{ name: "err", label: "Dengan galat", kind: "text", required: true }} value="" error="NIK harus 16 digit angka (INVALID_NIK)." onChange={() => {}} idPrefix="g" />
			<FieldInput field={{ name: "ro", label: "Hanya baca", kind: "text", required: false, readonly: true, hint: "NIK tidak dapat diubah di sini." }} value="3273011504880003" onChange={() => {}} idPrefix="g" />
		</div>
	</section>

	<section class="mb-8">
		<h2 class="mb-2 text-lg font-semibold">7. Data & visual</h2>
		<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
			<StatCard label="Kartu statistik" value="1.248" icon="users" tone="accent" trend={{ value: "3,1%", up: true }} />
			<StatCard label="Dengan tautan" value="Rp 12,5 jt" icon="receipt" tone="warning" href="/demo/admin" hint="klik" />
			<div class="rounded-lg border border-slate-200 bg-white p-4"><Progress value={68} label="Progres" showValue /></div>
			<div class="rounded-lg border border-slate-200 bg-white p-4"><Sparkline values={[3, 5, 4, 8, 6, 9, 7, 11]} label="Tren" /></div>
		</div>
		<div class="mt-3 grid gap-3 md:grid-cols-2">
			<div class="rounded-lg border border-slate-200 bg-white p-4"><BarChart title="Batang" data={[{ label: "Sen", value: 92 }, { label: "Sel", value: 95 }, { label: "Rab", value: 88 }, { label: "Kam", value: 97 }, { label: "Jum", value: 90 }]} format={(v) => `${v}%`} /></div>
			<div class="rounded-lg border border-slate-200 bg-white p-4"><DonutChart title="Donat" center="120" centerLabel="tagihan" data={[{ label: enumLabel("PAID"), value: 70, color: "#059669" }, { label: enumLabel("PARTIAL"), value: 18, color: "#f59e0b" }, { label: enumLabel("UNPAID"), value: 32, color: "#e11d48" }]} /></div>
		</div>
		<div class="mt-3 flex flex-wrap gap-4"><IdCard name="Kartu aktif" role="Siswa" idNumber="NIS 20260417" /><IdCard name="Kartu dicabut" role="Siswa" idNumber="NIS 20260418" status="REVOKED" /></div>
	</section>
</div>

<Dialog open={dialog} title="Dialog contoh" description="Fokus terkunci di dalam dialog; Esc untuk menutup." onClose={() => (dialog = false)}>
	<p class="text-sm">Isi dialog.</p>
	{#snippet footer()}<Button onclick={() => (dialog = false)}>Tutup</Button><Button variant="primary" onclick={() => { dialog = false; demo.toast("Dikonfirmasi"); }}>Konfirmasi</Button>{/snippet}
</Dialog>
