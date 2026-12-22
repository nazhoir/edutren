<script lang="ts">
// Typed input for real UI forms. Values passed on are already in API types
// (money = cents, date = YYYY-MM-DD, datetime = ISO, relation = row id).

import { controlClass } from "../shared/ui/form/control";
import FileInput from "../shared/ui/form/FileInput.svelte";
import MoneyInput from "../shared/ui/form/MoneyInput.svelte";
import { Icon } from "../shared/ui/index";
import EntityPicker from "./EntityPicker.svelte";
import type { TypedField } from "./form";
import GradingScaleEditor from "./GradingScaleEditor.svelte";

interface Props {
	field: TypedField;
	value: unknown;
	error?: string;
	onChange: (value: unknown) => void;
	idPrefix?: string;
}

const { field, value, error, onChange, idPrefix = "f" }: Props = $props();

const id = $derived(`${idPrefix}-${field.name}`);
const hintId = $derived(`${id}-hint`);
const errId = $derived(`${id}-err`);
const describedBy = $derived(
	[field.hint ? hintId : null, error ? errId : null]
		.filter(Boolean)
		.join(" ") || undefined,
);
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
const textValue = $derived(
	value === null || value === undefined ? "" : String(value),
);
</script>

<div class={spanClass}>
	{#if field.kind === "switch" || field.kind === "checkbox"}
		<label
			class="flex min-h-11 cursor-pointer items-center justify-between gap-3 rounded-md border border-slate-200 bg-white px-3 py-2"
		>
			<span class="text-sm font-medium text-slate-800">
				{field.label}{#if field.required}<span class="text-rose-600"> *</span>{/if}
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
	{:else if field.kind === "radio"}
		<fieldset aria-describedby={describedBy}>
			<legend class="mb-1.5 text-sm font-medium text-slate-800">
				{field.label}{#if field.required}<span class="text-rose-600"> *</span>{/if}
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
				<option value="">— Pilih {field.label.toLowerCase()} —</option>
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
				invalid={Boolean(error)}
				{describedBy}
				placeholder={field.placeholder}
			/>
		{:else if (field.kind === "entity" || field.kind === "person") && field.ref}
			<EntityPicker
				{id}
				table={field.ref}
				{value}
				onChange={(v) => onChange(v)}
				disabled={field.readonly}
				invalid={Boolean(error)}
				{describedBy}
				placeholder={field.placeholder}
				label={field.label}
			/>
		{:else if field.kind === "file"}
			<FileInput
				{id}
				{value}
				onChange={(v) => onChange(v)}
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
		{:else if field.kind === "json"}
			<textarea
				{id}
				rows={field.rows ?? 5}
				class="{cls} font-mono text-xs"
				value={value === null || value === undefined ? "" : typeof value === "string" ? value : JSON.stringify(value, null, 2)}
				readonly={field.readonly}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				oninput={(e) => {
					const text = (e.currentTarget as HTMLTextAreaElement).value;
					try {
						onChange(text ? JSON.parse(text) : null);
					} catch {
						onChange(text);
					}
				}}
			></textarea>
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
				value={textValue}
				placeholder={field.placeholder}
				readonly={field.readonly}
				maxlength={field.maxLength}
				pattern={field.pattern}
				inputmode={field.name === "nik" || field.name === "nisn" ? "numeric" : undefined}
				aria-invalid={error ? "true" : undefined}
				aria-describedby={describedBy}
				oninput={(e) => onChange((e.currentTarget as HTMLInputElement).value)}
			/>
		{/if}
	{/if}

	{#if field.hint}<p id={hintId} class="mt-1 text-xs text-slate-500">{field.hint}</p>{/if}
	{#if error}
		<p id={errId} class="mt-1 flex items-center gap-1 text-xs font-medium text-rose-700" role="alert">
			<Icon name="alert" size={13} /> {error}
		</p>
	{/if}
</div>
