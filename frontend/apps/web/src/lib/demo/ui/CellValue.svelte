<script lang="ts">
	import { DAY_NAMES, enumLabel } from "../core/labels";
	import { bool, dateId, dateTimeId, fileName, maskNik, minutesToClock, num, periodLabel, rupiah } from "../core/format";
	import type { FieldDef, Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { holderName, refLabel } from "../data/titles";
	import { detailHref } from "../modules/registry";
	import { demo } from "../state/demo.svelte";
	import Icon from "./Icon.svelte";
	import StatusBadge from "./StatusBadge.svelte";

	interface Props {
		field: FieldDef;
		row: Row;
		/** Tampilan ringkas di tabel (teks panjang dipotong, NIK dimasker). */
		compact?: boolean;
		link?: boolean;
	}

	const { field, row, compact = false, link = true }: Props = $props();
	const value = $derived(row[field.name]);
	const empty = $derived(value === null || value === undefined || value === "");
	const BADGE_FIELDS = new Set(["status", "stage", "ssl_status", "transport_status", "severity", "level", "finding_type", "recommendation", "access_level"]);

	const personRef = $derived.by(() => {
		if (field.name !== "person_id") return null;
		const found = db.find(value, row.person_type === "GTK" ? ["mod_employees", "mod_students"] : ["mod_students", "mod_employees", "core_persons"]);
		return found ? { table: found.table, label: holderName(value, row.person_type) } : null;
	});

	const canSeeNik = $derived(demo.area === "admin" && (demo.can("MANAGE") || demo.can("HR_WRITE") || demo.can("ACADEMIC_WRITE")));
</script>

{#if empty}
	<span class="text-slate-400">—</span>
{:else if field.name === "person_id" && personRef}
	{@const href = link ? detailHref(personRef.table, value) : null}
	{#if href}<a {href} class="font-medium text-teal-800 hover:underline">{personRef.label}</a>{:else}{personRef.label}{/if}
{:else if (field.kind === "entity" || field.kind === "person") && field.ref}
	{@const href = link ? detailHref(field.ref, value) : null}
	{@const label = refLabel(field.ref, value)}
	{#if href}<a {href} class="text-teal-800 hover:underline">{label}</a>{:else}<span>{label}</span>{/if}
{:else if field.column?.kind === "enum" || field.options}
	{#if BADGE_FIELDS.has(field.name)}
		<StatusBadge {value} />
	{:else}
		<span>{field.options?.find((o) => o.value === String(value))?.label ?? enumLabel(value)}</span>
	{/if}
{:else if field.kind === "money"}
	<span class="tabular-nums">{rupiah(value)}</span>
{:else if field.name === "budget" || field.name === "amount"}
	<span class="tabular-nums">Rp {num(value)}</span>
{:else if field.name === "day_of_week"}
	{DAY_NAMES[Number(value) % 7]}
{:else if /_minute$/.test(field.name)}
	<span class="tabular-nums">{minutesToClock(value)}</span>
{:else if field.name === "period" && /^\d{4}-\d{2}$/.test(String(value))}
	{periodLabel(value)}
{:else if field.kind === "switch" || field.column?.kind === "bool"}
	<span class="inline-flex items-center gap-1 {value ? 'text-emerald-700' : 'text-slate-500'}"><Icon name={value ? "check" : "minus"} size={15} />{bool(value)}</span>
{:else if field.column?.kind === "date" || field.kind === "date"}
	<span class="whitespace-nowrap">{dateId(value)}</span>
{:else if field.column?.kind === "datetime" || field.kind === "datetime"}
	<span class="whitespace-nowrap">{dateTimeId(value)}</span>
{:else if field.kind === "file"}
	<span class="inline-flex max-w-56 items-center gap-1.5 text-slate-700"><Icon name="paperclip" size={15} /><span class="truncate" title={String(value)}>{fileName(value)}</span></span>
{:else if field.kind === "json" || field.column?.kind === "json" || typeof value === "object"}
	{#if compact}
		<span class="text-slate-500">{Array.isArray(value) ? `${value.length} item` : `${Object.keys(value as object).length} atribut`}</span>
	{:else}
		<details class="max-w-full">
			<summary class="cursor-pointer text-sm text-teal-800">{Array.isArray(value) ? `${value.length} item` : `${Object.keys(value as object).length} atribut`}</summary>
			<pre class="mt-2 max-h-64 overflow-auto rounded bg-slate-50 p-2 text-xs text-slate-700">{JSON.stringify(value, null, 2)}</pre>
		</details>
	{/if}
{:else if field.name === "nik"}
	<span class="font-mono text-[13px] tabular-nums">{compact || !canSeeNik ? maskNik(value) : String(value)}</span>
{:else if field.kind === "email"}
	<a href="mailto:{value}" class="text-teal-800 hover:underline">{value}</a>
{:else if field.kind === "url"}
	<span class="inline-flex max-w-64 items-center gap-1 text-teal-800"><Icon name="link" size={14} /><span class="truncate">{value}</span></span>
{:else if field.kind === "number" || field.kind === "decimal"}
	<span class="tabular-nums">{num(value)}</span>
{:else if compact}
	<span class="line-clamp-2 max-w-xs" title={String(value)}>{String(value)}</span>
{:else}
	<span class="whitespace-pre-line break-words">{String(value)}</span>
{/if}
