<script lang="ts">
// Odoo-style Website CMS & custom domain / DNS manager.
// Used both as the `/modules/website/websites` custom screen and as a `detailPanel`
// under any `cms_websites` record.
import { onMount } from "svelte";
import { session } from "#lib";
import type { Row } from "../../../shared/core/index";
import Banner from "../../../shared/ui/Banner.svelte";
import Button from "../../../shared/ui/Button.svelte";
import { controlClass, controlMonoClass } from "../../../shared/ui/form/control";
import Icon from "../../../shared/ui/Icon.svelte";
import StatusBadge from "../../../shared/ui/StatusBadge.svelte";
import { stackTable } from "../../../shared/ui/stackTable";

interface WebsiteItem {
	id: string;
	name: string;
	slug: string;
	custom_domain?: string | null;
	ssl_status: string;
	status: string;
}

interface DnsRecordHint {
	record_type: string;
	host: string;
	value: string;
	purpose: string;
}

interface WebsiteDns {
	website_id: string;
	slug: string;
	custom_domain?: string | null;
	ssl_status: string;
	verify_token: string;
	target_host: string;
	preview_path: string;
	records: DnsRecordHint[];
}

interface PageItem {
	id: string;
	website_id: string;
	slug: string;
	title: string;
	status: string;
}

let { row }: { code?: string; viewKey?: string; row?: Row } = $props();

let sites = $state<WebsiteItem[]>([]);
let selectedId = $state<string | null>(null);
let dns = $state<WebsiteDns | null>(null);
let pages = $state<PageItem[]>([]);
let loading = $state(true);
let busy = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

// Create website form
let newName = $state("");
let newSlug = $state("");
let newDomain = $state("");
let newTheme = $state("tenang");

// Domain config form
let domainInput = $state("");

// Create page form
let newPageTitle = $state("");
let newPageSlug = $state("");

const selectedSite = $derived(
	sites.find((s) => s.id === selectedId) ?? null,
);

function slugify(value: string): string {
	return value
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, "-")
		.replace(/^-+|-+$/g, "")
		.slice(0, 60);
}

async function copyText(text: string) {
	try {
		await navigator.clipboard.writeText(text);
		notice = `Disalin: ${text}`;
	} catch {
		notice = `Salin manual: ${text}`;
	}
}

async function loadSiteDetail(id: string) {
	selectedId = id;
	try {
		const [dnsRes, pagesRes] = await Promise.all([
			session.client.apiList<{ data?: WebsiteDns }>(
				`/website/websites/${encodeURIComponent(id)}/dns`,
			),
			session.client.apiList<{ data?: PageItem[] }>(
				`/website/websites/${encodeURIComponent(id)}/pages`,
				"limit=100",
			),
		]);
		dns = dnsRes?.data ?? null;
		domainInput = dns?.custom_domain ?? "";
		pages = Array.isArray(pagesRes?.data) ? pagesRes.data : [];
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat detail situs & DNS.";
	}
}

async function loadSites() {
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: WebsiteItem[] }>(
			"/website/websites",
			"limit=100",
		);
		sites = Array.isArray(res?.data) ? res.data : [];
		const target =
			(typeof row?.id === "string" && sites.some((s) => s.id === row.id)
				? row.id
				: null) ??
			selectedId ??
			sites[0]?.id ??
			null;
		if (target) await loadSiteDetail(target);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat daftar situs.";
	} finally {
		loading = false;
	}
}

async function createWebsite(e: SubmitEvent) {
	e.preventDefault();
	error = null;
	notice = null;
	busy = true;
	try {
		const slug = (newSlug.trim() || slugify(newName)).toLowerCase();
		const res = await session.client.apiWrite<WebsiteItem>(
			"/website/websites",
			{
				method: "POST",
				body: JSON.stringify({
					name: newName.trim(),
					slug,
					custom_domain: newDomain.trim() || undefined,
					theme: { preset: newTheme },
				}),
			},
		);
		newName = "";
		newSlug = "";
		newDomain = "";
		notice = "Situs website berhasil dibuat.";
		await loadSites();
		const createdId = res.data?.id;
		if (createdId) await loadSiteDetail(createdId);
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal membuat situs.";
	} finally {
		busy = false;
	}
}

async function saveDomain(e: SubmitEvent) {
	e.preventDefault();
	if (!selectedId) return;
	error = null;
	notice = null;
	busy = true;
	try {
		await session.client.apiWrite(`/website/websites/${selectedId}/domain`, {
			method: "POST",
			body: JSON.stringify({ custom_domain: domainInput.trim() }),
		});
		notice = "Domain disimpan. Tambahkan record DNS di bawah lalu klik Verifikasi DNS.";
		await loadSites();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menyimpan domain.";
	} finally {
		busy = false;
	}
}

async function removeDomain() {
	if (!selectedId) return;
	error = null;
	notice = null;
	busy = true;
	try {
		await session.client.apiWrite(`/website/websites/${selectedId}/domain`, {
			method: "DELETE",
		});
		domainInput = "";
		notice = "Domain kustom dihapus dari situs.";
		await loadSites();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menghapus domain.";
	} finally {
		busy = false;
	}
}

async function verifyDomain() {
	if (!selectedId) return;
	error = null;
	notice = null;
	busy = true;
	try {
		const res = await session.client.apiWrite<{
			verified: boolean;
			message: string;
			dns: WebsiteDns;
		}>(`/website/websites/${selectedId}/domain/verify`, { method: "POST" });
		if (res.data?.dns) dns = res.data.dns;
		notice = res.data?.message ?? "Pemeriksaan DNS selesai.";
		await loadSites();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal memverifikasi DNS.";
	} finally {
		busy = false;
	}
}

async function toggleSiteStatus(status: "DRAFT" | "LIVE") {
	if (!selectedId) return;
	error = null;
	notice = null;
	busy = true;
	try {
		await session.client.apiWrite(`/website/websites/${selectedId}/status`, {
			method: "POST",
			body: JSON.stringify({ status }),
		});
		notice = status === "LIVE" ? "Situs berhasil diterbitkan (LIVE)." : "Situs dikembalikan ke Draf.";
		await loadSites();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal mengubah status situs.";
	} finally {
		busy = false;
	}
}

async function createPage(e: SubmitEvent) {
	e.preventDefault();
	if (!selectedId) return;
	error = null;
	notice = null;
	busy = true;
	try {
		await session.client.apiWrite(`/website/websites/${selectedId}/pages`, {
			method: "POST",
			body: JSON.stringify({
				title: newPageTitle.trim(),
				slug: (newPageSlug.trim() || slugify(newPageTitle)).toLowerCase(),
			}),
		});
		newPageTitle = "";
		newPageSlug = "";
		notice = "Halaman CMS ditambahkan.";
		await loadSiteDetail(selectedId);
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal membuat halaman.";
	} finally {
		busy = false;
	}
}

async function togglePageStatus(p: PageItem) {
	if (!selectedId) return;
	error = null;
	notice = null;
	busy = true;
	try {
		const next = p.status === "PUBLISHED" ? "DRAFT" : "PUBLISHED";
		await session.client.apiWrite(`/website/pages/${p.id}/status`, {
			method: "POST",
			body: JSON.stringify({ status: next }),
		});
		notice = next === "PUBLISHED" ? `Halaman "${p.title}" diterbitkan.` : `Halaman "${p.title}" menjadi Draf.`;
		await loadSiteDetail(selectedId);
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal mengubah status halaman.";
	} finally {
		busy = false;
	}
}

onMount(() => {
	void loadSites();
});
</script>

<div class="space-y-4">
	{#if notice}
		<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>
	{/if}
	{#if error}
		<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>
	{/if}

	<div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200 bg-white p-4">
		<div>
			<h2 class="text-base font-semibold text-slate-900">CMS Website &amp; Domain</h2>
			<p class="text-xs text-slate-600">
				Kelola situs publik lembaga, halaman CMS, domain kustom, verifikasi DNS, dan status SSL dalam satu tempat.
			</p>
		</div>
		<div class="flex flex-wrap gap-2">
			<Button size="sm" variant="secondary" href="/modules/website/pages">Kelola semua halaman</Button>
			<Button size="sm" variant="secondary" href="/modules/blog/articles">Berita &amp; Blog</Button>
			<Button size="sm" variant="secondary" href="/domain">Routing domain &amp; TLS</Button>
		</div>
	</div>

	<div class="grid gap-4 lg:grid-cols-[minmax(0,20rem)_minmax(0,1fr)]">
		<div class="space-y-4">
			<section class="rounded-xl border border-slate-200 bg-white p-4">
				<h3 class="text-sm font-semibold text-slate-900">Daftar situs ({sites.length})</h3>
				{#if loading}
					<p class="py-4 text-xs text-slate-500">Memuat situs…</p>
				{:else if sites.length === 0}
					<p class="py-3 text-xs text-slate-500">Belum ada situs. Buat situs pertama di bawah.</p>
				{:else}
					<ul class="mt-2 space-y-2">
						{#each sites as site (site.id)}
							<li>
								<button
									type="button"
									onclick={() => void loadSiteDetail(site.id)}
									class="w-full rounded-lg border p-2.5 text-left transition {selectedId === site.id ? 'border-teal-600 bg-teal-50/70' : 'border-slate-200 hover:bg-slate-50'}"
								>
									<div class="flex items-center justify-between gap-2">
										<span class="truncate text-sm font-semibold text-slate-900">{site.name}</span>
										<StatusBadge value={site.status} />
									</div>
									<p class="mt-0.5 truncate font-mono text-xs text-slate-500">
										{site.custom_domain || `/sites/${site.slug}`}
									</p>
								</button>
							</li>
						{/each}
					</ul>
				{/if}
			</section>

			<section class="rounded-xl border border-slate-200 bg-white p-4">
				<h3 class="text-sm font-semibold text-slate-900">Tambah situs baru</h3>
				<form class="mt-3 space-y-2.5" onsubmit={createWebsite}>
					<label class="block text-xs">
						<span class="mb-1 block font-medium text-slate-700">Nama situs</span>
						<input class={controlClass} required placeholder="SMP Al-Amin" bind:value={newName} />
					</label>
					<label class="block text-xs">
						<span class="mb-1 block font-medium text-slate-700">Slug URL</span>
						<input class={controlMonoClass} placeholder={slugify(newName) || "smp-al-amin"} bind:value={newSlug} />
					</label>
					<label class="block text-xs">
						<span class="mb-1 block font-medium text-slate-700">Domain kustom (opsional)</span>
						<input class={controlMonoClass} placeholder="smpalamin.sch.id" bind:value={newDomain} />
					</label>
					<label class="block text-xs">
						<span class="mb-1 block font-medium text-slate-700">Tema</span>
						<select class={controlClass} bind:value={newTheme}>
							<option value="tenang">Tenang (teal)</option>
							<option value="klasik">Klasik</option>
							<option value="kontras">Kontras tinggi</option>
						</select>
					</label>
					<Button type="submit" variant="primary" size="sm" full loading={busy}>Buat situs</Button>
				</form>
			</section>
		</div>

		{#if selectedSite && dns}
			<div class="space-y-4">
				<section class="rounded-xl border border-slate-200 bg-white p-4">
					<div class="flex flex-wrap items-start justify-between gap-3">
						<div>
							<h3 class="text-base font-semibold text-slate-900">{selectedSite.name}</h3>
							<p class="text-xs text-slate-500">
								Pratinjau: <a href={dns.preview_path} target="_blank" rel="noopener noreferrer" class="font-mono text-teal-800 hover:underline">{dns.preview_path}</a>
							</p>
						</div>
						<div class="flex flex-wrap items-center gap-2">
							<StatusBadge value={selectedSite.status} />
							<Button
								size="sm"
								variant={selectedSite.status === "LIVE" ? "secondary" : "primary"}
								loading={busy}
								onclick={() => void toggleSiteStatus(selectedSite.status === "LIVE" ? "DRAFT" : "LIVE")}
							>
								{selectedSite.status === "LIVE" ? "Tarik ke draf" : "Terbitkan (LIVE)"}
							</Button>
						</div>
					</div>
				</section>

				<section class="rounded-xl border border-slate-200 bg-white p-4">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div>
							<h4 class="text-sm font-semibold text-slate-900">Konfigurasi Domain &amp; DNS</h4>
							<p class="text-xs text-slate-600">Tambahkan domain kustom, pasang record DNS di registrar Anda, lalu verifikasi.</p>
						</div>
						<StatusBadge value={dns.ssl_status} />
					</div>

					<form class="mt-3 flex flex-wrap gap-2" onsubmit={saveDomain}>
						<input
							class="{controlMonoClass} min-w-60 flex-1"
							required
							placeholder="contoh: smpalamin.sch.id"
							bind:value={domainInput}
						/>
						<Button type="submit" variant="primary" size="sm" loading={busy}>Simpan domain</Button>
						{#if dns.custom_domain}
							<Button type="button" variant="secondary" size="sm" icon="refresh" loading={busy} onclick={() => void verifyDomain()}>
								Verifikasi DNS
							</Button>
							<Button type="button" variant="danger" size="sm" loading={busy} onclick={() => void removeDomain()}>
								Hapus
							</Button>
						{/if}
					</form>

					{#if dns.records.length > 0}
						<div class="mt-4 overflow-x-auto rounded-lg border border-slate-200">
							<table {@attach stackTable} class="w-full min-w-[520px] text-left text-xs">
								<thead class="bg-slate-50 text-slate-600">
									<tr>
										<th class="px-3 py-2 font-medium">Tipe</th>
										<th class="px-3 py-2 font-medium">Host / Nama</th>
										<th class="px-3 py-2 font-medium">Nilai / Target</th>
										<th class="px-3 py-2 font-medium"></th>
									</tr>
								</thead>
								<tbody class="divide-y divide-slate-100">
									{#each dns.records as rec, idx (`${rec.record_type}-${rec.host}-${idx}`)}
										<tr>
											<td class="px-3 py-2 font-mono font-semibold text-slate-900">{rec.record_type}</td>
											<td class="px-3 py-2 font-mono text-slate-700">{rec.host}</td>
											<td class="px-3 py-2 font-mono text-slate-700">{rec.value}</td>
											<td class="px-3 py-2 text-right">
												<button
													type="button"
													onclick={() => void copyText(rec.value)}
													class="inline-flex items-center gap-1 rounded px-2 py-1 text-teal-800 hover:bg-teal-50"
												>
													<Icon name="copy" size={13} /> Salin
												</button>
											</td>
										</tr>
									{/each}
								</tbody>
							</table>
						</div>
						<p class="mt-2 text-xs text-slate-500">
							Catatan: untuk beberapa subdomain sekaligus (mis. portal, CBT, atau perpustakaan), kelola di halaman <a href="/domain" class="font-medium text-teal-800 hover:underline">/domain</a>.
						</p>
					{/if}
				</section>

				<section class="rounded-xl border border-slate-200 bg-white p-4">
					<h4 class="text-sm font-semibold text-slate-900">Halaman CMS ({pages.length})</h4>
					<form class="mt-2 flex flex-wrap gap-2" onsubmit={createPage}>
						<input class="{controlClass} min-w-44 flex-1" required aria-label="Judul halaman" placeholder="Judul halaman (mis. Beranda)" bind:value={newPageTitle} />
						<input class="{controlMonoClass} w-44" aria-label="Alamat halaman" placeholder={slugify(newPageTitle) || "beranda"} bind:value={newPageSlug} />
						<Button type="submit" variant="secondary" size="sm" loading={busy}>Tambah halaman</Button>
					</form>
					{#if pages.length === 0}
						<p class="mt-3 text-xs text-slate-500">Belum ada halaman. Tambahkan minimal satu halaman lalu terbitkan sebelum situs LIVE.</p>
					{:else}
						<ul class="mt-3 divide-y divide-slate-100 rounded-lg border border-slate-200">
							{#each pages as p (p.id)}
								<li class="flex flex-wrap items-center justify-between gap-2 px-3 py-2">
									<div class="min-w-0">
										<p class="text-sm font-medium text-slate-900">{p.title}</p>
										<p class="font-mono text-xs text-slate-500">/{p.slug}</p>
									</div>
									<div class="flex items-center gap-2">
										<StatusBadge value={p.status} />
										<Button size="sm" variant="secondary" icon="edit" href="/modules/website/pages/{p.id}">Ubah isi</Button>
										<Button size="sm" variant="secondary" disabled={busy} onclick={() => void togglePageStatus(p)}>
											{p.status === "PUBLISHED" ? "Jadikan draf" : "Terbitkan"}
										</Button>
									</div>
								</li>
							{/each}
						</ul>
					{/if}
				</section>
			</div>
		{:else if !loading}
			<div class="rounded-xl border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500">
				Pilih atau buat situs di sebelah kiri untuk mengatur halaman, domain, dan DNS.
			</div>
		{/if}
	</div>
</div>
