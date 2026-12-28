<script lang="ts">
// The printed week of one class or one teacher.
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
	entries,
	by,
}: { board: Board; entries: Entry[]; by: "class" | "teacher" } = $props();
const rows = $derived(gridRows(board, board.school_days));
</script>

<table>
	<thead>
		<tr>
			<th class="hour">Jam</th>
			{#each board.school_days as day (day)}<th>{dayName(day)}</th>{/each}
		</tr>
	</thead>
	<tbody>
		{#each rows as row (row.kind === "lesson" ? row.number : row.key)}
			<tr>
				{#if row.kind === "break"}
					<td></td>
					{#each row.cells as slots, i (i)}<td class="rest">{slots.map((s) => s.label).join(", ")}</td>{/each}
				{:else}
					{@const usual = row.cells.find(Boolean)}
					<th class="hour"><strong>{row.number}</strong>{#if usual}<br />{clockRange(usual.starts_minute, usual.ends_minute)}{/if}</th>
					{#each row.cells as slot, i (i)}
						<td>
							{#if slot}
								{#if usual && (slot.starts_minute !== usual.starts_minute || slot.ends_minute !== usual.ends_minute)}<small>{clockRange(slot.starts_minute, slot.ends_minute)}</small>{/if}
								{#each entriesIn(entries, board.school_days[i] as number, slot) as entry (entry.id)}
									<strong>{by === "class" ? entry.subject : entry.group_name}</strong>
									<span>{by === "class" ? (entry.teacher ?? "") : entry.subject}</span>
									{#if entry.room || weeksLabel(entry)}<small>{[entry.room, weeksLabel(entry)].filter(Boolean).join(", ")}</small>{/if}
								{/each}
							{/if}
						</td>
					{/each}
				{/if}
			</tr>
		{/each}
	</tbody>
</table>

<style>
	table {
		table-layout: fixed;
	}
	tr {
		break-inside: avoid;
	}
	th,
	td {
		padding: 1mm;
		border: 0.2mm solid #64748b;
		text-align: center;
		vertical-align: top;
	}
	thead th {
		background: #f1f5f9;
		print-color-adjust: exact;
	}
	.hour {
		width: 22mm;
		font-weight: 400;
		text-align: left;
	}
	.rest {
		font-style: italic;
	}
	td strong,
	td span,
	td small {
		display: block;
	}
	thead .hour {
		font-weight: 700;
	}
</style>
