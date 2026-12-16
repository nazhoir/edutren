<script lang="ts">
	// Domain ruang kerja: satu host atau subdomain per modul; panduan DNS umum dan Cloudflare; status verifikasi.
	import { MODULES } from "../../modules/registry";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	let mode = $state<"SINGLE" | "SUBDOMAIN">("SUBDOMAIN");
	let host = $state("alhikmah.sch.id");
	let labels = $state<Record<string, string>>({ website: "www", students: "ppdb", elearning: "belajar", cbt: "ujian", library: "perpus" });
	let provider = $state<"umum" | "cloudflare">("cloudflare");
	let cfProxy = $state(true);
	let status = $state<"PENDING" | "RUNNING" | "ACTIVE" | "FAILED">("PENDING");
	let errors = $state<Record<string, string>>({});
	const SERVER_IP = "103.28.12.45";
	const HOST_RE = /^(?=.{1,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,}$/;
	const LABEL_RE = /^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/;

	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Pengaturan domain hanya untuk Admin ruang kerja/Superadmin.");
		return true;
	}, { isEmpty: () => false });
	const active = $derived(MODULES.filter((m) => demo.isActive(m.code) && ["website", "students", "elearning", "cbt", "library", "journal", "repository"].includes(m.code)));
	const records = $derived(mode === "SINGLE" ? [{ type: "A", name: host, value: SERVER_IP }] : [{ type: "A", name: host, value: SERVER_IP }, ...active.filter((m) => labels[m.code]).map((m) => ({ type: "CNAME", name: `${labels[m.code]}.${host}`, value: host }))]);

	async function verify() {
		const e: Record<string, string> = {};
		if (!HOST_RE.test(host)) e.host = "Nama domain tidak valid (contoh: sekolah.sch.id).";
		if (host === "contoh.sch.id") e.host = "Domain sudah dipakai ruang kerja lain (DOMAIN_ALREADY_USED).";
		for (const [code, label] of Object.entries(labels)) if (mode === "SUBDOMAIN" && label && !LABEL_RE.test(label)) e[`label-${code}`] = "Huruf kecil, angka, tanda hubung.";
		const values = Object.values(labels).filter(Boolean);
		if (new Set(values).size !== values.length) e.labels = "Label subdomain tidak boleh sama.";
		errors = e;
		if (Object.keys(e).length) return;
		status = "RUNNING";
		const res = await perform(() => {
			if (host.endsWith(".test")) throw new Error("DNS_NOT_PROPAGATED|Rekaman DNS belum mengarah ke server. Tunggu propagasi (hingga 24 jam) lalu periksa lagi.");
			return true;
		}, { success: "Domain tersimpan; sertifikat TLS aktif." });
		status = res.ok ? "ACTIVE" : "FAILED";
	}
</script>

<PageHeader title="Domain" description="Atur alamat akses ruang kerja. Sesi dibagi lintas subdomain (cookie domain induk)." icon="globe" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Domain" }]}>
	{#snippet meta()}<StatusBadge value={status === "RUNNING" ? "RUNNING" : status} label={status === "PENDING" ? "Belum diverifikasi" : status === "RUNNING" ? "Memeriksa DNS…" : status === "ACTIVE" ? "Aktif" : "Gagal"} size="md" />{/snippet}
</PageHeader>

<QueryView {query} skeleton="form">
	{#snippet children()}
		<div class="grid gap-4 lg:grid-cols-[1fr_24rem]">
			<section class="space-y-5 rounded-lg border border-slate-200 bg-white p-5">
				<fieldset><legend class="mb-2 text-sm font-semibold">Pola alamat</legend>
					<div class="grid gap-2 sm:grid-cols-2">
						{#each [["SINGLE", "Satu domain", "Semua modul di satu host, mis. app.sekolah.sch.id/…"], ["SUBDOMAIN", "Subdomain per modul", "mis. ppdb.sekolah.sch.id, ujian.sekolah.sch.id"]] as [v, l, d]}
							<label class="flex cursor-pointer gap-3 rounded-md border p-3 text-sm {mode === v ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="mode" checked={mode === v} onchange={() => (mode = v as "SINGLE")} class="mt-0.5 accent-teal-700" /><span><span class="block font-medium">{l}</span><span class="text-xs text-slate-600">{d}</span></span></label>
						{/each}
					</div>
				</fieldset>
				<div><label for="dm-host" class="mb-1 block text-sm font-medium">{mode === "SINGLE" ? "Host" : "Domain dasar"} <span class="text-rose-600">*</span></label><input id="dm-host" bind:value={host} class="min-h-11 w-full rounded-md border px-3 font-mono text-sm {errors.host ? 'border-rose-400' : 'border-slate-300'}" aria-invalid={errors.host ? "true" : undefined} />{#if errors.host}<p class="mt-1 text-xs text-rose-700" role="alert">{errors.host}</p>{/if}</div>
				{#if mode === "SUBDOMAIN"}
					<div>
						<p class="mb-2 text-sm font-medium">Label subdomain per modul aktif</p>
						<ul class="space-y-2">{#each active as m (m.code)}<li class="flex items-center gap-2 text-sm"><span class="w-40 truncate">{m.label}</span><input aria-label="Label {m.label}" class="min-h-10 w-36 rounded-md border px-2 font-mono {errors[`label-${m.code}`] ? 'border-rose-400' : 'border-slate-300'}" value={labels[m.code] ?? ""} oninput={(e) => (labels = { ...labels, [m.code]: (e.currentTarget as HTMLInputElement).value })} /><span class="truncate font-mono text-xs text-slate-500">.{host}</span></li>{/each}</ul>
						{#if errors.labels}<p class="mt-1 text-xs text-rose-700">{errors.labels}</p>{/if}
					</div>
				{/if}
				<div>
					<p class="mb-2 text-sm font-semibold">Rekaman DNS yang perlu dibuat</p>
					<div class="overflow-x-auto rounded-md border border-slate-200"><table class="w-full text-sm"><thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Tipe</th><th class="px-3 py-2">Nama</th><th class="px-3 py-2">Nilai</th>{#if provider === "cloudflare"}<th class="px-3 py-2">Proxy</th>{/if}</tr></thead><tbody>{#each records as r}<tr class="border-t border-slate-100 font-mono text-xs"><td class="px-3 py-2">{r.type}</td><td class="px-3 py-2">{r.name}</td><td class="px-3 py-2">{r.value}</td>{#if provider === "cloudflare"}<td class="px-3 py-2 font-sans">{cfProxy ? "Proxied (oranye)" : "DNS only (abu)"}</td>{/if}</tr>{/each}</tbody></table></div>
				</div>
				{#if status === "FAILED"}<Banner tone="danger" title="Verifikasi gagal">Rekaman belum mengarah ke {SERVER_IP}. Periksa DNS lalu coba lagi.</Banner>{:else if status === "ACTIVE"}<Banner tone="success" title="Domain aktif">HTTPS aktif untuk {records.length} host.</Banner>{/if}
				<div class="flex justify-end gap-2"><Button variant="primary" icon="shield-check" loading={status === "RUNNING"} onclick={verify}>Simpan & verifikasi</Button></div>
			</section>
			<aside class="space-y-4">
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<p class="text-sm font-semibold">Penyedia DNS</p>
					<div class="mt-2 flex gap-2">{#each [["umum", "Registrar lain"], ["cloudflare", "Cloudflare"]] as [v, l]}<label class="flex min-h-11 flex-1 cursor-pointer items-center justify-center gap-2 rounded-md border text-sm {provider === v ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="prov" class="sr-only" checked={provider === v} onchange={() => (provider = v as "umum")} />{l}</label>{/each}</div>
				</section>
				{#if provider === "cloudflare"}
					<section class="space-y-3 rounded-lg border border-orange-200 bg-orange-50/50 p-4 text-sm">
						<p class="flex items-center gap-2 font-semibold text-orange-900"><Icon name="cloud" size={17} />Domain di Cloudflare</p>
						<label class="flex items-center justify-between gap-2"><span>Gunakan proxy Cloudflare (awan oranye)</span><input type="checkbox" bind:checked={cfProxy} class="size-4 accent-teal-700" /></label>
						<ol class="list-inside list-decimal space-y-1.5 text-slate-800">
							<li>Dasbor Cloudflare › <strong>DNS › Records</strong>: buat rekaman seperti tabel di kiri.</li>
							{#if cfProxy}
								<li><strong>SSL/TLS › Overview</strong>: pilih mode <strong>Full (strict)</strong>. Jangan "Flexible" (menyebabkan loop pengalihan).</li>
								<li><strong>SSL/TLS › Origin Server</strong>: buat <em>Origin Certificate</em>, unggah ke server (Pengaturan › Sertifikat) atau biarkan Edutren menerbitkan sertifikat ACME via DNS-01.</li>
								<li>Matikan <strong>Rocket Loader</strong> untuk host ini agar skrip aplikasi tidak diubah.</li>
								<li>Isi <code>TRUSTED_PROXIES</code> dengan rentang IP Cloudflare agar IP asli pengguna tercatat di audit.</li>
							{:else}
								<li>Mode DNS only: sertifikat diterbitkan Edutren (Let's Encrypt HTTP-01); pastikan port 80/443 terbuka.</li>
							{/if}
							<li>Kembali ke halaman ini lalu tekan <strong>Simpan & verifikasi</strong>.</li>
						</ol>
						<Banner tone="warning">Proxy Cloudflare membatasi unggahan 100 MB per permintaan (paket gratis) — cukup untuk berkas Edutren (maks. 5 MB/berkas).</Banner>
					</section>
				{:else}
					<section class="rounded-lg border border-slate-200 bg-white p-4 text-sm"><p class="font-semibold">Panduan umum</p><ol class="mt-2 list-inside list-decimal space-y-1 text-slate-700"><li>Masuk ke panel registrar domain.</li><li>Buat rekaman A/CNAME sesuai tabel.</li><li>Tunggu propagasi (biasanya &lt; 1 jam, maks. 24 jam).</li><li>Tekan Simpan & verifikasi; TLS diterbitkan otomatis.</li></ol></section>
				{/if}
			</aside>
		</div>
	{/snippet}
</QueryView>
