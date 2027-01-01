<script lang="ts">
import {
	type AppCatalogItem,
	type DomainBinding,
	EdutrenApiError,
	type ModuleGroup,
} from "@edutren/api-client";
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import {
	customHostnameProblem,
	DOMAIN_STEPS,
	domainPayload,
	patternHosts,
	stepProblem,
} from "../../lib/app/settings/domainFlow";
import { gotoLogin } from "../../lib/app/shell/navigation";
import SetupSteps from "../../lib/app/settings/SetupSteps.svelte";
import { scopeLabel } from "../../lib/app/shell/terms";
import { enumLabel } from "../../lib/shared/core/labels";
import {
	controlClass,
	controlMonoClass,
} from "../../lib/shared/ui/form/control";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";
import { stackTable } from "../../lib/shared/ui/stackTable";

const CATEGORY_LABELS: Record<string, string> = {
	finance: "Keuangan",
	operations: "Operasional",
	human_resources: "SDM / GTK",
	governance: "Tata Kelola",
	web_and_learning: "Web & Pembelajaran",
	education: "Akademik & Kesiswaan",
	higher_education: "Perguruan Tinggi",
};

let step = $state<1 | 2 | 3>(1);
let mode = $state<"SINGLE" | "SUBDOMAIN">("SINGLE");
let domain = $state("");
let labels = $state<Record<string, string>>({});
let groupLabels = $state<Record<string, string>>({});
let enabledApps = $state<AppCatalogItem[]>([]);
let moduleGroups = $state<ModuleGroup[]>([]);
let bindings = $state<DomainBinding[]>([]);
let customHostname = $state("");
let customTarget = $state("WORKSPACE");
let bindingBusy = $state(false);
let bindingNotice = $state<string | null>(null);
let loading = $state(true);
let saving = $state(false);
let errorMessage = $state<string | null>(null);
let notice = $state<string | null>(null);

const installedGroups = $derived(
	moduleGroups.filter((group) => group.installed),
);
const customBindings = $derived(
	bindings.filter((binding) => binding.kind === "CUSTOM"),
);

const setupMode = $derived(page.url.searchParams.get("setup") === "1");
const finishTarget = $derived(setupMode ? "/onboarding/complete" : "/");
const appsHref = $derived(setupMode ? "/apps?setup=1" : "/apps");

const groups = $derived.by(() => {
	const map = new Map<string, AppCatalogItem[]>();
	for (const item of enabledApps) {
		const list = map.get(item.category) ?? [];
		list.push(item);
		map.set(item.category, list);
	}
	return [...map.entries()];
});

const draft = $derived({
	mode,
	domain,
	moduleLabels: labels,
	groupLabels,
	enabledModules: enabledApps.map((item) => ({
		code: item.code,
		name: item.name,
	})),
	installedGroups: installedGroups.map((group) => ({
		code: group.code,
		label: group.label,
	})),
});
const hosts = $derived(patternHosts(draft));

function suggestedLabel(item: AppCatalogItem) {
	return item.code.replaceAll("_", "-");
}

function preview(item: AppCatalogItem) {
	const label = labels[item.code]?.trim();
	if (mode !== "SUBDOMAIN" || !label || !domain.trim()) {
		return domain.trim() || "-";
	}
	return `${label}.${domain.trim()}`;
}

async function load() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	errorMessage = null;
	try {
		const [settings, apps, groups, list] = await Promise.all([
			session.client.getDomains(),
			session.client.listApps(),
			session.client.listModuleGroups(),
			session.client.listDomainBindings(),
		]);
		enabledApps = apps.filter((item) => item.is_enabled);
		moduleGroups = groups;
		bindings = list;
		mode = settings.mode;
		domain = settings.hostname;
		labels = Object.fromEntries(
			settings.modules.map((item) => [item.module_code, item.subdomain]),
		);
		groupLabels = Object.fromEntries(
			(settings.groups ?? []).map((item) => [item.group_code, item.subdomain]),
		);
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memuat pengaturan domain.";
	} finally {
		loading = false;
	}
}

/** Steps may only go back; going forward always goes through the validating button. */
function goToStep(target: 1 | 2 | 3) {
	errorMessage = null;
	if (target >= step) return;
	step = target;
}

function goNext() {
	errorMessage = null;
	const problem = stepProblem(draft, 1);
	if (problem) {
		errorMessage = problem;
		return;
	}
	step = 2;
}

async function savePattern() {
	errorMessage = null;
	notice = null;
	const problem = stepProblem(draft, 2);
	if (problem) {
		errorMessage = problem;
		return;
	}
	saving = true;
	try {
		const payload = domainPayload(draft);
		await session.client.updateDomains(payload);
		notice =
			payload.mode === "SINGLE"
				? `Domain ${payload.domain} tersimpan.`
				: `Domain dasar ${payload.domain} dan ${payload.modules.length + payload.groups.length} label subdomain tersimpan.`;
		step = 3;
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal menyimpan pengaturan domain.";
	} finally {
		saving = false;
	}
}

async function addBinding() {
	errorMessage = null;
	bindingNotice = null;
	const hostname = customHostname.trim().toLowerCase();
	const problem = customHostnameProblem(
		hostname,
		bindings.map((binding) => binding.hostname),
	);
	if (problem) {
		errorMessage = problem;
		return;
	}
	const [targetType, targetCode] = customTarget.split(":");
	bindingBusy = true;
	try {
		await session.client.createDomainBinding({
			target_type: targetType as DomainBinding["target_type"],
			target_code: targetCode || undefined,
			hostname,
		});
		customHostname = "";
		bindings = await session.client.listDomainBindings();
		bindingNotice = `Hostname ${hostname} ditambahkan. Buat record DNS verifikasi, lalu tekan Verifikasi.`;
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError ? err.message : "Gagal menambah hostname.";
	} finally {
		bindingBusy = false;
	}
}

async function verifyBinding(binding: DomainBinding) {
	errorMessage = null;
	bindingNotice = null;
	bindingBusy = true;
	try {
		const updated = await session.client.verifyDomainBinding(binding.id);
		bindings = bindings.map((item) =>
			item.id === updated.id ? updated : item,
		);
		bindingNotice =
			updated.verification_status === "VERIFIED"
				? `Hostname ${updated.hostname} terverifikasi.`
				: `DNS ${updated.hostname} belum cocok. Periksa record TXT/CNAME lalu coba lagi.`;
	} catch (err) {
		errorMessage =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memverifikasi hostname.";
	} finally {
		bindingBusy = false;
	}
}

function targetLabel(binding: DomainBinding) {
	switch (binding.target_type) {
		case "MODULE":
			return `Modul ${binding.target_code}`;
		case "GROUP":
			return `Grup ${binding.target_code}`;
		default:
			return "Ruang kerja";
	}
}

async function handleSubmit(event: SubmitEvent) {
	event.preventDefault();
	await savePattern();
}

async function handleCustomSubmit(event: SubmitEvent) {
	event.preventDefault();
	await addBinding();
}

onMount(() => {
	void load();
});
</script>

<svelte:head>
	<title>Domain Aplikasi | Edutren</title>
</svelte:head>

<div class="space-y-6">
	<PageHeader
		title="Domain aplikasi"
		description={setupMode
			? "Langkah terakhir. Tentukan alamat yang dipakai untuk membuka Edutren."
			: "Alamat ruang kerja aktif disusun bertahap: pola, label, lalu alamat tambahan."}
		icon="globe"
		crumbs={[{ label: "Admin", href: "/" }, { label: "Domain" }]}
	/>

	{#if setupMode}
		<SetupSteps current={4} skipHref="/onboarding/complete" skipLabel="Lewati tahap domain" />
	{/if}

	{#if errorMessage}
		<ErrorState title="Domain Belum Tersimpan" message={errorMessage} onRetry={load} />
	{/if}

	{#if notice}
		<div class="rounded-lg border border-teal-200 bg-teal-50 px-4 py-3 text-sm font-medium text-teal-900">
			{notice}
		</div>
	{/if}

	{#if loading}
		<LoadingState label="Memuat pengaturan domain..." />
	{:else}
		<ol class="grid gap-2 sm:grid-cols-3" aria-label="Langkah pengaturan domain">
			{#each DOMAIN_STEPS as item (item.number)}
				{@const state =
					item.number === step ? "current" : item.number < step ? "done" : "upcoming"}
				<li>
					<button
						type="button"
						onclick={() => goToStep(item.number)}
						disabled={state === "upcoming"}
						title={state === "upcoming" ? "Selesaikan langkah sebelumnya dulu" : undefined}
						aria-current={state === "current" ? "step" : undefined}
						class="flex min-h-16 w-full items-start gap-3 rounded-lg border p-3 text-left {state ===
						'current'
							? 'border-teal-700 bg-teal-50'
							: state === 'done'
								? 'border-slate-300 bg-white hover:bg-slate-50'
								: 'cursor-not-allowed border-slate-200 bg-slate-50'}"
					>
						<span
							class="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full text-xs font-semibold {state ===
							'current'
								? 'bg-teal-700 text-white'
								: state === 'done'
									? 'bg-teal-100 text-teal-900'
									: 'bg-slate-200 text-slate-500'}"
						>
							{state === "done" ? "✓" : item.number}
						</span>
						<span class="min-w-0">
							<span
								class="block text-sm font-semibold {state === 'upcoming'
									? 'text-slate-500'
									: 'text-slate-900'}">{item.label}</span
							>
							<span
								class="mt-0.5 block text-xs {state === 'upcoming'
									? 'text-slate-400'
									: 'text-slate-600'}">{item.hint}</span
							>
						</span>
					</button>
				</li>
			{/each}
		</ol>

		{#if step === 1 || step === 2}
			<form onsubmit={handleSubmit} class="space-y-6">
				{#if step === 1}
					<fieldset class="rounded-xl border border-slate-200 bg-white p-5">
						<legend class="float-left mb-2 w-full text-sm font-semibold text-slate-900">Pola alamat</legend>
						<p class="clear-both mt-2 text-sm text-slate-600">
							Pilih bagaimana modul dibuka. Pola hanya mengatur alamat bawaan platform; hostname
							lain bisa ditambahkan di langkah 3.
						</p>
						<div class="mt-3 grid gap-3 sm:grid-cols-2">
							<label
								class="flex cursor-pointer items-start gap-3 rounded-md border p-3 text-sm {mode ===
								'SINGLE'
									? 'border-teal-700 bg-teal-50'
									: 'border-slate-300 bg-white'}"
							>
								<input type="radio" bind:group={mode} value="SINGLE" class="mt-0.5" />
								<span>
									<span class="block font-semibold text-slate-900">Satu alamat</span>
									<span class="mt-1 block text-slate-600">
										Semua modul dibuka dari satu host, mis. <code>erp.sekolah.sch.id</code>,
										ditambah path modulnya. Paling sederhana: satu record DNS, satu sertifikat.
									</span>
								</span>
							</label>
							<label
								class="flex cursor-pointer items-start gap-3 rounded-md border p-3 text-sm {mode ===
								'SUBDOMAIN'
									? 'border-teal-700 bg-teal-50'
									: 'border-slate-300 bg-white'}"
							>
								<input type="radio" bind:group={mode} value="SUBDOMAIN" class="mt-0.5" />
								<span>
									<span class="block font-semibold text-slate-900">Alamat per modul</span>
									<span class="mt-1 block text-slate-600">
										Domain dasar plus label sendiri, mis. <code>akademik.sekolah.sch.id</code>,
										<code>ppdb.sekolah.sch.id</code>. Butuh wildcard DNS dan sertifikat wildcard.
									</span>
								</span>
							</label>
						</div>

						<label for="domain" class="mt-5 block text-sm font-medium text-slate-800">
							{mode === "SINGLE" ? "Alamat aplikasi" : "Domain dasar (tanpa label)"}
						</label>
						<input
							id="domain"
							type="text"
							bind:value={domain}
							required
							placeholder={mode === "SINGLE" ? "erp.sekolah.sch.id" : "sekolah.sch.id"}
							class={controlMonoClass}
						/>
						<p class="mt-1 text-xs text-slate-500">
							Tanpa <code>http://</code>, garis miring, atau port. Contoh untuk jaringan lokal:
							<code>erp.local</code> atau <code>localhost</code>.
						</p>
						{#if mode === "SUBDOMAIN"}
							<p class="mt-3 rounded-md bg-slate-50 px-3 py-2 text-xs text-slate-600">
								Label tiap modul dan grup diisi di langkah berikutnya. Modul yang labelnya
								kosong tetap memakai domain dasar.
							</p>
						{/if}
					</fieldset>
				{:else}
					<fieldset class="rounded-xl border border-slate-200 bg-white p-5">
						<legend class="float-left mb-2 w-full text-sm font-semibold text-slate-900">Label subdomain</legend>
						{#if mode === "SINGLE"}
							<p class="clear-both mt-2 text-sm text-slate-600">
								Pola satu alamat tidak memakai label. Semua modul dibuka dari
								<code class="font-mono">{domain.trim() || "erp.sekolah.sch.id"}</code> ditambah
								path modulnya, mis. <code>/akademik</code>.
							</p>
						{:else}
							<p class="clear-both mt-2 text-sm text-slate-600">
								Isi label tanpa titik. Kosongkan bila modul/grup cukup memakai domain dasar.
							</p>
							{#if groups.length === 0}
								<p class="mt-3 rounded-md bg-amber-50 px-3 py-2 text-sm text-amber-900">
									Belum ada modul aktif. Kembali ke katalog untuk mengaktifkan modul.
								</p>
							{:else}
								<div class="mt-4 space-y-5">
									{#each groups as [category, items] (category)}
										<div>
											<h3 class="text-xs font-semibold uppercase tracking-wide text-slate-500">
												{CATEGORY_LABELS[category] ?? category}
											</h3>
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
															class={controlMonoClass}
														/>
													</div>
												{/each}
											</div>
										</div>
									{/each}
									{#if installedGroups.length > 0}
										<div>
											<h3 class="text-xs font-semibold uppercase tracking-wide text-slate-500">
												Grup modul
											</h3>
											<p class="mt-1 text-xs text-slate-500">
												Grup terpasang boleh punya alamat sendiri. Prioritas: modul &gt; grup
												&gt; ruang kerja.
											</p>
											<div class="mt-2 space-y-3">
												{#each installedGroups as group (group.code)}
													<div class="grid gap-2 sm:grid-cols-[1fr_14rem] sm:items-center">
														<div>
															<label
																for={`group-${group.code}`}
																class="block text-sm font-medium text-slate-800"
															>
																{group.label}
															</label>
															<p class="text-xs text-slate-500">
																{groupLabels[group.code]?.trim()
																	? `${groupLabels[group.code].trim()}.${domain.trim() || "sekolah.sch.id"}`
																	: "Memakai domain dasar"}
															</p>
														</div>
														<input
															id={`group-${group.code}`}
															type="text"
															bind:value={groupLabels[group.code]}
															placeholder={group.code.replaceAll("_", "-")}
															class={controlMonoClass}
														/>
													</div>
												{/each}
											</div>
										</div>
									{/if}
								</div>
							{/if}
						{/if}

						<div class="mt-5">
							<p class="mb-2 text-sm font-semibold text-slate-900">Rekaman DNS yang perlu dibuat</p>
							<div class="overflow-x-auto rounded-md border border-slate-200">
								<table {@attach stackTable} class="w-full text-sm">
									<thead class="bg-slate-50 text-left text-xs text-slate-600">
										<tr>
											<th class="px-3 py-2">Tipe</th>
											<th class="px-3 py-2">Nama</th>
											<th class="px-3 py-2">Nilai</th>
											<th class="px-3 py-2">Membuka</th>
										</tr>
									</thead>
									<tbody>
										{#each hosts as host, index (index)}
											<tr class="border-t border-slate-100 font-mono text-xs">
												<td class="px-3 py-2">A</td>
												<td class="px-3 py-2">{host.hostname}</td>
												<td class="px-3 py-2">IP server Edutren</td>
												<td class="px-3 py-2 font-sans text-slate-600">{host.target}</td>
											</tr>
										{/each}
										{#if mode === "SUBDOMAIN" && domain.trim()}
											<tr class="border-t border-slate-100 font-mono text-xs">
												<td class="px-3 py-2">CNAME</td>
												<td class="px-3 py-2">*.{domain.trim()}</td>
												<td class="px-3 py-2">IP server Edutren</td>
												<td class="px-3 py-2 font-sans text-slate-600">
													Label lain yang belum diisi
												</td>
											</tr>
										{/if}
									</tbody>
								</table>
							</div>
							<p class="mt-1 text-xs text-slate-500">
								Rekaman dibuat setelah pola disimpan. Sertifikat wildcard butuh DNS-01; tanpa itu
								reverse proxy menerbitkan sertifikat saat host pertama diakses.
							</p>
						</div>

						<details class="mt-4 rounded-md border border-slate-200 p-3">
							<summary class="cursor-pointer text-sm font-semibold text-slate-900">
								Bila domain dikelola di Cloudflare
							</summary>
							<div class="mt-3 space-y-2 text-sm text-slate-700">
								<p>
									<strong>Satu alamat.</strong> Buat record <code>A</code> untuk
									<code>{domain.trim() || "erp.sekolah.sch.id"}</code> ke IP server dan biarkan
									<em>Proxied</em> (awan oranye). Di SSL/TLS pilih <em>Full (strict)</em>; mode
									<em>Flexible</em> membuat loop pengalihan dan tidak aman.
								</p>
								<p>
									<strong>Alamat per modul.</strong> Cloudflare gratis mem-proxy per host, bukan
									wildcard: buat satu record <code>A</code> untuk tiap label dan biarkan
									Proxied. Wildcard <code>*</code> hanya bisa di-<em>DNS only</em>. Sertifikat
									Universal hanya mencakup satu level di bawah zona; label bertingkat butuh
									Advanced Certificate Manager atau Let's Encrypt DNS-01 di server.
								</p>
								<p>
									<strong>Tanpa membuka port.</strong> Pasang Cloudflare Tunnel
									(<code>cloudflared</code>) dan arahkan ke
									<code>http://127.0.0.1:3096</code>; tidak perlu record A ke IP publik maupun
									port forwarding. Pastikan <em>Always Use HTTPS</em> aktif.
								</p>
							</div>
						</details>
					</fieldset>
				{/if}

				<div class="flex flex-wrap items-center gap-3">
					{#if step === 1}
						<button
							type="button"
							onclick={() => void goto(appsHref)}
							class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
						>
							Kembali ke Katalog Modul
						</button>
						{#if setupMode}
							<button
								type="button"
								onclick={() => void goto("/onboarding/complete")}
								class="min-h-11 cursor-pointer rounded-md px-4 py-2 text-sm font-medium text-slate-600 hover:bg-slate-100"
							>
								Lewati untuk sekarang
							</button>
						{/if}
						<button
							type="button"
							onclick={goNext}
							class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800"
						>
							Lanjut
						</button>
					{:else}
						<button
							type="button"
							onclick={() => goToStep(1)}
							class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
						>
							Kembali
						</button>
						<button
							type="submit"
							disabled={saving}
							class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60"
						>
							{saving ? "Menyimpan..." : "Simpan pola & lanjut"}
						</button>
					{/if}
				</div>
			</form>
		{:else}
			<div class="space-y-6">
				<fieldset class="rounded-xl border border-slate-200 bg-white p-5">
					<legend class="float-left mb-2 w-full text-sm font-semibold text-slate-900">Alamat yang aktif</legend>
					<p class="clear-both mt-2 text-sm text-slate-600">
						Pola dari langkah 1–2 langsung berlaku. Hostname tambahan baru dilayani setelah
						verifikasi DNS selesai.
					</p>
					<ul class="mt-4 space-y-2">
						{#each hosts as host, index (index)}
							<li
								class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-slate-200 px-3 py-2 text-sm"
							>
								<span class="font-mono text-slate-900">{host.hostname}</span>
								<span class="text-xs text-slate-500">{scopeLabel(host.target)} · pola alamat</span>
							</li>
						{/each}
						{#each customBindings as binding (binding.id)}
							<li
								class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-slate-200 px-3 py-2 text-sm"
							>
								<span class="font-mono text-slate-900">{binding.hostname}</span>
								<span class="text-xs text-slate-500">
									{targetLabel(binding)} · {enumLabel(binding.verification_status)} · TLS
									{enumLabel(binding.tls_status)}
								</span>
								{#if binding.verification_status !== "VERIFIED"}
									<button
										type="button"
										disabled={bindingBusy}
										onclick={() => void verifyBinding(binding)}
										class="min-h-9 cursor-pointer rounded-md border border-teal-700 px-3 py-1 text-xs font-semibold text-teal-800 hover:bg-teal-50 disabled:opacity-60"
									>
										Verifikasi
									</button>
								{/if}
								{#if binding.verification_status !== "VERIFIED" && binding.verification_token}
									<p
										class="w-full break-all rounded bg-slate-50 px-2 py-1 font-mono text-xs text-slate-700"
									>
										TXT _edutren-verify.{binding.hostname} = {binding.verification_token}
									</p>
								{/if}
							</li>
						{/each}
					</ul>
				</fieldset>

				<fieldset class="rounded-xl border border-slate-200 bg-white p-5">
					<legend class="float-left mb-2 w-full text-sm font-semibold text-slate-900">
						Alamat tambahan (opsional)
					</legend>
					<p class="clear-both mt-2 text-sm text-slate-600">
						Dipakai bila yayasan sudah punya hostname lain, mis. domain lama atau domain yayasan,
						dan ingin diarahkan ke ruang kerja, grup, atau modul. Bagian ini tidak mengubah pola
						di langkah 1–2. Hanya hostname terverifikasi yang dilayani.
					</p>

					{#if customBindings.length === 0}
						<p class="mt-3 rounded-md bg-slate-50 px-3 py-2 text-sm text-slate-600">
							Belum ada alamat tambahan. Pola di atas sudah cukup bila semua akses memakai domain
							yang sama.
						</p>
					{/if}

					<form onsubmit={handleCustomSubmit} class="mt-4 grid gap-2 sm:grid-cols-[1fr_1fr_auto] sm:items-end">
						<label class="block text-sm font-medium text-slate-800">
							Hostname
							<input
								type="text"
								bind:value={customHostname}
								placeholder="erp.sekolahku.com"
								class={controlMonoClass}
							/>
						</label>
						<label class="block text-sm font-medium text-slate-800">
							Alamat ini membuka
							<select
								bind:value={customTarget}
							 class={controlClass}
							>
								<option value="WORKSPACE">Ruang kerja</option>
								{#each enabledApps as item (item.code)}
									<option value={`MODULE:${item.code}`}>Modul {item.name}</option>
								{/each}
								{#each installedGroups as group (group.code)}
									<option value={`GROUP:${group.code}`}>Grup {group.label}</option>
								{/each}
							</select>
						</label>
						<button
							type="submit"
							disabled={bindingBusy}
							class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 disabled:opacity-60"
						>
							Tambah
						</button>
					</form>
					{#if bindingNotice}
						<p class="mt-3 rounded-md bg-teal-50 px-3 py-2 text-sm text-teal-900">
							{bindingNotice}
						</p>
					{/if}

					<div class="mt-5 flex flex-wrap items-center gap-3">
						<button
							type="button"
							onclick={() => goToStep(2)}
							class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
						>
							Kembali
						</button>
						<button
							type="button"
							onclick={() => void goto(finishTarget)}
							class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800"
						>
							{setupMode ? "Selesai, lanjut ke ringkasan" : "Selesai, buka beranda"}
						</button>
					</div>
				</fieldset>
			</div>
		{/if}
	{/if}
</div>
