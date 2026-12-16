<script lang="ts">
	import Button from "../../lib/demo/ui/Button.svelte";
	import Icon from "../../lib/demo/ui/Icon.svelte";
</script>

<svelte:head>
	<title>Situs Publik · Edutren</title>
</svelte:head>

<section class="border-b border-slate-200 bg-white">
	<div class="mx-auto max-w-6xl px-4 py-12 sm:py-16">
		<p class="text-sm font-semibold text-teal-800">Layanan Publik Terpadu</p>
		<h1 class="mt-2 max-w-2xl text-3xl font-semibold tracking-tight text-slate-900 sm:text-4xl">
			Portal Informasi &amp; Akses Lembaga Pendidikan
		</h1>
		<p class="mt-3 max-w-2xl text-sm leading-relaxed text-slate-600">
			Akses resmi untuk pengurus yayasan, pengajar, peserta didik, orang tua/wali, serta aktivasi akun baru menggunakan undangan lembaga.
		</p>
		<div class="mt-6 flex flex-wrap gap-3">
			<Button variant="primary" icon="log-in" href="/login">Masuk ke sistem</Button>
			<Button icon="key" href="/activate">Aktivasi akun undangan</Button>
		</div>
	</div>
</section>

<section class="mx-auto max-w-6xl px-4 py-10">
	<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
		<a href="/login" class="group flex flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
			<span class="grid size-10 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="log-in" size={20} /></span>
			<h2 class="mt-3 font-semibold text-slate-900 group-hover:text-teal-800">Masuk ke Sistem</h2>
			<p class="mt-1 flex-1 text-sm text-slate-600">Buka panel admin, ruang pengajar, portal peserta didik, dan portal wali dalam satu akun.</p>
			<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Masuk sekarang <Icon name="arrow-right" size={14} /></span>
		</a>
		<a href="/activate" class="group flex flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
			<span class="grid size-10 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="key" size={20} /></span>
			<h2 class="mt-3 font-semibold text-slate-900 group-hover:text-teal-800">Aktivasi Akun</h2>
			<p class="mt-1 flex-1 text-sm text-slate-600">Aktifkan akun baru dengan token undangan resmi yang diberikan administrator lembaga.</p>
			<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Aktivasi akun <Icon name="arrow-right" size={14} /></span>
		</a>
		<a href="/setup" class="group flex flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
			<span class="grid size-10 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="settings" size={20} /></span>
			<h2 class="mt-3 font-semibold text-slate-900 group-hover:text-teal-800">Penyiapan Awal</h2>
			<p class="mt-1 flex-1 text-sm text-slate-600">Khusus instalasi baru untuk membuat akun admin global pertama.</p>
			<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Buka penyiapan <Icon name="arrow-right" size={14} /></span>
		</a>
	</div>
</section>
