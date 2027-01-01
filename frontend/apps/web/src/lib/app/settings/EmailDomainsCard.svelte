<script lang="ts">
// Custom sender email domain manager per active workspace (Foundation OR Institution).
import { onMount } from "svelte";
import { session } from "#lib";
import {
	Banner,
	Button,
	Icon,
	StatusBadge,
	stackTable,
} from "../../shared/ui/index";
import { controlClass, controlMonoClass } from "../../shared/ui/form/control";

interface DnsRec {
	record_type: string;
	host: string;
	value: string;
	purpose: string;
}

interface EmailDomainItem {
	id: string;
	scope_type: string;
	scope_id: string;
	domain: string;
	from_address: string;
	from_name: string;
	status: string;
	provider: string;
	dns_records: DnsRec[];
	last_error: string | null;
}

let items = $state<EmailDomainItem[]>([]);
let domain = $state("");
let fromAddress = $state("");
let fromName = $state("");
let loading = $state(true);
let busy = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

const scopeLabel = $derived(
	session.activeContext?.scope_type === "FOUNDATION" ? "Yayasan" : "Lembaga",
);

async function copy(text: string) {
	try {
		await navigator.clipboard.writeText(text);
		notice = `Disalin: ${text}`;
	} catch {
		notice = `Salin manual: ${text}`;
	}
}

async function load() {
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: EmailDomainItem[] }>("/email-domains");
		items = Array.isArray(res?.data) ? res.data : [];
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat domain email.";
	} finally {
		loading = false;
	}
}

async function save(e: SubmitEvent) {
	e.preventDefault();
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite("/email-domains", {
			method: "POST",
			body: JSON.stringify({
				domain: domain.trim(),
				from_address: fromAddress.trim(),
				from_name: fromName.trim(),
			}),
		});
		domain = "";
		fromAddress = "";
		fromName = "";
		notice = "Domain email didaftarkan. Tambahkan record DNS (DKIM, SPF, DMARC, TXT) di bawah lalu klik Verifikasi.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal mendaftarkan domain email.";
	} finally {
		busy = false;
	}
}

async function verify(id: string) {
	busy = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<EmailDomainItem>(
			`/email-domains/${encodeURIComponent(id)}/verify`,
			{ method: "POST" },
		);
		notice = res.data?.status === "VERIFIED"
			? `Domain ${res.data.domain} terverifikasi.`
			: res.data?.last_error ?? "Verifikasi DNS belum lengkap.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal memverifikasi domain email.";
	} finally {
		busy = false;
	}
}

async function remove(id: string) {
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(`/email-domains/${encodeURIComponent(id)}`, {
			method: "DELETE",
		});
		notice = "Domain email dihapus.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menghapus domain email.";
	} finally {
		busy = false;
	}
}

onMount(() => void load());
</script>

<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-5">
	<div>
		<h2 class="text-base font-semibold text-slate-900">Domain email kustom ({scopeLabel})</h2>
		<p class="mt-1 text-xs text-slate-600">
			Setiap {scopeLabel.toLowerCase()} dapat memakai alamat pengirim sendiri (mis. <code>noreply@sekolah.sch.id</code>) melalui verifikasi DKIM &amp; SPF Layanan Email. Bila lembaga belum memiliki domain terverifikasi, pengiriman memakai domain yayasan atau pengirim bawaan Edutren.
		</p>
	</div>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<form class="grid gap-3 rounded-lg border border-slate-200 bg-slate-50 p-4 sm:grid-cols-3" onsubmit={save}>
		<label class="text-xs">
			<span class="mb-1 block font-medium text-slate-700">Domain email</span>
			<input class={controlMonoClass} required placeholder="smpalamin.sch.id" bind:value={domain} />
		</label>
		<label class="text-xs">
			<span class="mb-1 block font-medium text-slate-700">Alamat pengirim</span>
			<input class={controlMonoClass} type="email" required placeholder="noreply@smpalamin.sch.id" bind:value={fromAddress} />
		</label>
		<label class="text-xs">
			<span class="mb-1 block font-medium text-slate-700">Nama pengirim</span>
			<input class={controlClass} placeholder="SMP Al-Amin" bind:value={fromName} />
		</label>
		<div class="sm:col-span-3">
			<Button type="submit" size="sm" variant="primary" loading={busy}>Daftarkan domain email</Button>
		</div>
	</form>

	{#if loading}
		<p class="text-xs text-slate-500">Memuat domain email…</p>
	{:else if items.length === 0}
		<p class="text-xs text-slate-500">Belum ada domain email kustom pada ruang kerja ini.</p>
	{:else}
		<div class="space-y-4">
			{#each items as item (item.id)}
				<article class="space-y-3 rounded-lg border border-slate-200 p-4">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div>
							<p class="font-mono text-sm font-semibold text-slate-900">{item.from_address}</p>
							<p class="text-xs text-slate-500">Domain: {item.domain} · Nama: {item.from_name || "–"}</p>
						</div>
						<div class="flex flex-wrap items-center gap-2">
							<StatusBadge value={item.status} />
							<Button size="sm" variant="secondary" icon="refresh" loading={busy} onclick={() => void verify(item.id)}>Verifikasi</Button>
							<Button size="sm" variant="danger" loading={busy} onclick={() => void remove(item.id)}>Hapus</Button>
						</div>
					</div>
					{#if item.last_error}
						<p class="text-xs text-amber-800">{item.last_error}</p>
					{/if}
					{#if item.dns_records?.length}
						<div class="overflow-x-auto rounded border border-slate-200">
							<table {@attach stackTable} class="min-w-[540px] w-full text-left text-xs">
								<thead class="bg-slate-50 text-slate-600">
									<tr>
										<th class="px-2.5 py-1.5">Tipe</th>
										<th class="px-2.5 py-1.5">Host</th>
										<th class="px-2.5 py-1.5">Nilai</th>
										<th class="px-2.5 py-1.5"></th>
									</tr>
								</thead>
								<tbody class="divide-y divide-slate-100">
									{#each item.dns_records as rec, idx (`${rec.record_type}-${rec.host}-${idx}`)}
										<tr>
											<td class="px-2.5 py-1.5 font-mono font-semibold">{rec.record_type}</td>
											<td class="px-2.5 py-1.5 font-mono break-all">{rec.host}</td>
											<td class="px-2.5 py-1.5 font-mono break-all">{rec.value}</td>
											<td class="px-2.5 py-1.5 text-right">
												<button type="button" class="inline-flex cursor-pointer items-center gap-1 rounded px-2 py-1 text-teal-800 hover:bg-teal-50" onclick={() => void copy(rec.value)}>
													<Icon name="copy" size={13} /> Salin
												</button>
											</td>
										</tr>
									{/each}
								</tbody>
							</table>
						</div>
					{/if}
				</article>
			{/each}
		</div>
	{/if}
</section>
