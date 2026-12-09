<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { type AppCatalogItem, PostrenApiError } from "@postren/api-client";
	import { updateDomainSchema } from "@postren/schemas";
	import { ErrorState, LoadingState } from "@postren/ui";
	import { session } from "#lib";

	const CATEGORY_LABELS: Record<string, string> = {
		finance: "Keuangan",
		operations: "Operasional",
		human_resources: "SDM / GTK",
		governance: "Tata Kelola",
		web_and_learning: "Web & Pembelajaran",
		education: "Akademik & Kesiswaan",
		higher_education: "Perguruan Tinggi",
	};

	let mode = $state<"SINGLE" | "SUBDOMAIN">("SINGLE");
	let domain = $state("");
	let labels = $state<Record<string, string>>({});
	let enabledApps = $state<AppCatalogItem[]>([]);
	let loading = $state(true);
	let saving = $state(false);
	let errorMessage = $state<string | null>(null);
	let notice = $state<string | null>(null);

	const setupMode = $derived(page.url.searchParams.get("setup") === "1");
	const groups = $derived.by(() => {
		const map = new Map<string, AppCatalogItem[]>();
		for (const item of enabledApps) {
			const list = map.get(item.category) ?? [];
			list.push(item);
			map.set(item.category, list);
		}
		return [...map.entries()];
	});

	function suggestedLabel(item: AppCatalogItem) {
		return item.code.replaceAll("_", "-");
	}

	function preview(item: AppCatalogItem) {
		const label = labels[item.code]?.trim();
		if (mode !== "SUBDOMAIN" || !label || !domain.trim()) {
			return domain.trim() || "—";
		}
		return `${label}.${domain.trim()}`;
	}

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		errorMessage = null;
		try {
			const [settings, apps] = await Promise.all([
				session.client.getDomains(),
				session.client.listApps(),
			]);
			enabledApps = apps.filter((item) => item.is_enabled);
			mode = settings.mode;
			domain = settings.hostname;
			labels = Object.fromEntries(
				settings.modules.map((item) => [item.module_code, item.subdomain]),
			);
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError
					? err.message
					: "Gagal memuat pengaturan domain.";
		} finally {
			loading = false;
		}
	}

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMessage = null;
		notice = null;

		const payload = {
			mode,
			domain: domain.trim(),
			modules:
				mode === "SUBDOMAIN"
					? enabledApps
							.filter((item) => labels[item.code]?.trim())
							.map((item) => ({
								module_code: item.code,
								subdomain: labels[item.code].trim(),
							}))
					: undefined,
		};
		const parsed = updateDomainSchema.safeParse(payload);
		if (!parsed.success) {
			errorMessage = parsed.error.issues[0]?.message ?? "Input domain tidak valid.";
			return;
		}
		if (mode === "SUBDOMAIN" && !enabledApps.length) {
			errorMessage = "Aktifkan minimal satu modul sebelum memakai subdomain per modul.";
			return;
		}

		saving = true;
		try {
			await session.client.updateDomains(parsed.data);
			notice =
				mode === "SINGLE"
					? `Domain ${parsed.data.domain} tersimpan.`
					: `Domain dasar ${parsed.data.domain} dan subdomain modul tersimpan.`;
		} catch (err) {
			errorMessage =
				err instanceof PostrenApiError
					? err.message
					: "Gagal menyimpan pengaturan domain.";
		} finally {
			saving = false;
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Domain Aplikasi | Postren</title>
</svelte:head>

<div class="mx-auto max-w-4xl space-y-6">
	<div>
		<h1 class="text-2xl font-bold text-slate-900">Domain Aplikasi</h1>
		<p class="mt-1 text-sm text-slate-600">
			{setupMode
				? "Langkah terakhir. Tentukan alamat yang dipakai untuk membuka Postren."
				: "Atur alamat domain ruang kerja aktif. Bisa diubah kapan saja."}
		</p>
	</div>

	{#if errorMessage}
		<ErrorState title="Domain Belum Tersimpan" message={errorMessage} onRetry={load} />
	{/if}

	{#if notice}
		<div
			class="rounded-lg border border-teal-200 bg-teal-50 px-4 py-3 text-sm font-medium text-teal-900"
		>
			{notice}
		</div>
	{/if}

	{#if loading}
		<LoadingState label="Memuat pengaturan domain..." />
	{:else}
		<form onsubmit={handleSubmit} class="space-y-6">
			<fieldset class="rounded-xl border border-slate-200 bg-white p-5">
				<legend class="px-1 text-sm font-semibold text-slate-900">Pola Domain</legend>
				<div class="mt-3 grid gap-3 sm:grid-cols-2">
					<label
						class="flex cursor-pointer items-start gap-3 rounded-md border p-3 text-sm {mode === 'SINGLE'
							? 'border-teal-700 bg-teal-50'
							: 'border-slate-300 bg-white'}"
					>
						<input type="radio" bind:group={mode} value="SINGLE" class="mt-0.5" />
						<span>
							<span class="block font-semibold text-slate-900">Satu domain</span>
							<span class="mt-1 block text-slate-600">
								Semua modul dibuka dari satu alamat, mis. <code>erp.sekolah.sch.id</code>.
								Paling sederhana: satu DNS record dan satu sertifikat.
							</span>
						</span>
					</label>
					<label
						class="flex cursor-pointer items-start gap-3 rounded-md border p-3 text-sm {mode === 'SUBDOMAIN'
							? 'border-teal-700 bg-teal-50'
							: 'border-slate-300 bg-white'}"
					>
						<input type="radio" bind:group={mode} value="SUBDOMAIN" class="mt-0.5" />
						<span>
							<span class="block font-semibold text-slate-900">Subdomain per modul</span>
							<span class="mt-1 block text-slate-600">
								Tiap modul boleh punya label sendiri, mis.
								<code>akademik.sekolah.sch.id</code>, <code>ppdb.sekolah.sch.id</code>.
							</span>
						</span>
					</label>
				</div>
			</fieldset>

			<fieldset class="rounded-xl border border-slate-200 bg-white p-5">
				<legend class="px-1 text-sm font-semibold text-slate-900">Alamat</legend>
				<label for="domain" class="mt-3 block text-sm font-medium text-slate-800">
					{mode === "SINGLE" ? "Domain aplikasi" : "Domain dasar (tanpa subdomain)"}
				</label>
				<input
					id="domain"
					type="text"
					bind:value={domain}
					required
					placeholder={mode === "SINGLE" ? "erp.sekolah.sch.id" : "sekolah.sch.id"}
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 font-mono text-sm lowercase text-slate-900 focus:border-teal-700"
				/>
				<p class="mt-1 text-xs text-slate-500">
					Tanpa <code>http://</code>, garis miring, atau port. Contoh untuk jaringan lokal:
					<code>erp.local</code> atau <code>localhost</code>.
				</p>

				<div class="mt-4 rounded-md bg-slate-50 p-4 text-sm text-slate-700">
					{#if mode === "SINGLE"}
						<p class="font-semibold text-slate-900">Panduan satu domain</p>
						<ol class="mt-2 list-decimal space-y-1 pl-5">
							<li>
								Buat record DNS <code>A</code> (atau <code>CNAME</code>) untuk
								<code class="whitespace-nowrap">{domain.trim() || "erp.sekolah.sch.id"}</code>
								ke IP server Postren.
							</li>
							<li>Satu sertifikat TLS cukup untuk seluruh modul, terbit otomatis dari reverse proxy.</li>
							<li>
								Arahkan proxy <code>/api/*</code> ke API (port 8095) dan sisanya ke web (port
								3096).
							</li>
						</ol>
					{:else}
						<p class="font-semibold text-slate-900">Panduan subdomain per modul</p>
						<ol class="mt-2 list-decimal space-y-1 pl-5">
							<li>
								Tambahkan record DNS wildcard <code>*.{domain.trim() || "sekolah.sch.id"}</code>
								ke IP server, plus domain dasar itu sendiri.
							</li>
							<li>
								Sertifikat harus mencakup wildcard (Let's Encrypt DNS-01), atau reverse proxy
								menerbitkan sertifikat per subdomain saat pertama diakses (on-demand TLS).
							</li>
							<li>Modul yang labelnya dikosongkan tetap memakai domain dasar.</li>
							<li>
								Sesi login dibagi ke semua subdomain lewat cookie berdomain
								<code>.{domain.trim() || "sekolah.sch.id"}</code>, jadi pengguna cukup masuk
								sekali di domain dasar.
							</li>
						</ol>
					{/if}
				</div>
			</fieldset>

			{#if mode === "SUBDOMAIN"}
				<fieldset class="rounded-xl border border-slate-200 bg-white p-5">
					<legend class="px-1 text-sm font-semibold text-slate-900">Subdomain Modul Aktif</legend>
					<p class="mt-2 text-sm text-slate-600">
						Isi label tanpa titik. Kosongkan bila modul cukup memakai domain dasar.
					</p>
					{#if groups.length === 0}
						<p class="mt-3 rounded-md bg-amber-50 px-3 py-2 text-sm text-amber-900">
							Belum ada modul aktif. Kembali ke katalog untuk mengaktifkan modul.
						</p>
					{:else}
						<div class="mt-4 space-y-5">
							{#each groups as [category, items] (category)}
								<div>
									<h2 class="text-xs font-semibold uppercase tracking-wide text-slate-500">
										{CATEGORY_LABELS[category] ?? category}
									</h2>
									<div class="mt-2 space-y-3">
										{#each items as item (item.code)}
											<div class="grid gap-2 sm:grid-cols-[1fr_14rem] sm:items-center">
												<div>
													<label
														for={`subdomain-${item.code}`}
														class="block text-sm font-medium text-slate-800"
													>
														{item.name}
													</label>
													<p class="text-xs text-slate-500">{preview(item)}</p>
												</div>
												<input
													id={`subdomain-${item.code}`}
													type="text"
													bind:value={labels[item.code]}
													placeholder={suggestedLabel(item)}
													class="min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 font-mono text-sm lowercase text-slate-900 focus:border-teal-700"
												/>
											</div>
										{/each}
									</div>
								</div>
							{/each}
						</div>
					{/if}
				</fieldset>
			{/if}

			<div class="flex flex-wrap items-center gap-3">
				<button
					type="submit"
					disabled={saving}
					class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60"
				>
					{saving ? "Menyimpan..." : "Simpan Domain"}
				</button>
				{#if notice}
					<button
						type="button"
						onclick={() => void goto("/")}
						class="min-h-11 cursor-pointer rounded-md border border-teal-700 px-4 py-2 text-sm font-semibold text-teal-800 hover:bg-teal-50"
					>
						Selesai, buka beranda
					</button>
				{:else}
					<button
						type="button"
						onclick={() => void goto("/apps")}
						class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
					>
						Kembali ke Katalog Modul
					</button>
					{#if setupMode}
						<button
							type="button"
							onclick={() => void goto("/")}
							class="min-h-11 cursor-pointer rounded-md px-4 py-2 text-sm font-medium text-slate-600 hover:bg-slate-100"
						>
							Lewati untuk sekarang
						</button>
					{/if}
				{/if}
			</div>
		</form>
	{/if}
</div>
