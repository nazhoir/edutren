<script lang="ts">
import { dateLongId, rupiah } from "../../../lib/shared/core/format";
import { enumLabel } from "../../../lib/shared/core/labels";
import Icon from "../../../lib/shared/ui/Icon.svelte";

const { data } = $props();
const institution = $derived(data.institution);
const name = $derived(institution?.name ?? data.site.workspace_name);
const years = (waves: { academic_year: string | null }[]) =>
	[...new Set(waves.map((wave) => wave.academic_year).filter(Boolean))].join(
		", ",
	);
const query = (code: string) => `?institution=${encodeURIComponent(code)}`;
const STEPS = [
	{
		icon: "user-plus",
		title: "Buat akun pendaftar",
		body: "Isi nama, NIK, email, dan kata sandi. Akun langsung aktif.",
	},
	{
		icon: "clipboard-check",
		title: "Isi formulir",
		body: "Pilih gelombang dan lengkapi data calon peserta didik.",
	},
	{
		icon: "check-circle",
		title: "Bayar dan pantau status",
		body: "Bila ada biaya formulir, kirim bukti bayarnya di halaman status. Masuk kapan saja untuk melihat tahap pendaftaran. Kabar dari panitia juga dikirim lewat email.",
	},
];
</script>

<svelte:head>
	<title>{name ? `Pendaftaran · ${name}` : "Pendaftaran"}</title>
</svelte:head>

<section class="border-b border-slate-200 bg-white">
	<div class="mx-auto max-w-4xl px-4 py-12">
		<p class="text-sm font-semibold text-teal-800">Penerimaan peserta didik baru</p>
		<h1 class="mt-2 text-3xl font-semibold tracking-tight text-slate-900">{name ? `Daftar ke ${name}` : "Pilih lembaga, lalu daftar"}</h1>
		{#if institution && years(institution.waves)}
			<p class="mt-1 text-lg font-medium text-slate-800">Tahun ajaran {years(institution.waves)}</p>
		{/if}
		<p class="mt-3 max-w-2xl text-sm leading-relaxed text-slate-600">
			Pendaftaran dilakukan secara daring. Siapkan NIK calon peserta didik dan alamat email yang aktif.
		</p>
		<div class="mt-6 flex flex-wrap gap-3">
			{#if institution?.waves.length}
				<a href="/admission/register{query(institution.code)}" class="inline-flex min-h-11 items-center gap-1.5 rounded-md bg-teal-700 px-4 py-2 text-sm font-medium text-white hover:bg-teal-800">
					<Icon name="user-plus" size={16} /> Daftar sekarang
				</a>
			{/if}
			<a href="/login?next=%2Fadmission%2Fstatus" class="inline-flex min-h-11 items-center gap-1.5 rounded-md border border-slate-300 px-4 py-2 text-sm font-medium text-slate-800 hover:bg-slate-50">
				<Icon name="log-in" size={16} /> Sudah mendaftar? Masuk
			</a>
		</div>
	</div>
</section>

<section class="mx-auto max-w-4xl px-4 pt-10">
	{#if institution}
		<h2 class="text-lg font-semibold text-slate-900">Gelombang yang dibuka</h2>
		{#if institution.waves.length}
			<ul class="mt-3 divide-y divide-slate-100 rounded-xl border border-slate-200 bg-white">
				{#each institution.waves as wave (wave.id)}
					<li class="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1 p-4 text-sm">
						<div>
							<p class="font-medium text-slate-900">{wave.name}</p>
							<p class="mt-0.5 text-slate-600">
								Jalur {enumLabel(wave.track)}{wave.academic_year ? `, tahun ajaran ${wave.academic_year}` : ""}
							</p>
						</div>
						<div class="text-slate-700 sm:text-right">
							<p>Ditutup {dateLongId(wave.closes_on)}</p>
							<p class="mt-0.5 text-slate-600">
								{wave.form_fee_minor > 0 ? `Biaya formulir ${rupiah(wave.form_fee_minor)}` : "Tanpa biaya formulir"}
							</p>
						</div>
					</li>
				{/each}
			</ul>
		{:else}
			<p class="mt-3 rounded-xl border border-amber-200 bg-amber-50 p-5 text-sm text-amber-900" role="status">
				Belum ada gelombang yang dibuka di {institution.name}. Buka halaman ini lagi saat pendaftaran dimulai.
			</p>
		{/if}
		{#if data.institutions.length > 1}
			<a href="/admission" class="mt-3 inline-flex min-h-11 items-center text-sm font-medium text-teal-800 hover:underline">Lihat lembaga lain</a>
		{/if}
	{:else}
		<h2 class="text-lg font-semibold text-slate-900">Pilih lembaga tujuan</h2>
		<ul class="mt-3 grid gap-3 sm:grid-cols-2">
			{#each data.institutions as one (one.id)}
				<li>
					<a href="/admission{query(one.code)}" class="flex h-full items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white p-4 hover:border-teal-400">
						<span class="min-w-0">
							<span class="block font-medium text-slate-900">{one.name}</span>
							<span class="mt-0.5 block text-sm {one.waves.length ? 'text-teal-800' : 'text-slate-600'}">
								{one.waves.length
									? `Pendaftaran dibuka${years(one.waves) ? `, tahun ajaran ${years(one.waves)}` : ""}`
									: "Belum dibuka"}
							</span>
						</span>
						<Icon name="chevron-right" size={18} class="shrink-0 text-slate-500" />
					</a>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<section class="mx-auto grid max-w-4xl gap-4 px-4 py-10 sm:grid-cols-3">
	{#each STEPS as step, index (step.title)}
		<div class="rounded-xl border border-slate-200 bg-white p-5">
			<span class="grid size-10 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name={step.icon} size={20} /></span>
			<p class="mt-3 text-xs font-medium text-slate-500">Langkah {index + 1}</p>
			<h2 class="font-semibold text-slate-900">{step.title}</h2>
			<p class="mt-1 text-sm text-slate-600">{step.body}</p>
		</div>
	{/each}
</section>
