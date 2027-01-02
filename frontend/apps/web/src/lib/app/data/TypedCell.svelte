<script lang="ts">
// Typed table cell for the real UI: rupiah money, Indonesian dates, labeled enums,
// relations as names (not UUIDs), and status as a text badge.

import type { ColumnDef, Row } from "../../shared/core/index";
import {
	DAY_NAMES,
	dateId,
	dateTimeId,
	enumLabel,
	minutesToClock,
	num,
	rupiah,
} from "../../shared/core/index";
import { moduleByCode } from "../../modules/index";
import { asMeetings, meetingText } from "../../shared/core/meetings";
import { textOfHtml } from "../../print/sanitize";
import { StatusBadge } from "../../shared/ui/index";
import FileLink from "./FileLink.svelte";
import { refIn, type TypedField } from "./form";
import { formatGradingScaleSummary } from "../../modules/education/gradingScale";
import ObjectView from "./ObjectView.svelte";
import { isFileRef } from "./privateFile";
import { relationLabel, relationPending } from "./relationLabels.svelte";

interface Props {
	field: TypedField;
	row: Row;
}

const { field, row }: Props = $props();
const value = $derived(row[field.name]);
const empty = $derived(value === null || value === undefined || value === "" || (field.kind === "meetings" && asMeetings(value).length === 0));

const BADGE_FIELDS = new Set([
	"status",
	"fee_status",
	"transfer_status",
	"stage",
	"state",
	"severity",
	"level",
	"kind",
	"finding_type",
	"recommendation",
	"access_level",
]);

// `decided_by` and `invoice_ref` hold an id, just as `*_id` columns do.
const ref = $derived(
	/_(id|by|ref)$/.test(field.name) ? refIn(field, row) : undefined,
);
// Some lists send the name next to the id, for roles that may not read the related table.
const sentName = $derived(row[field.name.replace(/_(id|by|ref)$/, "_name")]);
const refLabel = $derived(
	ref && !empty
		? typeof sentName === "string" && sentName
			? sentName
			: relationLabel(ref, value)
		: null,
);

function shortId(id: unknown): string {
	return `${String(id).slice(0, 8)}…`;
}

/** Some tables keep these codes as plain text; they still get a label. */
const columnKind = $derived<ColumnDef["kind"]>(
	["status", "event_type", "channel"].includes(field.name) && /^[A-Z][A-Z_]+$/.test(String(value))
		? "enum"
		: ((field.column.kind as ColumnDef["kind"]) ?? "text"),
);
</script>

{#if empty}
	<span class="text-slate-400">—</span>
{:else if ref}
	{#if refLabel}
		<span class="text-slate-800">{refLabel}</span>
	{:else if relationPending(ref, value)}
		<span class="inline-block h-3 w-24 rounded bg-slate-200 align-middle motion-safe:animate-pulse"><span class="sr-only">Memuat nama</span></span>
	{:else}
		<span class="font-mono text-xs text-slate-500" title={String(value)}>{shortId(value)}</span>
	{/if}
{:else if isFileRef(value)}
	<FileLink file={value} />
{:else if field.kind === "choices" && Array.isArray(value)}
	<span>
		{value
			.map((item) => field.options.find((option) => option.value === item)?.label ?? String(item))
			.join(", ")}
	</span>
{:else if columnKind === "enum" || field.options.length > 0}
	{@const option = field.options.find((option) => option.value === String(value))}
	{#if BADGE_FIELDS.has(field.name)}
		<StatusBadge {value} label={option?.label} />
	{:else}
		<span>{option?.label ?? enumLabel(value)}</span>
	{/if}
{:else if columnKind === "money" || /_minor$/.test(field.name)}
	<span class="whitespace-nowrap tabular-nums">{rupiah(value)}</span>
{:else if /_bp$/.test(field.name)}
	<span class="tabular-nums">{num(Number(value) / 100)}%</span>
{:else if columnKind === "bool"}
	<span class={value ? "text-emerald-700" : "text-slate-500"}>{value ? "Ya" : "Tidak"}</span>
{:else if field.name === "module_code"}
	{moduleByCode(String(value))?.label ?? enumLabel(value)}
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
{:else if field.kind === "meetings"}
	{#each asMeetings(value) as one, index (index)}<span class="block">{meetingText(one)}</span>{/each}
{:else if /^\s*<[a-z]/i.test(String(value))}
	<span class="line-clamp-6 break-words whitespace-pre-line">{textOfHtml(String(value))}</span>
{:else if typeof value === "object"}
	<ObjectView {value} parts={field.parts} />
{:else}
	{String(value)}
{/if}
