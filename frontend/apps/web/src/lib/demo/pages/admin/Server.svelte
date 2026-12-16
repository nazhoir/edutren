<script lang="ts">
	// Server: layanan inti + sidecar modul aktif (nama sesuai modul), penempatan node, restart, kesehatan, cadangan.
	import { dateTimeId, relative } from "../../core/format";
	import { hashString } from "../../core/rng";
	import { MODULES } from "../../modules/registry";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	let placements = $state<Record<string, string>>({ pddikti_connector: "https://node2.alhikmah.or.id:8443" });
	let editing = $state<string | null>(null);
	let draftUrl = $state("");
	let urlError = $state("");
	let restartRequired = $state(false);
	let backupAt = $state("2026-12-11T19:00:00.000Z");

	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Halaman server hanya untuk superadmin.");
		const core = [
			{ code: "core", name: "edutren-server (inti + gateway)", port: 8080, status: "RUNNING", mem: 92 },
			{ code: "web", name: "edutren-web (SvelteKit)", port: 3000, status: "RUNNING", mem: 118 },
			{ code: "db", name: "PostgreSQL 17", port: 5432, status: "RUNNING", mem: 240 },
		];
		const sidecars = MODULES.filter((m) => demo.isActive(m.code)).map((m, i) => {
			const h = hashString(m.code);
			const remote = placements[m.code];
			return { code: m.code, name: `edutren-mod-${m.code.replace(/_/g, "-")} · ${m.label}`, port: 8100 + i, status: remote ? "REMOTE" : h % 17 === 3 ? "FAILED" : "RUNNING", mem: 8 + (h % 22) };
		});
		return { core, sidecars };
	});

	function openPlacement(code: string) {
		editing = code;
		draftUrl = placements[code] ?? "";
		urlError = "";
	}

	async function savePlacement() {
		if (!editing) return;
		const isLoopback = /^https?:\/\/(127\.0\.0\.1|localhost)/.test(draftUrl);
		if (draftUrl && !/^https?:\/\//.test(draftUrl)) return (urlError = "URL harus diawali http:// atau https://.");
		if (draftUrl.startsWith("http://") && !isLoopback) return (urlError = "Node non-loopback wajib HTTPS (PLACEMENT_INSECURE).");
		const code = editing;
		const res = await perform(() => {
			const next = { ...placements };
			if (draftUrl) next[code] = draftUrl;
			else delete next[code];
			placements = next;
			return true;
		}, { success: draftUrl ? "Penempatan disimpan; modul dilayani node lain setelah restart." : "Modul kembali dilayani lokal setelah restart." });
		if (res.ok) {
			editing = null;
			restartRequired = true;
		}
	}
</script>

<PageHeader title="Server" description="Mode sidecar: setiap modul aktif berjalan sebagai proses edutren-mod-* di 127.0.0.1:8100+ dan dipanggil gateway." icon="server" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Server" }]}>
	{#snippet actions()}
		<Button icon="refresh" onclick={() => demo.toast("Pemeriksaan kesehatan selesai", "success", "/health/ready 200 untuk semua layanan lokal.")}>Periksa kesehatan</Button>
		<Button variant="primary" icon="rotate" onclick={() => { restartRequired = false; demo.toast("systemctl restart edutren", "success", "Semua layanan dimulai ulang (simulasi)."); }}>Restart layanan</Button>
	{/snippet}
</PageHeader>

{#if restartRequired}<div class="mb-4"><Banner tone="warning" title="Restart diperlukan">Penempatan modul dibaca sekali saat start (ModuleTargets). Tekan Restart layanan untuk menerapkan.</Banner></div>{/if}

<QueryView {query} skeleton="table">
	{#snippet children(d)}
		<section class="rounded-lg border border-slate-200 bg-white">
			<h2 class="border-b border-slate-200 px-4 py-3 text-sm font-semibold">Layanan inti</h2>
			<ul class="divide-y divide-slate-100">{#each d.core as s (s.code)}<li class="flex flex-wrap items-center gap-3 px-4 py-3 text-sm"><span class="min-w-0 flex-1 font-medium">{s.name}</span><span class="font-mono text-xs text-slate-500">:{s.port}</span><span class="w-20 text-right text-xs text-slate-500">{s.mem} MB</span><StatusBadge value={s.status} label="Berjalan" tone="success" /></li>{/each}</ul>
		</section>
		<section class="mt-4 rounded-lg border border-slate-200 bg-white">
			<h2 class="border-b border-slate-200 px-4 py-3 text-sm font-semibold">Modul aktif ({d.sidecars.length}) — modul nonaktif tidak dijalankan</h2>
			<ul class="divide-y divide-slate-100">
				{#each d.sidecars as s (s.code)}
					<li class="flex flex-wrap items-center gap-3 px-4 py-3 text-sm">
						<span class="min-w-0 flex-1"><span class="block truncate font-medium">{s.name}</span>{#if placements[s.code]}<span class="block truncate text-xs text-slate-500">Dilayani node: {placements[s.code]}</span>{/if}</span>
						<span class="font-mono text-xs text-slate-500">{s.status === "REMOTE" ? "remote" : `127.0.0.1:${s.port}`}</span>
						<span class="w-16 text-right text-xs text-slate-500">{s.status === "REMOTE" ? "—" : `${s.mem} MB`}</span>
						<StatusBadge value={s.status} label={s.status === "RUNNING" ? "Berjalan" : s.status === "REMOTE" ? "Node lain" : "Gagal start"} tone={s.status === "RUNNING" ? "success" : s.status === "REMOTE" ? "info" : "danger"} />
						<Button size="sm" variant="ghost" onclick={() => openPlacement(s.code)}>Penempatan</Button>
					</li>
				{/each}
			</ul>
			{#if d.sidecars.some((s) => s.status === "FAILED")}<div class="border-t border-slate-100 p-4"><Banner tone="danger" title="Ada modul gagal start">Unduhan binary gagal verifikasi SHA-256. Aktivasi tetap tersimpan; unduh ulang lalu restart.</Banner></div>{/if}
		</section>
		<section class="mt-4 grid gap-4 md:grid-cols-2">
			<div class="rounded-lg border border-slate-200 bg-white p-4 text-sm"><h2 class="font-semibold">Cadangan basis data</h2><p class="mt-1 text-slate-600">Terakhir: {dateTimeId(backupAt)} ({relative(backupAt)}) · disimpan 14 hari.</p><div class="mt-3"><Button icon="database" onclick={async () => { const r = await perform(() => new Date().toISOString(), { success: "Cadangan dibuat (pg_dump terenkripsi)." }); if (r.ok) backupAt = r.value; }}>Cadangkan sekarang</Button></div></div>
			<div class="rounded-lg border border-slate-200 bg-white p-4 text-sm"><h2 class="font-semibold">Versi</h2><dl class="mt-1 space-y-1 text-slate-600"><div class="flex justify-between"><dt>Edutren</dt><dd>2026.12.1</dd></div><div class="flex justify-between"><dt>Migrasi terakhir</dt><dd class="font-mono text-xs">20261210000023_user_nik</dd></div><div class="flex justify-between"><dt>Sistem operasi</dt><dd>Ubuntu 24.04 LTS (systemd)</dd></div></dl></div>
		</section>
	{/snippet}
</QueryView>

<Dialog open={!!editing} title="Penempatan modul" description={editing ? `edutren-mod-${editing.replace(/_/g, "-")}` : ""} size="sm" onClose={() => (editing = null)}>
	<label class="block text-sm"><span class="mb-1 block font-medium">URL dasar node (kosongkan = lokal)</span><input bind:value={draftUrl} placeholder="https://node2.contoh.or.id:8443" class="min-h-11 w-full rounded-md border px-3 font-mono {urlError ? 'border-rose-400' : 'border-slate-300'}" />{#if urlError}<span class="mt-1 block text-xs text-rose-700" role="alert">{urlError}</span>{/if}</label>
	<p class="mt-2 text-xs text-slate-500">Node lain harus menjalankan binary modul yang sama dan dapat dihubungi gateway melalui HTTPS (identitas Ed25519).</p>
	{#snippet footer()}<Button onclick={() => (editing = null)}>Batal</Button><Button variant="primary" onclick={savePlacement}>Simpan</Button>{/snippet}
</Dialog>
