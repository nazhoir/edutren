<script lang="ts">
// One large table: every lesson hour of the week against every class.
import type { Board, Group } from "./timetable";
import {
	type CellStyle,
	codeText,
	schoolTable,
	shortWeeks,
} from "./timetablePrint";

const {
	board,
	groups,
	style,
}: { board: Board; groups: Group[]; style: CellStyle } = $props();
const days = $derived(schoolTable(board, groups));
</script>

<table class={style}>
	<thead>
		<tr>
			<th class="day">Hari</th>
			<th class="number">Jam</th>
			<th class="time">Waktu</th>
			{#each groups as group (group.id)}<th>{group.name}</th>{/each}
		</tr>
	</thead>
	{#each days as day (day.day)}
		<tbody>
			{#each day.rows as row, i (i)}
				<tr>
					{#if i === 0}<th class="day" rowspan={day.rows.length}><span>{day.name}</span></th>{/if}
					{#if row.kind === "break"}
						<td></td>
						<td class="time">{row.time}</td>
						<td class="rest" colspan={groups.length}>{row.label}</td>
					{:else}
						<td class="number">{row.number}</td>
						<td class="time">{row.time}</td>
						{#each row.cells as cell, c (c)}
							<td>
								{#each cell as entry (entry.id)}
									{#if style === "codes"}
										<span>{codeText(board, entry)}</span>
									{:else}
										<strong>{entry.subject}</strong>
										<span>{entry.teacher ?? ""}</span>
									{/if}
									{#if shortWeeks(entry)}<small>{shortWeeks(entry)}</small>{/if}
								{/each}
							</td>
						{/each}
					{/if}
				</tr>
			{/each}
		</tbody>
	{/each}
</table>

<style>
	table {
		table-layout: fixed;
		font-size: 0.85em;
		line-height: 1.15;
	}
	tr,
	tbody {
		break-inside: avoid;
	}
	tbody {
		border-top: 0.5mm solid #334155;
	}
	th,
	td {
		padding: 0.5mm 0.4mm;
		border: 0.2mm solid #64748b;
		text-align: center;
		vertical-align: middle;
	}
	thead th {
		background: #f1f5f9;
		print-color-adjust: exact;
	}
	.day {
		width: 8mm;
	}
	tbody .day span {
		writing-mode: vertical-rl;
		transform: rotate(180deg);
	}
	.number {
		width: 7mm;
	}
	.time {
		width: 19mm;
		white-space: nowrap;
		font-variant-numeric: tabular-nums;
	}
	.rest {
		font-style: italic;
		background: #f8fafc;
		print-color-adjust: exact;
	}
	td strong,
	td span,
	td small {
		display: block;
	}
	.codes td span {
		white-space: nowrap;
	}
	.names {
		font-size: 0.8em;
	}
</style>
