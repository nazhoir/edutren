<script lang="ts">
// One printed page: the week of one class or one teacher.
import { session } from "#lib";
import {
	type Board,
	clockRange,
	dayName,
	type Entry,
	entriesIn,
	gridRows,
	weeksLabel,
} from "./timetable";

const {
	board,
	title,
	entries,
	by,
	periodName,
	first,
}: {
	board: Board;
	title: string;
	entries: Entry[];
	by: "class" | "teacher";
	periodName: string;
	first: boolean;
} = $props();
const rows = $derived(gridRows(board, board.school_days));
</script>

<section class="hidden pr-px text-black print:block {first ? '' : 'break-before-page'}">
	<h1 class="text-lg font-semibold">Jadwal pelajaran {title}</h1>
	<p class="mb-3 text-sm">{session.activeContext?.workspace_name} · {periodName}</p>
	<table class="w-full table-fixed border-collapse text-xs">
		<thead>
			<tr>
				<th class="w-24 border border-slate-400 p-1.5 text-left">Jam</th>
				{#each board.school_days as day (day)}<th class="border border-slate-400 p-1.5">{dayName(day)}</th>{/each}
			</tr>
		</thead>
		<tbody>
			{#each rows as row (row.kind === "lesson" ? row.number : row.key)}
				<tr class="break-inside-avoid">
					{#if row.kind === "break"}
						<td class="border border-slate-400 p-1"></td>
						{#each row.cells as slots, i (i)}<td class="border border-slate-400 p-1 text-center italic">{slots.map((s) => s.label).join(", ")}</td>{/each}
					{:else}
						{@const usual = row.cells.find(Boolean)}
						<th class="border border-slate-400 p-1.5 text-left font-normal"><strong>{row.number}</strong>{#if usual}<br />{clockRange(usual.starts_minute, usual.ends_minute)}{/if}</th>
						{#each row.cells as slot, i (i)}
							<td class="border border-slate-400 p-1.5 text-center align-top">
								{#if slot}
									{#if usual && (slot.starts_minute !== usual.starts_minute || slot.ends_minute !== usual.ends_minute)}<span class="block text-[10px]">{clockRange(slot.starts_minute, slot.ends_minute)}</span>{/if}
									{#each entriesIn(entries, board.school_days[i] as number, slot) as entry (entry.id)}
										<strong class="block">{by === "class" ? entry.subject : entry.group_name}</strong>
										<span class="block">{by === "class" ? (entry.teacher ?? "") : entry.subject}</span>
										{#if entry.room || weeksLabel(entry)}<span class="block">{[entry.room, weeksLabel(entry)].filter(Boolean).join(", ")}</span>{/if}
									{/each}
								{/if}
							</td>
						{/each}
					{/if}
				</tr>
			{/each}
		</tbody>
	</table>
</section>
