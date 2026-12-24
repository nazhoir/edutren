<script lang="ts">
import Icon from "../../../lib/shared/ui/Icon.svelte";

const { data } = $props();
const name = $derived(data.site.workspace_name ?? "lembaga ini");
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
		title: "Pantau status",
		body: "Masuk kapan saja untuk melihat tahap pendaftaran. Kabar dari panitia juga dikirim lewat email.",
	},
];
</script>

<svelte:head>
	<title>Pendaftaran · {name}</title>
</svelte:head>

<section class="border-b border-slate-200 bg-white">
	<div class="mx-auto max-w-4xl px-4 py-12">
		<p class="text-sm font-semibold text-teal-800">Penerimaan peserta didik baru</p>
		<h1 class="mt-2 text-3xl font-semibold tracking-tight text-slate-900">Daftar ke {name}</h1>
		<p class="mt-3 max-w-2xl text-sm leading-relaxed text-slate-600">
			Pendaftaran dilakukan secara daring. Siapkan NIK calon peserta didik dan alamat email yang aktif.
		</p>
		<div class="mt-6 flex flex-wrap gap-3">
			<a href="/admission/register" class="inline-flex items-center gap-1.5 rounded-md bg-teal-700 px-4 py-2 text-sm font-medium text-white hover:bg-teal-800">
				<Icon name="user-plus" size={16} /> Daftar sekarang
			</a>
			<a href="/login?next=%2Fadmission%2Fstatus" class="inline-flex items-center gap-1.5 rounded-md border border-slate-300 px-4 py-2 text-sm font-medium text-slate-800 hover:bg-slate-50">
				<Icon name="log-in" size={16} /> Sudah mendaftar? Masuk
			</a>
		</div>
	</div>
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
