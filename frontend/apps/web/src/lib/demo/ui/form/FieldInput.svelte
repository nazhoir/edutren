<script lang="ts">
	import type { FieldDef } from "../../core/types";
	import { minutesToClock } from "../../core/format";
	import { demo } from "../../state/demo.svelte";
	import EntityPicker from "./EntityPicker.svelte";
	import FileInput from "./FileInput.svelte";
	import MoneyInput from "./MoneyInput.svelte";

	interface Props {
		field: FieldDef;
		value: unknown;
		error?: string;
		onChange: (value: unknown) => void;
		/** Konteks nilai form lain (mis. person_type untuk pemilih orang). */
		context?: Record<string, unknown>;
		idPrefix?: string;
	}

	const { field, value, error, onChange, context = {}, idPrefix = "f" }: Props = $props();
	const id = $derived(`${idPrefix}-${field.name}`);
	const hintId = $derived(`${id}-hint`);
	const errId = $derived(`${id}-err`);
	const describedBy = $derived([field.hint ? hintId : null, error ? errId : null].filter(Boolean).join(" ") || undefined);
	const cls = $derived(`min-h-11 w-full rounded-md border bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 disabled:bg-slate-50 disabled:text-slate-500 ${error ? "border-rose-400" : "border-slate-300"}`);
	const personTable = $derived(field.ref ?? (context.person_type === "GTK" ? "mod_employees" : "mod_students"));
	const isTarget = $derived(demo.showTargets && field.column && "target" in field.column && (field.column as { target?: boolean }).target);

	function toClock(v: unknown): string {
		if (v === null || v === undefined || v === "") return "";
		return typeof v === "number" ? minutesToClock(v).replace(".", ":") : String(v);
	}

	function fromClock(text: string): unknown {
		if (!text) return null;
		if (/_minute$/.test(field.name)) {
			const [h, m] = text.split(":").map(Number);
			return (h ?? 0) * 60 + (m ?? 0);
		}
		return text;
	}

	function dtLocal(v: unknown): string {
		if (!v) return "";
		const d = new Date(String(v));
		if (Number.isNaN(d.getTime())) return "";
		const w = new Date(d.getTime() + 7 * 3600_000);
		return w.toISOString().slice(0, 16);
	}
</script>

{#if field.kind !== "hidden"}
	<div class={field.span === 2 ? "sm:col-span-2" : ""}>
		{#if field.kind === "switch" || field.kind === "checkbox"}
			<label class="flex min-h-11 cursor-pointer items-center justify-between gap-3 rounded-md border border-slate-200 bg-white px-3 py-2">
				<span class="text-sm font-medium text-slate-800">{field.label}{#if field.required}<span class="text-rose-600"> *</span>{/if}</span>
				<input {id} type="checkbox" class="peer sr-only" checked={!!value} disabled={field.readonly} onchange={(e) => onChange((e.currentTarget as HTMLInputElement).checked)} aria-describedby={describedBy} />
				<span class="relative h-6 w-11 rounded-full bg-slate-300 transition-colors peer-checked:bg-teal-700 peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-teal-700 after:absolute after:top-0.5 after:left-0.5 after:size-5 after:rounded-full after:bg-white after:transition-transform peer-checked:after:translate-x-5" aria-hidden="true"></span>
			</label>
		{:else if field.kind === "radio"}
			<fieldset aria-describedby={describedBy}>
				<legend class="mb-1.5 text-sm font-medium text-slate-800">{field.label}{#if field.required}<span class="text-rose-600"> *</span>{/if}</legend>
				<div class="flex flex-wrap gap-2">
					{#each field.options ?? [] as option}
						<label class="flex min-h-11 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm {String(value) === option.value ? 'border-teal-600 bg-teal-50 text-teal-900' : 'border-slate-300 bg-white text-slate-700'}">
							<input type="radio" name={id} value={option.value} checked={String(value) === option.value} disabled={field.readonly} onchange={() => onChange(option.value)} class="accent-teal-700" />
							{option.label}
						</label>
					{/each}
				</div>
			</fieldset>
		{:else}
			<label for={id} class="mb-1.5 flex items-center gap-2 text-sm font-medium text-slate-800">
				{field.label}{#if field.required}<span class="text-rose-600" aria-hidden="true">*</span><span class="sr-only">(wajib)</span>{/if}
				{#if isTarget}<span class="rounded bg-violet-100 px-1.5 py-0.5 text-[10px] font-semibold tracking-wide text-violet-800 uppercase" title="Kolom ini belum ada di database (target).">target</span>{/if}
			</label>
			{#if field.kind === "textarea" || field.kind === "richtext"}
				<textarea {id} rows={field.rows ?? (field.kind === "richtext" ? 8 : 3)} class={cls} value={value === null || value === undefined ? "" : String(value)} placeholder={field.placeholder} readonly={field.readonly} maxlength={field.maxLength} aria-invalid={error ? "true" : undefined} aria-describedby={describedBy} oninput={(e) => onChange((e.currentTarget as HTMLTextAreaElement).value)}></textarea>
				{#if field.kind === "richtext"}<p class="mt-1 text-xs text-slate-500">Mendukung format sederhana: **tebal**, _miring_, daftar “- ”.</p>{/if}
			{:else if field.kind === "select"}
				<select {id} class={cls} value={value === null || value === undefined ? "" : String(value)} disabled={field.readonly} aria-invalid={error ? "true" : undefined} aria-describedby={describedBy} onchange={(e) => onChange((e.currentTarget as HTMLSelectElement).value || null)}>
					<option value="">— Pilih {field.label.toLowerCase()} —</option>
					{#each field.options ?? [] as option}<option value={option.value}>{option.label}</option>{/each}
				</select>
			{:else if field.kind === "money"}
				<MoneyInput {id} {value} onChange={(v) => onChange(v)} disabled={field.readonly} invalid={!!error} {describedBy} placeholder={field.placeholder} />
			{:else if field.kind === "entity" || field.kind === "person"}
				<EntityPicker {id} table={field.kind === "person" ? personTable : (field.ref ?? "")} {value} onChange={(v) => onChange(v)} disabled={field.readonly} invalid={!!error} {describedBy} placeholder={field.placeholder} />
			{:else if field.kind === "file"}
				<FileInput {id} {value} onChange={(v) => onChange(v)} accept={field.accept} disabled={field.readonly} invalid={!!error} {describedBy} />
			{:else if field.kind === "number" || field.kind === "decimal"}
				<input {id} type="number" inputmode={field.kind === "decimal" ? "decimal" : "numeric"} step={field.kind === "decimal" ? "0.01" : "1"} min={field.min} max={field.max} class="{cls} tabular-nums" value={value === null || value === undefined ? "" : String(value)} readonly={field.readonly} placeholder={field.placeholder} aria-invalid={error ? "true" : undefined} aria-describedby={describedBy} oninput={(e) => { const t = (e.currentTarget as HTMLInputElement).value; onChange(t === "" ? null : Number(t)); }} />
			{:else if field.kind === "date"}
				<input {id} type="date" class={cls} value={value ? String(value).slice(0, 10) : ""} readonly={field.readonly} aria-invalid={error ? "true" : undefined} aria-describedby={describedBy} oninput={(e) => onChange((e.currentTarget as HTMLInputElement).value || null)} />
			{:else if field.kind === "datetime"}
				<input {id} type="datetime-local" class={cls} value={dtLocal(value)} readonly={field.readonly} aria-invalid={error ? "true" : undefined} aria-describedby={describedBy} oninput={(e) => { const t = (e.currentTarget as HTMLInputElement).value; onChange(t ? new Date(`${t}:00+07:00`).toISOString() : null); }} />
			{:else if field.kind === "time"}
				<input {id} type="time" class={cls} value={toClock(value)} readonly={field.readonly} aria-invalid={error ? "true" : undefined} aria-describedby={describedBy} oninput={(e) => onChange(fromClock((e.currentTarget as HTMLInputElement).value))} />
			{:else if field.kind === "json"}
				<textarea {id} rows={field.rows ?? 5} class="{cls} font-mono text-xs" value={value === null || value === undefined ? "" : typeof value === "string" ? value : JSON.stringify(value, null, 2)} readonly={field.readonly} aria-invalid={error ? "true" : undefined} aria-describedby={describedBy} oninput={(e) => { const t = (e.currentTarget as HTMLTextAreaElement).value; try { onChange(t ? JSON.parse(t) : null); } catch { onChange(t); } }}></textarea>
			{:else if field.kind === "tags"}
				<input {id} type="text" class={cls} value={Array.isArray(value) ? value.join(", ") : (value as string) ?? ""} placeholder="Pisahkan dengan koma" readonly={field.readonly} aria-describedby={describedBy} oninput={(e) => onChange((e.currentTarget as HTMLInputElement).value.split(",").map((s) => s.trim()).filter(Boolean))} />
			{:else}
				<input {id} type={field.kind === "email" ? "email" : field.kind === "tel" ? "tel" : field.kind === "url" ? "url" : field.kind === "password" ? "password" : "text"} autocomplete={field.kind === "password" ? "new-password" : "off"} class={cls} value={value === null || value === undefined ? "" : String(value)} placeholder={field.placeholder} readonly={field.readonly} maxlength={field.maxLength} inputmode={field.name === "nik" || field.name === "nisn" ? "numeric" : undefined} aria-invalid={error ? "true" : undefined} aria-describedby={describedBy} oninput={(e) => onChange((e.currentTarget as HTMLInputElement).value)} />
			{/if}
		{/if}
		{#if field.hint}<p id={hintId} class="mt-1 text-xs text-slate-500">{field.hint}</p>{/if}
		{#if error}<p id={errId} class="mt-1 text-xs font-medium text-rose-700" role="alert">{error}</p>{/if}
	</div>
{/if}
