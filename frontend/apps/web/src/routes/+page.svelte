<script lang="ts">
	// Beranda Postren:
	// - Bila sudah masuk: Beranda eksekutif persis `/demo/admin` (`lib/demo/pages/admin/Home.svelte`)
	//   memuat kartu Peran Anda, Antrean Kerja langsung dari API, Ringkasan per Lembaga (untuk Yayasan),
	//   StatCard metrik nyata, DonutChart status tagihan, daftar Persetujuan menunggu, dan Aktivitas terbaru.
	// - Bila belum masuk: Gerbang utama Postren bersih selaras `/demo`.
	import { type InstitutionDto } from "@postren/api-client";
	import { dayDateId, num, rupiah, rupiahShort } from "../lib/demo/core/format";
	import { enumLabel } from "../lib/demo/core/labels";
	import { roleByCode } from "../lib/demo/core/permissions";
	import type { Tone } from "../lib/demo/core/types";
	import { MODULES, moduleByCode } from "../lib/demo/modules/registry";
	import Button from "../lib/demo/ui/Button.svelte";
	import DonutChart from "../lib/demo/ui/DonutChart.svelte";
	import Icon from "../lib/demo/ui/Icon.svelte";
	import PageHeader from "../lib/demo/ui/PageHeader.svelte";
	import StatCard from "../lib/demo/ui/StatCard.svelte";
	import StatusBadge from "../lib/demo/ui/StatusBadge.svelte";
	import { session } from "#lib";

	interface WorkItem {
		href: string;
		icon: string;
		tone: Tone;
		label: string;
		count: number;
	}

	let loading = $state(false);
	let studentTotal = $state(0);
	let activeStudents = $state(0);
	let activeEmployees = $state(0);
	let outstandingMinor = $state(0);
	let outstandingCount = $state(0);
	let walletMinor = $state(0);
	let invoiceBreakdown = $state<{ s: string; n: number }[]>([]);
	let pendingApprovals = $state<Record<string, unknown>[]>([]);
	let approvalPendingCount = $state(0);
	let auditLogs = $state<Record<string, unknown>[]>([]);
	let workItems = $state<WorkItem[]>([]);
	let foundationUnits = $state<InstitutionDto[]>([]);

	const viewCount = MODULES.reduce((n, m) => n + m.views.length, 0);
	const roleCode = $derived(session.activeContext?.role_code ?? (session.isSuperadmin ? "FOUNDATION_ADMIN" : "STAFF"));
	const role = $derived(roleByCode(roleCode));
	const firstName = $derived((session.userName ?? "Pengguna").split(/[\s,]+/)[0] ?? "Pengguna");
	const todayLabel = $derived(dayDateId(new Date()));
	const hasMod = (code: string) => session.enabledModules.includes(code);

	async function fetchList(url: string): Promise<Record<string, unknown>[]> {
		try {
			const res = await fetch(url, { credentials: "same-origin" });
			if (!res.ok) return [];
			const json = await res.json();
			const raw = json.data?.items ?? json.data ?? [];
			return Array.isArray(raw) ? raw : [];
		} catch {
			return [];
		}
	}

	async function loadDashboard() {
		if (!session.authenticated || !session.activeContext) return;
		loading = true;
		try {
			const tasks: WorkItem[] = [];
			const promises: Promise<void>[] = [];

			// Satu permintaan agregasi menggantikan 8 daftar penuh (masing-masing 200 baris).
			// Bila modulnya tidak aktif, server mengembalikan `null` untuk bagian itu.
			type Summary = {
				students?: { total: number; active: number; ppdb_submitted: number } | null;
				employees?: { active: number; pending_sk: number } | null;
				invoicing?: {
					unpaid_count: number;
					outstanding_minor: number;
					by_status: { status: string; count: number }[];
				} | null;
				wallet?: { balance_total_minor: number } | null;
				approvals?: { pending: number } | null;
				letters?: { open: number } | null;
				leave?: { pending: number } | null;
			};
			promises.push(
				fetch("/api/v1/dashboard", { credentials: "same-origin" })
					.then(async (res) => (res.ok ? ((await res.json()).data as Summary) : null))
					.then((summary) => {
						if (!summary) return;
						if (summary.students) {
							studentTotal = summary.students.total;
							activeStudents = summary.students.active;
							if (summary.students.ppdb_submitted > 0) {
								tasks.push({
									href: "/modules/students/ppdb-pendaftar",
									icon: "user-plus",
									tone: "info",
									label: "Pendaftar baru perlu diverifikasi",
									count: summary.students.ppdb_submitted,
								});
							}
						} else {
							studentTotal = 0;
							activeStudents = 0;
						}
						if (summary.employees) {
							activeEmployees = summary.employees.active;
							if (summary.employees.pending_sk > 0) {
								tasks.push({
									href: "/modules/employees/pegawai",
									icon: "file-signature",
									tone: "info",
									label: "Pegawai menunggu penerbitan SK",
									count: summary.employees.pending_sk,
								});
							}
						} else {
							activeEmployees = 0;
						}
						if (summary.invoicing) {
							outstandingCount = summary.invoicing.unpaid_count;
							outstandingMinor = summary.invoicing.outstanding_minor;
							invoiceBreakdown = summary.invoicing.by_status.map((row) => ({
								s: row.status,
								n: row.count,
							}));
							if (summary.invoicing.unpaid_count > 0) {
								tasks.push({
									href: "/modules/invoicing/tagihan",
									icon: "receipt",
									tone: "warning",
									label: "Tagihan belum lunas",
									count: summary.invoicing.unpaid_count,
								});
							}
						} else {
							outstandingCount = 0;
							outstandingMinor = 0;
							invoiceBreakdown = [];
						}
						walletMinor = summary.wallet?.balance_total_minor ?? 0;
						approvalPendingCount = summary.approvals?.pending ?? 0;
						if (approvalPendingCount > 0) {
							tasks.push({
								href: "/modules/approvals/kotak-masuk",
								icon: "inbox",
								tone: "danger",
								label: "Persetujuan menunggu keputusan",
								count: approvalPendingCount,
							});
						}
						if ((summary.letters?.open ?? 0) > 0) {
							tasks.push({
								href: "/modules/letters/ajuan",
								icon: "file-signature",
								tone: "warning",
								label: "Ajuan surat belum selesai diproses",
								count: summary.letters?.open ?? 0,
							});
						}
						if ((summary.leave?.pending ?? 0) > 0) {
							tasks.push({
								href: "/modules/time_off/permohonan",
								icon: "calendar-off",
								tone: "info",
								label: "Permohonan cuti menunggu keputusan",
								count: summary.leave?.pending ?? 0,
							});
						}
					})
					.catch(() => {
						// Ringkasan opsional: beranda tetap tampil tanpa angka.
					}),
			);

			// Daftar ringkas (maks 5) memakai parameter `limit` agar tidak menarik 200 baris.
			if (hasMod("approvals")) {
				promises.push(
					fetchList("/api/v1/approvals?limit=5").then((rows) => {
						pendingApprovals = rows.filter((r) => r.status === "PENDING");
					}),
				);
			} else {
				pendingApprovals = [];
			}

			if (session.isSuperadmin || roleCode.includes("ADMIN")) {
				promises.push(
					fetchList("/api/v1/audit-logs?limit=7").then((rows) => {
						auditLogs = rows;
					}),
				);
			} else {
				auditLogs = [];
			}

			if (session.activeContext.scope_type === "FOUNDATION" && session.activeContext.foundation_id) {
				const fid = session.activeContext.foundation_id;
				promises.push(
					session.client
						.listFoundationInstitutions(fid)
						.then((units) => {
							foundationUnits = units;
						})
						.catch(() => {
							foundationUnits = [];
						}),
				);
			} else {
				foundationUnits = [];
			}

			await Promise.all(promises);
			const rank: Record<string, number> = { danger: 0, warning: 1, info: 2 };
			workItems = tasks.sort((a, b) => (rank[a.tone] ?? 3) - (rank[b.tone] ?? 3) || b.count - a.count);
		} finally {
			loading = false;
		}
	}

	async function switchUnit(institutionId: string) {
		const target = session.availableContexts.find((c) => c.institution_id === institutionId);
		if (target) {
			await session.switchContext(target.id);
		}
	}

	$effect(() => {
		if (session.authenticated && session.activeContext?.id) {
			void loadDashboard();
		}
	});
</script>

<svelte:head>
	<title>Postren · ERP Modular Yayasan &amp; Lembaga Pendidikan</title>
</svelte:head>

{#if session.authenticated && session.activeContext}
	<PageHeader
		title="Assalamu'alaikum, {firstName}"
		description="{todayLabel} · {role.label} · {session.activeContext.workspace_name}"
	>
		{#snippet actions()}
			{#if hasMod("academic")}
				<Button icon="file-text" href="/reports">Periode rapor</Button>
			{/if}
			{#if hasMod("pos")}
				<Button variant="primary" icon="cart" href="/modules/pos/kasir">Buka kasir</Button>
			{/if}
			{#if hasMod("students") && session.activeContext?.scope_type === "INSTITUTION"}
				<Button variant="primary" icon="plus" href="/modules/students/siswa">
					Tambah {session.terms.student.toLowerCase()}
				</Button>
			{/if}
		{/snippet}
	</PageHeader>

	<div class="grid gap-4 lg:grid-cols-3">
		<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-1">
			<p class="text-xs font-medium tracking-wide text-slate-500 uppercase">Peran Anda</p>
			<h2 class="mt-0.5 text-base font-semibold text-slate-900">{role.label}</h2>
			<p class="mt-1 text-sm text-slate-600">{role.description}</p>
			{#if role.duties?.length}
				<ul class="mt-3 space-y-1.5 text-sm">
					{#each role.duties as duty (duty)}
						<li class="flex gap-2">
							<Icon name="check" size={16} class="mt-0.5 shrink-0 text-emerald-600" />{duty}
						</li>
					{/each}
				</ul>
			{/if}
			{#if role.limits?.length}
				<ul class="mt-2 space-y-1.5 text-sm text-slate-600">
					{#each role.limits as limit (limit)}
						<li class="flex gap-2">
							<Icon name="lock" size={16} class="mt-0.5 shrink-0 text-slate-400" />{limit}
						</li>
					{/each}
				</ul>
			{/if}
			{#if role.modules?.length}
				<div class="mt-3 flex flex-wrap gap-1.5">
					{#each role.modules.filter((m) => hasMod(m)) as m (m)}
						<a
							href="/modules/{m}"
							class="rounded-full border border-slate-200 bg-slate-50 px-2.5 py-1 text-xs text-slate-700 hover:bg-white"
						>
							{moduleByCode(m)?.label ?? m}
						</a>
					{/each}
				</div>
			{/if}
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
			<div class="flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Antrean kerja</h2>
				<span class="text-xs text-slate-500">
					{loading ? "Memuat…" : `${workItems.length} jenis pekerjaan`}
				</span>
			</div>
			{#if workItems.length > 0}
				<ul class="mt-3 grid gap-2 sm:grid-cols-2">
					{#each workItems as item (item.href + item.label)}
						<li>
							<a
								href={item.href}
								class="flex items-center gap-3 rounded-md border border-slate-200 p-2.5 text-sm hover:bg-slate-50"
							>
								<span
									class="grid size-9 shrink-0 place-items-center rounded-md {item.tone === 'danger'
										? 'bg-rose-50 text-rose-700'
										: item.tone === 'warning'
											? 'bg-amber-50 text-amber-800'
											: 'bg-sky-50 text-sky-800'}"
								>
									<Icon name={item.icon} size={17} />
								</span>
								<span class="min-w-0 flex-1">{item.label}</span>
								<span class="text-base font-semibold tabular-nums">{item.count}</span>
							</a>
						</li>
					{/each}
				</ul>
			{:else}
				<p class="mt-3 rounded-md bg-emerald-50 p-3 text-sm text-emerald-800">
					Tidak ada pekerjaan tertunda untuk peran ini di {session.activeContext.workspace_name}.
				</p>
			{/if}
		</section>
	</div>

	{#if session.activeContext.scope_type === "FOUNDATION" && foundationUnits.length > 0}
		<section class="mt-5 rounded-lg border border-slate-200 bg-white p-4">
			<div class="flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Ringkasan per lembaga</h2>
				<a href="/onboarding" class="text-xs font-medium text-teal-800 hover:underline">Kelola unit</a>
			</div>
			<div class="mt-2 overflow-x-auto">
				<table class="w-full min-w-[600px] text-sm">
					<thead class="text-left text-xs text-slate-600">
						<tr>
							<th class="py-2 pr-2">Lembaga</th>
							<th class="px-2 py-2">Rumpun</th>
							<th class="px-2 py-2">Identitas</th>
							<th class="px-2 py-2">Kalender</th>
							<th class="py-2 pl-2 text-right"><span class="sr-only">Aksi</span></th>
						</tr>
					</thead>
					<tbody>
						{#each foundationUnits as u (u.id)}
							{@const ident = [
								u.npsn ? `NPSN ${u.npsn}` : "",
								u.nsm ? `NSM ${u.nsm}` : "",
								u.nspp ? `NSPP ${u.nspp}` : "",
								u.nsmd ? `NSMD ${u.nsmd}` : "",
							]
								.filter(Boolean)
								.join(" · ")}
							{@const canOpen = session.availableContexts.some((c) => c.institution_id === u.id)}
							<tr class="border-t border-slate-100">
								<td class="py-2 pr-2">
									<span class="font-medium text-slate-900">{u.name}</span>
									<span class="block text-xs text-slate-500">
										{u.code} · {u.governance_mode === "MANAGED" ? "dikelola yayasan" : "afiliasi"}
									</span>
								</td>
								<td class="px-2 py-2 text-xs text-slate-700">
									{u.category}{u.diniyah_type ? ` (${u.diniyah_type})` : ""}
								</td>
								<td class="px-2 py-2 font-mono text-xs text-slate-600">{ident || "-"}</td>
								<td class="px-2 py-2 text-xs text-slate-600">{u.calendar === "HIJRI" ? "Hijriah" : "Masehi"}</td>
								<td class="py-2 pl-2 text-right">
									{#if canOpen}
										<Button size="sm" onclick={() => void switchUnit(u.id)}>Buka</Button>
									{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		</section>
	{/if}

	<div class="mt-5 grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
		{#if hasMod("students")}
			<StatCard
				label="{session.terms.student} aktif"
				value={num(activeStudents)}
				icon="graduation"
				tone="accent"
				href="/modules/students/siswa"
				hint="dari {num(studentTotal)} terdaftar"
			/>
		{/if}
		{#if hasMod("employees")}
			<StatCard
				label="Pegawai aktif"
				value={num(activeEmployees)}
				icon="users"
				tone="info"
				href="/modules/employees/pegawai"
			/>
		{/if}
		{#if hasMod("invoicing")}
			<StatCard
				label="Tagihan belum lunas"
				value={rupiahShort(outstandingMinor)}
				icon="receipt"
				tone="warning"
				href="/modules/invoicing/tagihan"
				hint="{outstandingCount} tagihan"
			/>
		{/if}
		{#if hasMod("approvals")}
			<StatCard
				label="Persetujuan menunggu"
				value={String(approvalPendingCount)}
				icon="inbox"
				tone={approvalPendingCount ? "danger" : "success"}
				href="/modules/approvals/kotak-masuk"
			/>
		{/if}
		{#if hasMod("wallet")}
			<StatCard
				label="Dana titipan dompet"
				value={rupiahShort(walletMinor)}
				icon="wallet"
				tone="neutral"
				href="/modules/wallet/dompet"
				hint="liabilitas"
			/>
		{/if}
		<StatCard
			label="Modul aktif"
			value="{session.enabledModules.length} / {MODULES.length}"
			icon="box"
			tone="info"
			href="/apps"
			hint="katalog modul"
		/>
	</div>

	<div class="mt-5 grid gap-4 lg:grid-cols-3">
		{#if hasMod("invoicing") && invoiceBreakdown.some((x) => x.n > 0)}
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold text-slate-900">Komposisi status tagihan</h2>
				<div class="mt-4">
					<DonutChart
						title="Status tagihan"
						center={String(invoiceBreakdown.reduce((s, x) => s + x.n, 0))}
						centerLabel="tagihan"
						data={invoiceBreakdown.map((x) => ({
							label: enumLabel(x.s),
							value: x.n,
							color: x.s === "PAID" ? "#059669" : x.s === "PARTIAL" ? "#f59e0b" : "#e11d48",
						}))}
					/>
				</div>
			</section>
		{/if}

		{#if hasMod("approvals")}
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<div class="flex items-center justify-between">
					<h2 class="text-sm font-semibold text-slate-900">Menunggu keputusan Anda</h2>
					<a href="/modules/approvals/kotak-masuk" class="text-sm text-teal-800 hover:underline">Semua</a>
				</div>
				<ul class="mt-3 divide-y divide-slate-100">
					{#each pendingApprovals.slice(0, 5) as r, idx (r.id ?? idx)}
						<li class="flex items-center gap-3 py-2.5 text-sm">
							<div class="min-w-0 flex-1">
								<p class="truncate font-medium text-slate-900">
									{r.title ?? `${moduleByCode(String(r.module_code ?? ""))?.label ?? r.module_code ?? "Permintaan"}`}
								</p>
								<p class="text-xs text-slate-500">
									{moduleByCode(String(r.module_code ?? ""))?.label ?? r.module_code ?? "Inti"}
									{#if r.stage} · {r.stage}{/if}
								</p>
							</div>
							<StatusBadge value={r.status ?? "PENDING"} />
						</li>
					{:else}
						<li class="py-6 text-center text-sm text-slate-600">Tidak ada permintaan menunggu.</li>
					{/each}
				</ul>
			</section>
		{/if}

		{#if session.isSuperadmin || roleCode.includes("ADMIN")}
			<section class="rounded-lg border border-slate-200 bg-white p-4 {hasMod('invoicing') && invoiceBreakdown.some((x) => x.n > 0) ? '' : 'lg:col-span-2'}">
				<div class="flex items-center justify-between">
					<h2 class="text-sm font-semibold text-slate-900">Aktivitas terbaru</h2>
					<a href="/audit" class="text-sm text-teal-800 hover:underline">Log audit</a>
				</div>
				<ul class="mt-3 divide-y divide-slate-100 text-sm">
					{#each auditLogs.slice(0, 6) as log, idx (log.id ?? idx)}
						<li class="flex items-center justify-between gap-3 py-2">
							<div class="min-w-0">
								<p class="truncate font-medium text-slate-900">{log.action}</p>
								<p class="truncate text-xs text-slate-500">
									{moduleByCode(String(log.module_code ?? ""))?.label ?? log.module_code ?? "Inti"}
									{#if log.entity} · {log.entity}{/if}
								</p>
							</div>
							<span class="shrink-0 text-xs text-slate-500">
								{log.created_at ? new Date(String(log.created_at)).toLocaleTimeString("id-ID", { hour: "2-digit", minute: "2-digit" }) : ""}
							</span>
						</li>
					{:else}
						<li class="py-6 text-center text-sm text-slate-600">Belum ada aktivitas tercatat.</li>
					{/each}
				</ul>
			</section>
		{/if}
	</div>

	{#if hasMod("invoicing") && outstandingMinor > 0}
		<p class="mt-4 text-xs text-slate-500">
			Total piutang {session.activeContext.workspace_name}: {rupiah(outstandingMinor)}.
		</p>
	{/if}
{:else if session.authenticated}
	<PageHeader
		title="Assalamu'alaikum, {firstName}"
		description="Akun Anda sudah aktif, tetapi belum memiliki ruang kerja yang dipilih."
	>
		{#snippet actions()}
			<Button variant="primary" icon="building" href="/onboarding">Buat atau pilih ruang kerja</Button>
		{/snippet}
	</PageHeader>
{:else}
	<div class="min-h-svh bg-slate-50 text-slate-900">
		<header class="border-b border-slate-200 bg-white">
			<div class="mx-auto flex max-w-6xl items-center justify-between gap-3 px-4 py-3">
				<a href="/" class="text-xl font-bold tracking-tight text-teal-800">Postren</a>
				<nav class="flex items-center gap-2 text-sm" aria-label="Akses cepat">
					<a href="/public" class="rounded-md px-3 py-2 text-slate-700 hover:bg-slate-100">Situs publik</a>
					<a href="/activate" class="hidden min-h-10 items-center rounded-md border border-slate-300 bg-white px-3 font-medium text-slate-800 hover:bg-slate-50 sm:inline-flex">Aktivasi</a>
					<a href="/login" class="inline-flex min-h-10 items-center rounded-md bg-teal-700 px-4 font-semibold text-white hover:bg-teal-800">Masuk</a>
				</nav>
			</div>
		</header>

		<main class="mx-auto max-w-6xl px-4 py-10 sm:py-14">
			<p class="text-sm font-semibold text-teal-800">Postren · Platform ERP Pendidikan Modular</p>
			<h1 class="mt-2 text-3xl font-semibold tracking-tight text-slate-900 sm:text-4xl">
				Operasional Yayasan, Sekolah, Pesantren, Diniyah, Kursus, dan Perguruan Tinggi
			</h1>
			<p class="mt-3 max-w-3xl text-sm leading-relaxed text-slate-600">
				Satu identitas NIK lintas lembaga dengan modul yang dipasang sesuai kebutuhan: akademik, kepesantrenan, keuangan, dompet nontunai, koperasi, SDM, persuratan bertanda tangan digital, hingga pelaporan tinggi.
			</p>

			<dl class="mt-6 grid max-w-xl grid-cols-3 gap-3 text-center">
				<div class="rounded-lg border border-slate-200 bg-white p-3">
					<dt class="text-xs text-slate-500">Modul siap pakai</dt>
					<dd class="text-xl font-semibold text-slate-900 tabular-nums">{MODULES.length}</dd>
				</div>
				<div class="rounded-lg border border-slate-200 bg-white p-3">
					<dt class="text-xs text-slate-500">Layar operasional</dt>
					<dd class="text-xl font-semibold text-slate-900 tabular-nums">{viewCount}</dd>
				</div>
				<div class="rounded-lg border border-slate-200 bg-white p-3">
					<dt class="text-xs text-slate-500">Rumpun lembaga</dt>
					<dd class="text-xl font-semibold text-slate-900 tabular-nums">5</dd>
				</div>
			</dl>

			<ul class="mt-8 grid gap-4 md:grid-cols-2 lg:grid-cols-3">
				<li>
					<a href="/login" class="group flex h-full flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
						<span class="grid size-11 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="settings" size={22} /></span>
						<h2 class="mt-4 text-lg font-semibold text-slate-900 group-hover:text-teal-800">Panel Admin &amp; Staf</h2>
						<p class="text-sm font-medium text-slate-700">Yayasan, Kepala Lembaga, TU, Bendahara, SDM, Kasir</p>
						<p class="mt-2 flex-1 text-sm text-slate-600">Kelola lembaga, pengguna, peran kustom, persetujuan CRUD berjenjang, nomor induk, dan seluruh modul aktif.</p>
						<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Masuk ke aplikasi <Icon name="arrow-right" size={15} /></span>
					</a>
				</li>
				<li>
					<a href="/login?next=/teacher" class="group flex h-full flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
						<span class="grid size-11 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="school" size={22} /></span>
						<h2 class="mt-4 text-lg font-semibold text-slate-900 group-hover:text-teal-800">Ruang Pengajar</h2>
						<p class="text-sm font-medium text-slate-700">Guru, Ustadz, Muhaffizh, Dosen, Instruktur</p>
						<p class="mt-2 flex-1 text-sm text-slate-600">Jadwal mengajar, presensi kelas, buku nilai, halaqah &amp; kitab, kelas daring, ujian CBT, rapor, cuti, dan klaim.</p>
						<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Buka ruang pengajar <Icon name="arrow-right" size={15} /></span>
					</a>
				</li>
				<li>
					<a href="/login?next=/student" class="group flex h-full flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
						<span class="grid size-11 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="graduation" size={22} /></span>
						<h2 class="mt-4 text-lg font-semibold text-slate-900 group-hover:text-teal-800">Portal Peserta Didik</h2>
						<p class="text-sm font-medium text-slate-700">Siswa, Santri, Mahasiswa, Peserta Kursus</p>
						<p class="mt-2 flex-1 text-sm text-slate-600">Tugas &amp; materi, ruang ujian, nilai, tahfidz, KRS/KHS, dompet nontunai, perpustakaan, e-vote, dan ajuan surat.</p>
						<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Buka portal peserta didik <Icon name="arrow-right" size={15} /></span>
					</a>
				</li>
				<li>
					<a href="/login?next=/guardian" class="group flex h-full flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
						<span class="grid size-11 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="users" size={22} /></span>
						<h2 class="mt-4 text-lg font-semibold text-slate-900 group-hover:text-teal-800">Portal Wali</h2>
						<p class="text-sm font-medium text-slate-700">Orang tua &amp; wali lintas lembaga</p>
						<p class="mt-2 flex-1 text-sm text-slate-600">Pantau semua anak dalam satu akun: tagihan &amp; pembayaran, uang saku, kehadiran, nilai, izin pulang, dan jadwal sambang.</p>
						<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Buka portal wali <Icon name="arrow-right" size={15} /></span>
					</a>
				</li>
				<li>
					<a href="/public" class="group flex h-full flex-col rounded-xl border border-slate-200 bg-white p-5 transition-colors hover:border-teal-400">
						<span class="grid size-11 place-items-center rounded-lg bg-teal-50 text-teal-800"><Icon name="globe" size={22} /></span>
						<h2 class="mt-4 text-lg font-semibold text-slate-900 group-hover:text-teal-800">Situs Publik Lembaga</h2>
						<p class="text-sm font-medium text-slate-700">Pengunjung &amp; calon peserta didik</p>
						<p class="mt-2 flex-1 text-sm text-slate-600">Berita lembaga, pendaftaran PPDB/PMB daring, verifikasi tanda tangan QR dokumen, repositori ilmiah, jurnal, dan lowongan.</p>
						<span class="mt-4 inline-flex items-center gap-1 text-sm font-medium text-teal-800">Kunjungi situs publik <Icon name="arrow-right" size={15} /></span>
					</a>
				</li>
				<li>
					<div class="flex h-full flex-col rounded-xl border border-dashed border-slate-300 bg-white p-5">
						<span class="grid size-11 place-items-center rounded-lg bg-slate-100 text-slate-700"><Icon name="layers" size={22} /></span>
						<h2 class="mt-4 text-lg font-semibold text-slate-900">Akun &amp; Akses</h2>
						<ul class="mt-2 flex-1 space-y-1.5 text-sm">
							<li><a class="text-teal-800 hover:underline" href="/activate">Aktivasi akun undangan staf/wali</a></li>
							<li><a class="text-teal-800 hover:underline" href="/setup">Penyiapan awal instalasi baru</a></li>
						</ul>
					</div>
				</li>
			</ul>
		</main>
	</div>
{/if}
