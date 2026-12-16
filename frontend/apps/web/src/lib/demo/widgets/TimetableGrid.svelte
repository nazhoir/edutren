<script lang="ts">
	// Jadwal pekanan (hari × jam). Dipakai admin (per rombel/guru), guru, dan siswa.
	import { minutesToClock } from "../core/format";
	import { DAY_NAMES } from "../core/labels";
	import { schedulePatternLabel } from "../core/schedule";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { refLabel } from "../data/titles";

	interface Props {
		schedules: Row[];
		/** Tampilkan nama rombel (mode guru) atau nama guru (mode rombel). */
		show: "group" | "teacher";
		today?: number;
		highlightEmployee?: string;
		href?: (row: Row) => string | null;
	}

	const { schedules, show, today = 5, highlightEmployee, href }: Props = $props();
	const days = [1, 2, 3, 4, 5];
	const slots = $derived([...new Set(schedules.map((s) => `${s.starts_minute}-${s.ends_minute}`))].sort((a, b) => Number(a.split("-")[0]) - Number(b.split("-")[0])));
	const subs = $derived(db.all("edu_schedule_substitutions"));
	const colors = ["bg-teal-50 border-teal-200", "bg-sky-50 border-sky-200", "bg-amber-50 border-amber-200", "bg-violet-50 border-violet-200", "bg-rose-50 border-rose-200", "bg-emerald-50 border-emerald-200", "bg-orange-50 border-orange-200", "bg-indigo-50 border-indigo-200", "bg-lime-50 border-lime-200", "bg-cyan-50 border-cyan-200"];
	const subjects = $derived([...new Set(schedules.map((s) => String(s.subject)))]);
</script>

<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
	<table class="w-full min-w-[720px] table-fixed text-sm">
		<caption class="sr-only">Jadwal pekanan</caption>
		<thead class="bg-slate-50 text-xs font-semibold text-slate-600">
			<tr><th scope="col" class="w-24 px-2 py-2 text-left">Jam</th>{#each days as d}<th scope="col" class="px-2 py-2 text-left {d === today ? 'text-teal-800' : ''}">{DAY_NAMES[d]}{#if d === today} · hari ini{/if}</th>{/each}</tr>
		</thead>
		<tbody>
			{#each slots as slot (slot)}
				{@const [start, end] = slot.split("-").map(Number)}
				<tr class="border-t border-slate-100">
					<th scope="row" class="px-2 py-2 text-left align-top text-xs font-medium whitespace-nowrap text-slate-600 tabular-nums">{minutesToClock(start)}–{minutesToClock(end)}</th>
					{#each days as d}
						{@const items = schedules.filter((s) => Number(s.day_of_week) === d && Number(s.starts_minute) === start)}
						<td class="p-1 align-top {d === today ? 'bg-teal-50/30' : ''}">
							{#each items as s (s.id)}
								{@const sub = subs.find((x) => x.schedule_id === s.id && String(x.substitute_date) >= "2026-12-07")}
								{@const assign = s.assignment_id ? db.get("edu_teaching_assignments", s.assignment_id) : undefined}
								{@const pattern = schedulePatternLabel(s)}
								{@const link = href?.(s)}
								<svelte:element this={link ? "a" : "div"} href={link} class="{items.length > 1 ? 'mb-1 last:mb-0 ' : ''}block rounded-md border px-2 py-1.5 {colors[subjects.indexOf(String(s.subject)) % colors.length]} {highlightEmployee && s.employee_id !== highlightEmployee ? 'opacity-50' : ''} {link ? 'hover:ring-2 hover:ring-teal-400' : ''}">
									<span class="block truncate text-[13px] font-medium text-slate-900">{s.subject}{#if assign?.group_label} <span class="text-[11px] font-normal text-teal-800">({assign.group_label})</span>{/if}</span>
									<span class="block truncate text-[11px] text-slate-600">{show === "group" ? refLabel("edu_study_groups", s.study_group_id) : String(refLabel("mod_employees", s.employee_id)).split(",")[0]} · {s.room ?? "—"}</span>
									{#if pattern}<span class="mt-0.5 inline-block truncate rounded bg-white/80 px-1 text-[10px] font-medium text-slate-700 ring-1 ring-slate-200">{pattern}</span>{/if}
									{#if sub}<span class="mt-0.5 block truncate rounded bg-amber-200/70 px-1 text-[10px] text-amber-900">Pengganti: {String(refLabel("mod_employees", sub.substitute_employee_id)).split(",")[0]}</span>{/if}
								</svelte:element>
							{/each}
						</td>
					{/each}
				</tr>
			{:else}
				<tr><td colspan="6" class="px-3 py-10 text-center text-slate-600">Belum ada jadwal.</td></tr>
			{/each}
		</tbody>
	</table>
</div>
