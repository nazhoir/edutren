<script lang="ts">
// Typed table cell for the real UI: rupiah money, Indonesian dates, labeled enums,
// relations as names (not UUIDs), and status as a text badge.

import type { ColumnDef, Row } from "../shared/core/index";
import {
	DAY_NAMES,
	dateId,
	dateTimeId,
	enumLabel,
	minutesToClock,
	num,
	rupiah,
} from "../shared/core/index";
import { StatusBadge } from "../shared/ui/index";
import type { TypedField } from "./form";
import { formatGradingScaleSummary } from "./gradingScale";
import { relationLabel } from "./relationLabels.svelte";

interface Props {
	field: TypedField;
	row: Row;
}

const { field, row }: Props = $props();
const value = $derived(row[field.name]);
const empty = $derived(value === null || value === undefined || value === "");

const BADGE_FIELDS = new Set([
	"status",
	"stage",
	"state",
	"severity",
	"level",
	"kind",
	"finding_type",
	"recommendation",
	"access_level",
]);

const refLabel = $derived(
	field.ref && !empty ? relationLabel(field.ref, value) : null,
);

function shortId(id: unknown): string {
	return `${String(id).slice(0, 8)}…`;
}

const columnKind = $derived((field.column.kind as ColumnDef["kind"]) ?? "text");
</script>

{#if empty}
	<span class="text-slate-400">—</span>
{:else if /_id$/.test(field.name) && field.ref}
	{#if refLabel}
		<span class="text-slate-800">{refLabel}</span>
	{:else}
		<span class="font-mono text-xs text-slate-500" title={String(value)}>{shortId(value)}</span>
	{/if}
{:else if field.name === "person_id"}
	{@const label = relationLabel("core_persons", value)}
	{#if label}
		<span class="text-slate-800">{label}</span>
	{:else}
		<span class="font-mono text-xs text-slate-500" title={String(value)}>{shortId(value)}</span>
	{/if}
{:else if columnKind === "enum" || field.options.length > 0}
	{@const option = field.options.find((option) => option.value === String(value))}
	{#if BADGE_FIELDS.has(field.name)}
		<StatusBadge {value} label={option?.label} />
	{:else}
		<span>{option?.label ?? enumLabel(value)}</span>
	{/if}
{:else if columnKind === "money" || /_minor$/.test(field.name)}
	<span class="tabular-nums">{rupiah(value)}</span>
{:else if columnKind === "bool"}
	<span class={value ? "text-emerald-700" : "text-slate-500"}>{value ? "Ya" : "Tidak"}</span>
{:else if field.name === "day_of_week"}
	{DAY_NAMES[Number(value) % 7] ?? String(value)}
{:else if /_minute$/.test(field.name)}
	<span class="tabular-nums">{minutesToClock(value)}</span>
{:else if field.name === "period" && /^\d{4}-\d{2}$/.test(String(value))}
	{String(value)}
{:else if columnKind === "int" || columnKind === "decimal"}
	<span class="tabular-nums">{num(value)}</span>
{:else if columnKind === "date"}
	<span class="whitespace-nowrap">{dateId(value)}</span>
{:else if columnKind === "datetime"}
	<span class="whitespace-nowrap">{dateTimeId(value)}</span>
{:else if field.kind === "grading_scale"}
	<span class="text-slate-800">{formatGradingScaleSummary(value)}</span>
{:else if typeof value === "object"}
	<code class="break-all text-xs text-slate-700">{JSON.stringify(value)}</code>
{:else}
	{String(value)}
{/if}
