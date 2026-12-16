<script lang="ts">
	// Dasbor sinkron PDDIKTI: konfigurasi bridge, pre-flight bertahap, job terakhir, galat per baris.
	import { dateTimeId, relative } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { titleOf } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let running = $state<Row | null>(null);
	let checks = $state<{ label: string; state: "wait" | "run" | "ok" | "fail"; note?: string }[]>([]);
	let direction = $state<"PUSH" | "PULL">("PUSH");

	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Konektor PDDIKTI hanya untuk admin (MANAGE).");
		return { configs: db.all("pddikti_sync_configs"), jobs: [...db.all("pddikti_sync_jobs")].sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))) };
	});

	async function start(config: Row) {
		running = config;
		const steps = ["Token bridge valid dan belum kedaluwarsa", "Koneksi ke feeder (HTTPS, sertifikat)", "Semester aktif cocok (20261)", "NIK mahasiswa lengkap & unik", "Kode mata kuliah terdaftar"];
		checks = steps.map((label) => ({ label, state: "wait" as const }));
		for (let i = 0; i < steps.length; i++) {
			checks = checks.map((c, j) => (j === i ? { ...c, state: "run" } : c));
			await new Promise((r) => setTimeout(r, 400));
			const fail = !config.is_active && i === 1;
			checks = checks.map((c, j) => (j === i ? { ...c, state: fail ? "fail" : "ok", note: fail ? "Konfigurasi nonaktif; aktifkan lebih dulu." : i === 3 ? "2 mahasiswa tanpa NIK dilewati" : undefined } : c));
			if (fail) return;
		}
	}

	async function queue() {
		if (!running) return;
		const cfg = running;
		await perform(() => db.insert("pddikti_sync_jobs", { config_id: cfg.id, direction, status: "QUEUED", preflight_passed: true, total_rows: 0, error_rows: 0, errors: [], started_at: null, finished_at: null, payload: { semester: "20261" }, transport_status: "PENDING", transport_attempts: 0, last_error: null }), { success: "Job masuk antrean; worker menjalankan dalam beberapa detik." });
		running = null;
	}
</script>

<PageHeader title={view.label} description="Kirim (push) data mahasiswa, nilai, dan dosen ke Neo Feeder / EMIS; tarik (pull) referensi. Pre-flight wajib lolos sebelum kirim." icon="activity" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button href="/demo/admin/modules/pddikti_connector/konfigurasi" icon="settings">Konfigurasi</Button>{/snippet}
</PageHeader>

<QueryView {query} skeleton="stats">
	{#snippet children(d)}
		<div class="grid gap-3 sm:grid-cols-4">
			<StatCard label="Job berhasil" value={String(d.jobs.filter((j) => j.status === "SUCCESS").length)} tone="success" icon="check-circle" />
			<StatCard label="Gagal" value={String(d.jobs.filter((j) => j.status === "FAILED").length)} tone="danger" icon="x-circle" />
			<StatCard label="Antre / berjalan" value={String(d.jobs.filter((j) => j.status === "QUEUED" || j.status === "RUNNING").length)} tone="info" icon="clock" />
			<StatCard label="Baris galat" value={String(d.jobs.reduce((s, j) => s + Number(j.error_rows), 0))} tone="warning" icon="alert" />
		</div>
		<div class="mt-4 grid gap-4 lg:grid-cols-[22rem_1fr]">
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Konfigurasi bridge</h2>
				<ul class="mt-2 space-y-2">
					{#each d.configs as c (c.id)}
						<li class="rounded-md border border-slate-200 p-3 text-sm">
							<div class="flex items-center justify-between"><span class="font-medium capitalize">{c.entity}</span><StatusBadge value={c.is_active ? "ACTIVE" : "INACTIVE"} /></div>
							<p class="truncate text-xs text-slate-500">{enumLabel(c.feeder_mode)} · {c.endpoint_url}</p>
							<div class="mt-2"><Button size="sm" variant="subtle" icon="play" onclick={() => start(c)}>Pre-flight & sinkron</Button></div>
						</li>
					{/each}
				</ul>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Job terakhir</h2>
				<ul class="mt-2 divide-y divide-slate-100">
					{#each d.jobs.slice(0, 10) as j (j.id)}
						<li class="flex flex-wrap items-center gap-3 py-2.5 text-sm">
							<Icon name={j.direction === "PUSH" ? "upload" : "download"} size={16} class="text-slate-500" />
							<a href="/demo/admin/modules/pddikti_connector/job/{j.id}" class="min-w-0 flex-1 truncate text-teal-800 hover:underline">{titleOf("pddikti_sync_jobs", j)}</a>
							<span class="text-xs text-slate-500">{j.total_rows} baris{Number(j.error_rows) ? ` · ${j.error_rows} galat` : ""} · {relative(j.created_at)}</span>
							<StatusBadge value={j.status} />
						</li>
					{/each}
				</ul>
				{#if d.jobs.some((j) => j.status === "FAILED")}<div class="mt-3"><Banner tone="danger" title="Ada job gagal">{d.jobs.find((j) => j.status === "FAILED")?.last_error}. Buka job untuk melihat baris bermasalah lalu tekan Ulangi.</Banner></div>{/if}
			</section>
		</div>
	{/snippet}
</QueryView>

<Dialog open={!!running} title="Pre-flight sinkron" description={running ? `${String(running.entity)} · ${dateTimeId(new Date().toISOString())}` : ""} onClose={() => (running = null)}>
	<ol class="space-y-2">
		{#each checks as c}
			<li class="flex items-start gap-2 text-sm">
				<span class="mt-0.5 grid size-5 place-items-center rounded-full {c.state === 'ok' ? 'bg-emerald-100 text-emerald-700' : c.state === 'fail' ? 'bg-rose-100 text-rose-700' : c.state === 'run' ? 'animate-pulse bg-sky-100 text-sky-700' : 'bg-slate-100 text-slate-400'}"><Icon name={c.state === "ok" ? "check" : c.state === "fail" ? "x" : "dot"} size={13} /></span>
				<span><span class="text-slate-900">{c.label}</span>{#if c.note}<span class="block text-xs text-slate-500">{c.note}</span>{/if}</span>
			</li>
		{/each}
	</ol>
	{#if checks.length && checks.every((c) => c.state === "ok")}
		<fieldset class="mt-4"><legend class="mb-1 text-sm font-medium">Arah</legend><div class="flex gap-2">{#each [["PUSH", "Kirim ke feeder"], ["PULL", "Tarik dari feeder"]] as [v, l]}<label class="flex min-h-11 items-center gap-2 rounded-md border px-3 text-sm {direction === v ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="dir" checked={direction === v} onchange={() => (direction = v as "PUSH")} class="accent-teal-700" />{l}</label>{/each}</div></fieldset>
	{/if}
	{#snippet footer()}
		<Button onclick={() => (running = null)}>Tutup</Button>
		<Button variant="primary" icon="play" reason={checks.some((c) => c.state === "fail") ? "Pre-flight gagal." : checks.every((c) => c.state === "ok") ? null : "Menunggu pre-flight selesai."} onclick={queue}>Jalankan sinkron</Button>
	{/snippet}
</Dialog>
