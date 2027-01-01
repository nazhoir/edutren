<script lang="ts">
// Further weekly meetings of a class: a day, a time, and a room when it differs.
import { session } from "#lib";
import { DAY_NAMES } from "../../shared/core/index";
import { asMeetings, type Meeting } from "../../shared/core/meetings";
import { controlClass, fieldLabelTextClass } from "../../shared/ui/form/control";
import { Button, Icon } from "../../shared/ui/index";

const {
	id,
	value,
	readonly = false,
	onChange,
}: {
	id: string;
	value: unknown;
	readonly?: boolean;
	onChange: (value: Meeting[]) => void;
} = $props();

/** The first meeting has its own fields, and a week has seven days. */
const MOST = 6;
const rows = $derived(asMeetings(value));
let rooms = $state<string[]>([]);
let asked = false;

const change = (index: number, next: Partial<Meeting>) =>
	onChange(rows.map((row, i) => (i === index ? { ...row, ...next } : row)));

const clock = (minutes: number | null) =>
	minutes === null || minutes === undefined
		? ""
		: `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;

function minutes(text: string): number | null {
	if (!text) return null;
	const [hour, minute] = text.split(":").map(Number);
	return (hour ?? 0) * 60 + (minute ?? 0);
}

async function loadRooms() {
	if (asked) return;
	asked = true;
	// Only a help while typing: without it the field is still a plain text field.
	const found = await session.client
		.api<{ label: string }[]>("/api/v1/refs/rooms?limit=100")
		.catch(() => []);
	rooms = found.map((room) => room.label);
}
</script>

<div class="space-y-3">
	{#each rows as row, index (index)}
		{@const name = `Pertemuan ke-${index + 2}`}
		<div class="border-b border-slate-200 pb-3" role="group" aria-label={name}>
			<div class="flex items-center justify-between gap-2">
				<p class="text-sm font-semibold text-slate-900">{name}</p>
				{#if !readonly}
					<button type="button" class="grid size-11 cursor-pointer place-items-center rounded-md text-slate-600 hover:bg-rose-50 hover:text-rose-700" aria-label="Hapus {name.toLowerCase()}" onclick={() => onChange(rows.filter((_, i) => i !== index))}>
						<Icon name="trash" size={16} />
					</button>
				{/if}
			</div>
			<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
				<div class="col-span-2 sm:col-span-1">
					<label for="{id}-{index}-day" class="text-sm {fieldLabelTextClass}">Hari</label>
					<select id="{id}-{index}-day" class={controlClass} value={String(row.day_of_week ?? "")} disabled={readonly} onchange={(e) => change(index, { day_of_week: Number(e.currentTarget.value) || null })}>
						<option value="">Pilih hari</option>
						{#each [1, 2, 3, 4, 5, 6, 7] as day (day)}<option value={String(day)}>{DAY_NAMES[day % 7]}</option>{/each}
					</select>
				</div>
				<div>
					<label for="{id}-{index}-from" class="text-sm {fieldLabelTextClass}">Jam mulai</label>
					<input id="{id}-{index}-from" type="time" class={controlClass} value={clock(row.starts_minute)} {readonly} oninput={(e) => change(index, { starts_minute: minutes(e.currentTarget.value) })} />
				</div>
				<div>
					<label for="{id}-{index}-to" class="text-sm {fieldLabelTextClass}">Jam selesai</label>
					<input id="{id}-{index}-to" type="time" class={controlClass} value={clock(row.ends_minute)} {readonly} oninput={(e) => change(index, { ends_minute: minutes(e.currentTarget.value) })} />
				</div>
				<div class="col-span-2 sm:col-span-1">
					<label for="{id}-{index}-room" class="text-sm {fieldLabelTextClass}">Ruang</label>
					<input id="{id}-{index}-room" class={controlClass} value={row.room ?? ""} maxlength="60" placeholder="Sama dengan di atas" list="{id}-rooms" autocomplete="off" {readonly} onfocus={() => void loadRooms()} oninput={(e) => change(index, { room: e.currentTarget.value })} />
				</div>
			</div>
		</div>
	{/each}
	<datalist id="{id}-rooms">{#each rooms as room (room)}<option value={room}></option>{/each}</datalist>
	{#if !readonly && rows.length < MOST}
		<Button icon="plus" onclick={() => onChange([...rows, { day_of_week: null, starts_minute: null, ends_minute: null }])}>Tambah pertemuan</Button>
	{/if}
</div>
