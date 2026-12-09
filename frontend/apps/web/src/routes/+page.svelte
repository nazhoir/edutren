<script lang="ts">
	import { session } from "#lib";
</script>

<svelte:head>
	<title>Postren — ERP Modular Terpadu Lembaga Pendidikan</title>
</svelte:head>

<div class="mx-auto max-w-5xl px-4 py-12 md:py-20">
	<!-- Hero Section -->
	<section class="text-center">
		<span class="inline-flex items-center gap-1.5 rounded-full bg-teal-50 px-3 py-1.5 text-xs font-semibold tracking-wide text-teal-800">
			<span class="h-1.5 w-1.5 rounded-full bg-teal-600 animate-pulse"></span>
			Sistem Informasi Modular — Rilis Teruji v1.0
		</span>
		
		<h1 class="mt-6 text-4xl font-extrabold tracking-tight text-slate-900 sm:text-5xl md:text-6xl">
			Platform Operasional Sekolah <br />
			<span class="bg-gradient-to-r from-teal-600 to-emerald-600 bg-clip-text text-transparent">
				&amp; Pesantren Terpadu
			</span>
		</h1>
		
		<p class="mx-auto mt-6 max-w-2xl text-lg text-slate-600 leading-relaxed">
			Katalog lengkap 34 modul ERP siap pakai. Aktifkan hanya modul akademik, keuangan, SDM, SPMI, atau LPPM yang benar-benar dibutuhkan oleh yayasan dan lembaga Anda.
		</p>

		<div class="mt-10 flex flex-wrap justify-center gap-4">
			{#if session.authenticated}
				<a
					href="/apps"
					class="inline-flex min-h-11 items-center justify-center rounded-lg bg-teal-700 px-6 py-3 text-sm font-semibold text-white shadow-sm hover:bg-teal-800 hover:-translate-y-0.5 transition-all duration-200"
				>
					Eksplorasi 34 Modul
				</a>
				<a
					href="/onboarding"
					class="inline-flex min-h-11 items-center justify-center rounded-lg border border-slate-200 bg-white px-6 py-3 text-sm font-semibold text-slate-700 shadow-sm hover:bg-slate-50 hover:-translate-y-0.5 transition-all duration-200"
				>
					Buat Ruang Kerja Baru
				</a>
			{:else}
				<a
					href="/login"
					class="inline-flex min-h-11 items-center justify-center rounded-lg bg-teal-700 px-6 py-3 text-sm font-semibold text-white shadow-sm hover:bg-teal-800 hover:-translate-y-0.5 transition-all duration-200"
				>
					Masuk Ke Akun
				</a>
				<a
					href="/activate"
					class="inline-flex min-h-11 items-center justify-center rounded-lg border border-slate-200 bg-white px-6 py-3 text-sm font-semibold text-slate-700 shadow-sm hover:bg-slate-50 hover:-translate-y-0.5 transition-all duration-200"
				>
					Aktivasi Undangan
				</a>
			{/if}
		</div>
	</section>

	<!-- Workspace / Active Context Widget -->
	{#if session.activeContext}
		<section class="mt-16 rounded-2xl border border-slate-100 bg-white p-6 md:p-8 shadow-sm">
			<div class="flex items-center justify-between border-b border-slate-100 pb-4">
				<div class="flex items-center gap-3">
					<div class="flex h-10 w-10 items-center justify-center rounded-lg bg-teal-50 text-teal-800">
						<svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 21V5a2 2 0 00-2-2H7a2 2 0 00-2 2v16m14 0h2m-2 0h-5m-9 0H3m2 0h5M9 7h1m-1 4h1m4-4h1m-1 4h1m-5 10v-5a1 1 0 011-1h2a1 1 0 011 1v5m-4 0h4" />
						</svg>
					</div>
					<div>
						<h3 class="text-sm font-semibold text-slate-500 uppercase tracking-wider">Ruang Kerja Aktif</h3>
						<p class="text-lg font-bold text-slate-900">{session.activeContext.workspace_name}</p>
					</div>
				</div>
				<span class="inline-flex items-center rounded-md bg-teal-50 px-2 py-1 text-xs font-medium text-teal-700 ring-1 ring-inset ring-teal-600/20">
					Sesi Aktif
				</span>
			</div>
			
			<div class="mt-6 grid gap-4 sm:grid-cols-3">
				<div class="rounded-xl bg-slate-50 p-4 border border-slate-100/80">
					<span class="text-xs font-semibold text-slate-500 uppercase tracking-wide block">Peran Anda</span>
					<span class="mt-1 text-base font-bold text-slate-800 block">{session.activeContext.role_code}</span>
				</div>
				<div class="rounded-xl bg-slate-50 p-4 border border-slate-100/80">
					<span class="text-xs font-semibold text-slate-500 uppercase tracking-wide block">Daftar Istilah</span>
					<span class="mt-1 text-base font-bold text-slate-800 block">{session.terms.student} &amp; {session.terms.teacher}</span>
				</div>
				<div class="rounded-xl bg-slate-50 p-4 border border-slate-100/80">
					<span class="text-xs font-semibold text-slate-500 uppercase tracking-wide block">Integrasi Modul</span>
					<span class="mt-1 text-base font-bold text-slate-800 block">{session.enabledModules.length} Modul Aktif</span>
				</div>
			</div>
		</section>
	{/if}

	<!-- Modularity Spotlight Grid -->
	<section class="mt-24 grid gap-8 sm:grid-cols-3">
		<div class="group relative rounded-2xl border border-slate-100 bg-white p-6 shadow-sm hover:shadow-md transition-all duration-200">
			<div class="inline-flex h-10 w-10 items-center justify-center rounded-lg bg-teal-50 text-teal-700 mb-4 group-hover:bg-teal-700 group-hover:text-white transition-all duration-200">
				<svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 6V4m0 2a2 2 0 100 4m0-4a2 2 0 110 4m-6 8a2 2 0 100-4m0 4a2 2 0 110-4m0 4v2m0-6V4m6 6v10m6-2a2 2 0 100-4m0 4a2 2 0 110-4m0 4v2m0-6V4" />
				</svg>
			</div>
			<h4 class="text-base font-bold text-slate-900">Arsitektur Modular</h4>
			<p class="mt-2 text-sm text-slate-600 leading-relaxed">
				Instal, nonaktifkan, atau hapus modul seketika tanpa restart server. Setiap modul terisolasi penuh demi keamanan sistem yang andal.
			</p>
		</div>

		<div class="group relative rounded-2xl border border-slate-100 bg-white p-6 shadow-sm hover:shadow-md transition-all duration-200">
			<div class="inline-flex h-10 w-10 items-center justify-center rounded-lg bg-emerald-50 text-emerald-700 mb-4 group-hover:bg-emerald-700 group-hover:text-white transition-all duration-200">
				<svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z" />
				</svg>
			</div>
			<h4 class="text-base font-bold text-slate-900">Respons Cepat &amp; Ringan</h4>
			<p class="mt-2 text-sm text-slate-600 leading-relaxed">
				SvelteKit modern dengan bundling teroptimasi menghadirkan performa sekelas aplikasi desktop asli, bahkan pada koneksi terbatas.
			</p>
		</div>

		<div class="group relative rounded-2xl border border-slate-100 bg-white p-6 shadow-sm hover:shadow-md transition-all duration-200">
			<div class="inline-flex h-10 w-10 items-center justify-center rounded-lg bg-indigo-50 text-indigo-700 mb-4 group-hover:bg-indigo-700 group-hover:text-white transition-all duration-200">
				<svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z" />
				</svg>
			</div>
			<h4 class="text-base font-bold text-slate-900">Keamanan &amp; Mandiri</h4>
			<p class="mt-2 text-sm text-slate-600 leading-relaxed">
				Seluruh data dan kontrol berada di bawah hosting mandiri Anda. Tanpa ketergantungan internet luar dan tanpa resiko kebocoran data.
			</p>
		</div>
	</section>
</div>
