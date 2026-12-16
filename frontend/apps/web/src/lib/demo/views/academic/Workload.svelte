<script lang="ts">
	// Beban mengajar: JP tatap muka dari penugasan + ekuivalen JP tugas tambahan (wakasek, wali kelas, …).
	// Acuan beban kerja guru minimal 24 JP/minggu (PP 74/2008 jo. PP 19/2017); batas atas 40 JP.
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const MIN = 24;
	const MAX = 40;
	let onlyShort = $state(false);

	interface Load {
		employee: Row;
		teaching: number;
		extra: number;
		total: number;
		positions: string[];
		groups: number;
	}

	const query = createQuery((): Load[] => {
		if (!demo.can(["ACADEMIC_READ", "HR_READ"])) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		const assignments = scoped("edu_teaching_assignments", (a) => a.status === "ACTIVE");
		const positions = scoped("hr_position_assignments", (p) => p.status === "ACTIVE");
		return scoped("mod_employees", (e) => e.status === "ACTIVE" && /Guru|Ustadz|Wakasek|Kepala Sekolah/.test(String(e.position)))
			.map((employee) => {
				const mine = assignments.filter((a) => a.employee_id === employee.id);
				const teaching = mine.reduce((n, a) => n + Number(a.weekly_hours), 0);
				const held = positions.filter((p) => p.employee_id === employee.id).map((p) => db.get("hr_positions", p.position_id)).filter((p): p is Row => !!p);
				const extra = held.reduce((n, p) => n + Number(p.equivalent_hours ?? 0), 0);
				return { employee, teaching, extra, total: teaching + extra, positions: held.map((p) => String(p.name)), groups: new Set(mine.map((a) => a.study_group_id)).size };
			})
			.filter((l) => !onlyShort || l.total < MIN)
			.sort((a, b) => a.total - b.total);
	}, { isEmpty: (rows) => rows.length === 0 });
</script>

<PageHeader title={view.label} description="JP tatap muka dari penugasan mengajar ditambah ekuivalen JP tugas tambahan. Target minimal {MIN} JP per minggu." icon="bar-chart" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<label class="flex min-h-11 items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm"><input type="checkbox" bind:checked={onlyShort} class="size-4 accent-teal-700" />Hanya yang kurang dari {MIN} JP</label><Button href="/demo/admin/modules/{module.code}/penugasan/baru" variant="primary" icon="plus">Tugaskan guru</Button>{/snippet}
</PageHeader>

<QueryView {query} skeleton="table" emptyTitle="Semua guru memenuhi beban" emptyDescription="Tidak ada guru dengan beban di bawah {MIN} JP.">
	{#snippet children(loads)}
		<div class="mb-4 grid gap-3 sm:grid-cols-3">
			<StatCard label="Kurang dari {MIN} JP" value={String(loads.filter((l) => l.total < MIN).length)} tone="warning" icon="alert" hint="Perlu tambahan penugasan/tugas tambahan" />
			<StatCard label="Sesuai ({MIN}–{MAX} JP)" value={String(loads.filter((l) => l.total >= MIN && l.total <= MAX).length)} tone="success" icon="check-circle" />
			<StatCard label="Lebih dari {MAX} JP" value={String(loads.filter((l) => l.total > MAX).length)} tone="danger" icon="x-circle" />
		</div>
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each loads as l (l.employee.id)}
				{@const pct = Math.min(100, Math.round((l.total / MAX) * 100))}
				<li class="grid gap-2 px-3 py-3 sm:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)_auto] sm:items-center sm:px-4">
					<a href="/demo/admin/modules/employees/pegawai/{l.employee.id}" class="min-w-0"><span class="block truncate text-sm font-medium text-slate-900 hover:text-teal-800">{l.employee.full_name}</span><span class="block truncate text-xs text-slate-500">{l.employee.position}{l.positions.length ? ` · ${l.positions.join(", ")}` : ""}</span></a>
					<div class="min-w-0">
						<div class="relative h-2.5 rounded-full bg-slate-100" role="img" aria-label="{l.total} dari {MAX} JP">
							<div class="absolute inset-y-0 left-0 rounded-full {l.total < MIN ? 'bg-amber-500' : l.total > MAX ? 'bg-rose-500' : 'bg-emerald-500'}" style="width: {pct}%"></div>
							<div class="absolute inset-y-[-3px] w-0.5 bg-slate-500" style="left: {(MIN / MAX) * 100}%" title="Minimal {MIN} JP"></div>
						</div>
						<p class="mt-1 text-xs text-slate-500">{l.teaching} JP mengajar ({l.groups} rombel){l.extra ? ` + ${l.extra} JP tugas tambahan` : ""}</p>
					</div>
					<p class="text-right text-sm font-semibold tabular-nums {l.total < MIN ? 'text-amber-800' : l.total > MAX ? 'text-rose-700' : 'text-emerald-800'}">{l.total} JP</p>
				</li>
			{/each}
		</ul>
		<div class="mt-3"><Banner tone="info">Ekuivalen JP tugas tambahan diambil dari menu Jabatan & tugas tambahan (mis. wakasek 12 JP, kepala perpustakaan 12 JP, wali kelas 2 JP).</Banner></div>
	{/snippet}
</QueryView>
