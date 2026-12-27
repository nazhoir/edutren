<script lang="ts">
// Structured range-table editor for curriculum `grading_scale_config`
// (`min`, `max`, `letter`, `label`). Saves `{ ranges: [...] }` or `{}` when empty.
import { controlClass } from "../../shared/ui/form/control";
import { Icon } from "../../shared/ui/index";
import {
	cloneRanges,
	emptyRange,
	GRADING_SCALE_PRESETS,
	type GradingScaleRange,
	parseGradingScale,
	serializeGradingScale,
	validateGradingScale,
} from "./gradingScale";

interface Props {
	id: string;
	value: unknown;
	readonly?: boolean;
	describedBy?: string;
	suppressError?: boolean;
	onChange: (value: Record<string, unknown>) => void;
}

const {
	id,
	value,
	readonly = false,
	describedBy,
	suppressError = false,
	onChange,
}: Props = $props();

let rows = $state<GradingScaleRange[]>([]);
let extras = $state<Record<string, unknown>>({});
let lastSerialized = "";

$effect(() => {
	const incomingKey = JSON.stringify(value ?? {});
	if (incomingKey !== lastSerialized) {
		const parsed = parseGradingScale(value);
		rows = parsed.ranges;
		extras = parsed.extras;
		lastSerialized = incomingKey;
	}
});

const localError = $derived(validateGradingScale(rows));
const extraKeyCount = $derived(Object.keys(extras).length);

function emit(nextRows: GradingScaleRange[]) {
	rows = nextRows;
	const invalid = validateGradingScale(nextRows) !== null;
	const payload = invalid
		? { ...extras, ranges: nextRows }
		: serializeGradingScale(nextRows, extras);
	lastSerialized = JSON.stringify(payload);
	onChange(payload);
}

function updateRow(
	index: number,
	field: keyof GradingScaleRange,
	nextValue: string,
) {
	const next = rows.map((row, idx) =>
		idx === index ? { ...row, [field]: nextValue } : row,
	);
	emit(next);
}

function addRow() {
	emit([...rows, emptyRange()]);
}

function removeRow(index: number) {
	emit(rows.filter((_, idx) => idx !== index));
}

function applyPreset(ranges: readonly GradingScaleRange[]) {
	emit(cloneRanges(ranges));
}

function clearRows() {
	emit([]);
}
</script>

<div class="space-y-3 rounded-lg border border-slate-200 bg-slate-50/70 p-3 sm:p-4" aria-describedby={describedBy}>
	{#if !readonly}
		<div class="flex flex-wrap items-center gap-2">
			<span class="text-xs font-medium text-slate-600">Templat cepat:</span>
			{#each GRADING_SCALE_PRESETS as preset (preset.key)}
				<button
					type="button"
					onclick={() => applyPreset(preset.ranges)}
					class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-3 text-xs font-medium text-slate-800 hover:bg-slate-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700"
				>
					{preset.label}
				</button>
			{/each}
			{#if rows.length > 0}
				<button
					type="button"
					onclick={clearRows}
					class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-3 text-xs font-medium text-slate-700 hover:bg-rose-50 hover:text-rose-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700"
				>
					Kosongkan
				</button>
			{/if}
		</div>
	{/if}

	{#if extraKeyCount > 0}
		<p class="rounded-md border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-900">
			Data ini memiliki {extraKeyCount} pengaturan tambahan di luar tabel rentang. Pengaturan tersebut tetap dipertahankan saat menyimpan.
		</p>
	{/if}

	{#if rows.length === 0}
		<p class="rounded-md border border-dashed border-slate-300 bg-white px-3 py-4 text-center text-xs text-slate-600">
			Belum ada rentang nilai. Pilih templat cepat di atas atau tambahkan baris rentang secara manual.
		</p>
	{:else}
		<div class="hidden grid-cols-[minmax(0,5.5rem)_minmax(0,5.5rem)_minmax(0,6rem)_1fr_2.75rem] gap-2 px-1 text-xs font-medium text-slate-600 sm:grid">
			<span>Min</span>
			<span>Maks</span>
			<span>Huruf</span>
			<span>Predikat</span>
			<span class="sr-only">Aksi</span>
		</div>

		<div class="space-y-2">
			{#each rows as row, index (index)}
				<div class="grid grid-cols-2 items-end gap-2 rounded-md border border-slate-200 bg-white p-2.5 sm:grid-cols-[minmax(0,5.5rem)_minmax(0,5.5rem)_minmax(0,6rem)_1fr_2.75rem] sm:border-0 sm:bg-transparent sm:p-0">
					<div>
						<label for={`${id}-min-${index}`} class="mb-1 block text-xs font-medium text-slate-700 sm:sr-only">
							Min
						</label>
						<input
							id={`${id}-min-${index}`}
							type="number"
							inputmode="numeric"
							min="0"
							max="100"
							step="1"
							placeholder="0"
							aria-label={`Nilai minimum baris ${index + 1}`}
							class="{controlClass} tabular-nums"
							value={row.min}
							disabled={readonly}
							oninput={(e) => updateRow(index, "min", (e.currentTarget as HTMLInputElement).value)}
						/>
					</div>

					<div>
						<label for={`${id}-max-${index}`} class="mb-1 block text-xs font-medium text-slate-700 sm:sr-only">
							Maks
						</label>
						<input
							id={`${id}-max-${index}`}
							type="number"
							inputmode="numeric"
							min="0"
							max="100"
							step="1"
							placeholder="100"
							aria-label={`Nilai maksimum baris ${index + 1}`}
							class="{controlClass} tabular-nums"
							value={row.max}
							disabled={readonly}
							oninput={(e) => updateRow(index, "max", (e.currentTarget as HTMLInputElement).value)}
						/>
					</div>

					<div class="col-span-2 sm:col-span-1">
						<label for={`${id}-letter-${index}`} class="mb-1 block text-xs font-medium text-slate-700 sm:sr-only">
							Huruf
						</label>
						<input
							id={`${id}-letter-${index}`}
							type="text"
							maxlength="4"
							placeholder="A"
							aria-label={`Huruf nilai baris ${index + 1}`}
							class={controlClass}
							value={row.letter}
							disabled={readonly}
							oninput={(e) => updateRow(index, "letter", (e.currentTarget as HTMLInputElement).value)}
						/>
					</div>

					<div class="col-span-2 sm:col-span-1">
						<label for={`${id}-label-${index}`} class="mb-1 block text-xs font-medium text-slate-700 sm:sr-only">
							Predikat
						</label>
						<input
							id={`${id}-label-${index}`}
							type="text"
							maxlength="40"
							placeholder="Mis. Sangat baik"
							aria-label={`Predikat baris ${index + 1}`}
							class={controlClass}
							value={row.label}
							disabled={readonly}
							oninput={(e) => updateRow(index, "label", (e.currentTarget as HTMLInputElement).value)}
						/>
					</div>

					{#if !readonly}
						<div class="col-span-2 flex justify-end sm:col-span-1">
							<button
								type="button"
								onclick={() => removeRow(index)}
								aria-label={`Hapus rentang nilai baris ${index + 1}`}
								class="inline-flex min-h-11 min-w-11 cursor-pointer items-center justify-center gap-1 rounded-md border border-slate-300 bg-white px-2 text-xs font-medium text-slate-600 hover:bg-rose-50 hover:text-rose-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700 sm:px-0"
							>
								<Icon name="trash" size={16} />
								<span class="sm:sr-only">Hapus</span>
							</button>
						</div>
					{/if}
				</div>
			{/each}
		</div>
	{/if}

	{#if localError && !suppressError}
		<p class="flex items-center gap-1.5 text-xs font-medium text-rose-700" role="alert">
			<Icon name="alert" size={14} /> {localError}
		</p>
	{/if}

	{#if !readonly}
		<div>
			<button
				type="button"
				onclick={addRow}
				class="inline-flex min-h-11 cursor-pointer items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 text-xs font-medium text-slate-800 hover:bg-slate-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700"
			>
				<Icon name="plus" size={15} /> Tambah rentang
			</button>
		</div>
	{/if}
</div>
