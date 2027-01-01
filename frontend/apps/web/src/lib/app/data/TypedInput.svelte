<script lang="ts">
// Typed input for real UI forms. Values passed on are already in API types
// (money = cents, date = YYYY-MM-DD, datetime = ISO, relation = row id).

import { onDestroy, untrack } from "svelte";
import { dateId, rupiah } from "../../shared/core/format";
import { enumLabel, type MoneyLimit } from "../../shared/core/index";
import { controlClass } from "../../shared/ui/form/control";
import FileInput from "../../shared/ui/form/FileInput.svelte";
import MoneyInput from "../../shared/ui/form/MoneyInput.svelte";
import PercentInput from "../../shared/ui/form/PercentInput.svelte";
import { Button, Icon } from "../../shared/ui/index";
import { session } from "#lib";
import EntityPicker from "./EntityPicker.svelte";
import { refIn, type TypedField } from "./form";
import GradingScaleEditor from "../../modules/education/GradingScaleEditor.svelte";
import { overLimit } from "./moneyLimit";
import MeetingsInput from "./MeetingsInput.svelte";
import PairsInput from "./PairsInput.svelte";
import PartsInput from "./PartsInput.svelte";
import { uploadFile } from "./privateFile";
import QuestionAnswers from "../../modules/web/QuestionAnswers.svelte";

interface Props {
	field: TypedField;
	value: unknown;
	error?: string;
	/** `auto`: filled in by the form itself, not by the user. */
	onChange: (value: unknown, auto?: boolean) => void;
	/** The record is being made, so an obvious choice may be filled in. */
	isNew?: boolean;
	idPrefix?: string;
	/** All form values, for fields whose choices depend on another field. */
	values?: Record<string, unknown>;
}

const {
	field,
	value,
	error,
	onChange,
	isNew = false,
	idPrefix = "f",
	values = {},
}: Props = $props();

const id = $derived(`${idPrefix}-${field.name}`);
const hintId = $derived(`${id}-hint`);
const limitId = $derived(`${id}-limit`);
/** What the amount is compared with; read again when a field that decides it changes. */
let limit = $state<MoneyLimit | null>(null);
let limitTurn = 0;
const limitKey = $derived(
	field.limit
		? JSON.stringify(field.limit.by.map((name) => values[name] ?? null))
		: null,
);
$effect(() => {
	void limitKey;
	const turn = ++limitTurn;
	untrack(async () => {
		// Without it the amount is still an amount; the server checks it.
		const found = await Promise.resolve(field.limit?.read(values)).catch(
			() => null,
		);
		if (turn === limitTurn) limit = found ?? null;
	});
});
const tooMuch = $derived(error ? null : overLimit(value, limit));
const errId = $derived(`${id}-err`);
const describedBy = $derived(
	[field.hint ? hintId : null, error ? errId : null, limit ? limitId : null]
		.filter(Boolean)
		.join(" ") || undefined,
);
/** Table to pick from; unknown while the field that decides it is still empty. */
const ref = $derived(refIn(field, values));
const cls = $derived(`${controlClass} ${error ? "!border-rose-400" : ""}`);

/** datetime-local uses the institution's time zone (WIB). */
function toLocal(raw: unknown): string {
	if (!raw) return "";
	const date = new Date(String(raw));
	if (Number.isNaN(date.getTime())) return "";
	return new Date(date.getTime() + 7 * 3600_000).toISOString().slice(0, 16);
}

/** *_minute columns are stored as minutes since midnight. */
function toClock(raw: unknown): string {
	if (raw === null || raw === undefined || raw === "") return "";
	if (typeof raw === "number") {
		const h = Math.floor(raw / 60);
		const m = raw % 60;
		return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
	}
	return String(raw).slice(0, 5);
}

function fromClock(text: string): unknown {
	if (!text) return null;
	const [h, m] = text.split(":").map(Number);
	if (/_minute$/.test(field.name)) return (h ?? 0) * 60 + (m ?? 0);
	return text;
}

const wide = $derived(
	field.span === 2 ||
		field.kind === "textarea" ||
		field.kind === "richtext" ||
		field.kind === "grading_scale",
);
const spanClass = $derived(
	field.kind === "grading_scale"
		? "sm:col-span-2 lg:col-span-3"
		: wide
			? "sm:col-span-2"
			: "",
);
const pillClass =
	"inline-flex min-h-11 cursor-pointer items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm has-checked:border-teal-700 has-checked:bg-teal-50 has-checked:text-teal-900 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-teal-700";
const picked = $derived(Array.isArray(value) ? value : []);
const weekCount = $derived(
	Math.min(52, Math.max(1, Number(values[field.countField ?? ""]) || 1)),
);
let nextDate = $state("");
function addDate() {
	if (!nextDate) return;
	onChange([...new Set([...picked.map(String), nextDate])].sort());
	nextDate = "";
}
const textValue = $derived(
	value === null || value === undefined ? "" : String(value),
);
/** Rows of a reference list that match what is typed, offered under the input. */
let found = $state<{ value: string; label: string }[]>([]);
let waiting: ReturnType<typeof setTimeout> | undefined;
let lookup = 0;
function look(text: string) {
	const source = field.suggest;
	if (!source || field.readonly) return;
	clearTimeout(waiting);
	const turn = ++lookup;
	waiting = setTimeout(async () => {
		const query = new URLSearchParams({ q: text.trim(), limit: "20" });
		const rows = await session.client
			.api<{ label: string; hint: string | null }[]>(
				`/api/v1/refs/${source.list}?${query}`,
			)
			// Only a help while typing: without it the field is still a plain text field.
			.catch(() => []);
		if (turn !== lookup) return;
		found = rows.flatMap((row) => {
			const value = source.store === "hint" ? row.hint : row.label;
			return value ? [{ value, label: row.label }] : [];
		});
	}, 200);
}
onDestroy(() => clearTimeout(waiting));
/** Suggestions show their label and store their code; anything else is kept as typed. */
const suggested = $derived(
	field.options.find((option) => option.value === textValue)?.label ??
		textValue,
);
const typedCode = (text: string) =>
	field.options.find(
		(option) => option.label.toLowerCase() === text.trim().toLowerCase(),
	)?.value ?? text;
</script>

<div class={spanClass}>
	{#if field.kind === "switch" || field.kind === "checkbox"}
		<label
			class="flex min-h-11 cursor-pointer items-center justify-between gap-3 rounded-md border border-slate-200 bg-white px-3 py-2"
		>
			<span class="text-sm font-medium text-slate-800">
				{field.label}{#if field.required}<span class="text-rose-600">&nbsp;*</span>{/if}
			</span>
			<input
				{id}
				type="checkbox"
				class="peer sr-only"
				checked={Boolean(value)}
				disabled={field.readonly}
				onchange={(e) => onChange((e.currentTarget as HTMLInputElement).checked)}
				aria-describedby={describedBy}
			/>
			<span
				class="relative h-6 w-11 rounded-full bg-slate-300 transition-colors peer-checked:bg-teal-700 peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-teal-700 after:absolute after:top-0.5 after:left-0.5 after:size-5 after:rounded-full after:bg-white after:transition-transform peer-checked:after:translate-x-5"
				aria-hidden="true"></span>
		</label>
	{:else if field.kind === "choices"}
		<fieldset aria-describedby={describedBy}>
			<legend class="mb-1.5 text-sm font-medium text-slate-800">
				{field.label}{#if field.required}<span class="text-rose-600">&nbsp;*</span>{/if}
			</legend>
			<div class="flex flex-wrap gap-2">
				{#each field.options as option (option.value)}
					<label class={pillClass}>
						<input
							type="checkbox"
							class="size-4 accent-teal-700"
							checked={picked.includes(option.value)}
							disabled={field.readonly}
							onchange={(e) =>
								onChange(
									(e.currentTarget as HTMLInputElement).checked
										? [...picked, option.value]
										: picked.filter((value) => value !== option.value),
								)}
						/>
						{option.label}
					</label>
				{/each}
			</div>
		</fieldset>
	{:else if field.kind === "weeks"}
		<fieldset aria-describedby={describedBy}>
			<legend class="mb-1.5 text-sm font-medium text-slate-800">
				{field.label}{#if field.required}<span class="text-rose-600">&nbsp;*</span>{/if}
			</legend>
			<div class="flex flex-wrap gap-2">
				{#each Array.from({ length: weekCount }, (_, i) => i + 1) as week (week)}
					<label class={pillClass}>
						<input
							type="checkbox"
							class="size-4 accent-teal-700"
							checked={picked.map(Number).includes(week)}
							disabled={field.readonly}
							onchange={(e) =>
								onChange(
									(e.currentTarget as HTMLInputElement).checked
										? [...picked.map(Number).filter((w) => w <= weekCount), week].sort((a, b) => a - b)
										: picked.map(Number).filter((w) => w !== week && w <= weekCount),
								)}
						/>
						Pekan {week}
					</label>
				{/each}
			</div>
		</fieldset>
	{:else if field.kind === "radio"}
		<fieldset aria-describedby={describedBy}>
			<legend class="mb-1.5 text-sm font-medium text-slate-800">
				{field.label}{#if field.required}<span class="text-rose-600">&nbsp;*</span>{/if}
			</legend>
			<div class="flex flex-wrap gap-2">
				{#each field.options as option (option.value)}
					<label
						class="flex min-h-11 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm {textValue ===
						option.value
							? 'border-teal-600 bg-teal-50 text-teal-900'
							: 'border-slate-300 bg-white text-slate-700'}"
					>
						<input
							type="radio"
							name={id}
							value={option.value}
							checked={textValue === option.value}
							disabled={field.readonly}
							onchange={() => onChange(option.value)}
							class="accent-teal-700"
						/>
						{option.label}
					</label>
				{/each}
			</div>
		</fieldset>
	{:else if field.kind === "answers"}
		<QuestionAnswers {id} {value} type={String(values.question_type ?? "")} {describedBy} {onChange} />
	{:else if field.kind === "parts" || field.kind === "pairs" || field.kind === "meetings"}
		<fieldset aria-describedby={describedBy} class="rounded-md border border-slate-200 p-3 sm:p-4">
			<legend class="px-1 text-sm font-semibold text-slate-900">
				{field.label}{#if field.required}<span class="text-rose-600">&nbsp;*</span>{/if}
			</legend>
			{#if field.kind === "parts"}
				<PartsInput {id} {value} parts={field.parts ?? []} readonly={field.readonly} {onChange} />
			{:else if field.kind === "meetings"}
				<MeetingsInput {id} {value} readonly={field.readonly} {onChange} />
			{:else}
				<PairsInput {id} {value} readonly={field.readonly} {onChange} />
			{/if}
		</fieldset>
	{:else}
		<label for={id} class="mb-1.5 flex items-center gap-2 text-sm font-medium text-slate-800">
			{field.label}
			{#if field.required}
				<span class="text-rose-600" aria-hidden="true">*</span>
				<span class="sr-only">(wajib)</span>
			{/if}
		</label>

		{#if field.kind === "textarea" || field.kind === "richtext"}
			<textarea
				{id}
				rows={field.rows ?? (field.kind === "richtext" ? 8 : 3)}
				class={cls}
				value={textValue}
				placeholder={field.placeholder}
				readonly={field.readonly}
				maxlength={field.maxLength}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				oninput={(e) => onChange((e.currentTarget as HTMLTextAreaElement).value)}
			></textarea>
		{:else if field.kind === "select"}
			<select
				{id}
				class={cls}
				value={textValue}
				disabled={field.readonly}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				onchange={(e) => onChange((e.currentTarget as HTMLSelectElement).value || null)}
			>
				<option value="">Pilih {field.label.toLowerCase()}</option>
				{#if textValue && !field.options.some((option) => option.value === textValue)}
					<option value={textValue}>{enumLabel(textValue)}</option>
				{/if}
				{#each field.options as option (option.value)}
					<option value={option.value}>{option.label}</option>
				{/each}
			</select>
		{:else if field.kind === "money"}
			<MoneyInput
				{id}
				{value}
				onChange={(v) => onChange(v)}
				disabled={field.readonly}
				invalid={Boolean(error ?? tooMuch)}
				{describedBy}
				placeholder={field.placeholder}
			/>
		{:else if field.kind === "percent"}
			<PercentInput
				{id}
				{value}
				onChange={(v) => onChange(v)}
				disabled={field.readonly}
				invalid={Boolean(error)}
				{describedBy}
			/>
		{:else if (field.kind === "entity" || field.kind === "person") && (field.ref || field.refBy)}
			<EntityPicker
				{id}
				table={ref ?? ""}
				endpoint={field.endpoint}
				emptyText={field.emptyText}
				exclude={field.notOwn ? session.activeContext?.institution_id : null}
				{value}
				onChange={(v, auto) => onChange(v, auto)}
				autoPick={isNew && field.required && !field.readonly}
				disabled={field.readonly || !ref}
				invalid={Boolean(error)}
				{describedBy}
				placeholder={ref ? field.placeholder : "Isi pilihan sebelumnya dahulu"}
				label={field.label}
			/>
		{:else if field.kind === "file"}
			<FileInput
				{id}
				{value}
				onChange={(v) => onChange(v)}
				upload={(file) => uploadFile(file, field.purpose)}
				accept={field.accept}
				disabled={field.readonly}
				invalid={Boolean(error)}
				{describedBy}
			/>
		{:else if field.kind === "number" || field.kind === "decimal"}
			<input
				{id}
				type="number"
				inputmode={field.kind === "decimal" ? "decimal" : "numeric"}
				step={field.kind === "decimal" ? "0.01" : "1"}
				min={field.min}
				max={field.max}
				class="{cls} tabular-nums"
				value={textValue}
				readonly={field.readonly}
				placeholder={field.placeholder}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				oninput={(e) => {
					const text = (e.currentTarget as HTMLInputElement).value;
					onChange(text === "" ? null : Number(text));
				}}
			/>
		{:else if field.kind === "date"}
			<input
				{id}
				type="date"
				class={cls}
				value={value ? String(value).slice(0, 10) : ""}
				readonly={field.readonly}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				oninput={(e) => onChange((e.currentTarget as HTMLInputElement).value || null)}
			/>
		{:else if field.kind === "datetime"}
			<input
				{id}
				type="datetime-local"
				class={cls}
				value={toLocal(value)}
				readonly={field.readonly}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				oninput={(e) => {
					const text = (e.currentTarget as HTMLInputElement).value;
					onChange(text ? new Date(`${text}:00+07:00`).toISOString() : null);
				}}
			/>
		{:else if field.kind === "time"}
			<input
				{id}
				type="time"
				class={cls}
				value={toClock(value)}
				readonly={field.readonly}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				oninput={(e) => onChange(fromClock((e.currentTarget as HTMLInputElement).value))}
			/>
		{:else if field.kind === "grading_scale"}
			<GradingScaleEditor
				{id}
				{value}
				readonly={field.readonly}
				{describedBy}
				suppressError={Boolean(error)}
				onChange={(next) => onChange(next)}
			/>
		{:else if field.kind === "dates"}
			<div class="flex gap-2">
				<input
					{id}
					type="date"
					class={cls}
					bind:value={nextDate}
					disabled={field.readonly}
					aria-invalid={error ? "true" : undefined}
					aria-describedby={describedBy}
					onkeydown={(e) => {
						if (e.key === "Enter") {
							e.preventDefault();
							addDate();
						}
					}}
				/>
				<Button icon="plus" disabled={!nextDate || field.readonly} onclick={addDate}>Tambah</Button>
			</div>
			{#if picked.length}
				<ul class="mt-2 flex flex-wrap gap-2">
					{#each picked.map(String) as day (day)}
						<li class="inline-flex min-h-11 items-center gap-1 rounded-md border border-slate-200 bg-slate-50 pl-3 text-sm text-slate-800">
							{dateId(day)}
							<button
								type="button"
								class="grid size-11 place-items-center text-slate-600 hover:text-rose-700"
								aria-label="Hapus tanggal {dateId(day)}"
								disabled={field.readonly}
								onclick={() => onChange(picked.map(String).filter((d) => d !== day))}
							>
								<Icon name="x" size={15} />
							</button>
						</li>
					{/each}
				</ul>
			{/if}
		{:else if field.kind === "tags"}
			<input
				{id}
				type="text"
				class={cls}
				value={Array.isArray(value) ? value.join(", ") : textValue}
				placeholder="Pisahkan dengan koma"
				readonly={field.readonly}
				aria-describedby={describedBy}
				oninput={(e) =>
					onChange(
						(e.currentTarget as HTMLInputElement).value
							.split(",")
							.map((part) => part.trim())
							.filter(Boolean),
					)}
			/>
		{:else}
			<input
				{id}
				type={field.kind === "email"
					? "email"
					: field.kind === "tel"
						? "tel"
						: field.kind === "url"
							? "url"
							: field.kind === "password"
								? "password"
								: "text"}
				autocomplete={field.kind === "password" ? "new-password" : "off"}
				class={cls}
				value={suggested}
				placeholder={field.placeholder}
				readonly={field.readonly}
				maxlength={field.maxLength}
				pattern={field.pattern}
				inputmode={field.name === "nik" || field.name === "nisn" ? "numeric" : undefined}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				list={field.options.length || field.suggest ? `${id}-list` : undefined}
				onfocus={() => look(textValue)}
				oninput={(e) => {
					const text = (e.currentTarget as HTMLInputElement).value;
					onChange(typedCode(text));
					look(text);
				}}
			/>
			{#if field.options.length || field.suggest}
				<datalist id="{id}-list">
					{#each field.options as option (option.value)}<option value={option.label}></option>{/each}
					{#each found as row, index (index)}<option value={row.value} label={row.label}></option>{/each}
				</datalist>
			{/if}
		{/if}
	{/if}

	{#if limit}
		<p id={limitId} class="mt-1 text-xs {tooMuch ? 'font-medium text-rose-700' : 'text-slate-600'}" aria-live="polite">
			{tooMuch ?? `${limit.label} ${rupiah(limit.minor)}`}
		</p>
	{/if}
	{#if field.hint}<p id={hintId} class="mt-1 text-xs text-slate-500">{field.hint}</p>{/if}
	{#if error}
		<p id={errId} class="mt-1 flex items-center gap-1 text-xs font-medium text-rose-700" role="alert">
			<Icon name="alert" size={13} /> {error}
		</p>
	{/if}
</div>
