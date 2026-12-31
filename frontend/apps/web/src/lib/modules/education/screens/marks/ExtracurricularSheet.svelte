<script lang="ts">
// Extracurricular grades of this semester: one activity the account coaches, every member.
import { onMount } from "svelte";
import { session } from "#lib";
import type { Row } from "../../../../shared/core/index";
import {
	controlClass,
	fieldLabelTextClass,
} from "../../../../shared/ui/form/control";
import { PREDICATES } from "./choices";
import MarkSheet from "./MarkSheet.svelte";

const {
	row = null,
	onClose,
	onDone,
}: {
	/** The activity, when the sheet is opened from its row. */
	row?: Row | null;
	onClose: () => void;
	onDone: (message: string) => void;
} = $props();

const PATH = "/academic/extracurricular-grades/sheet";

interface CoachedActivity {
	id: string;
	name: string;
	member_count: number;
}
let activities = $state<CoachedActivity[]>([]);
let error = $state<string | null>(null);
// svelte-ignore state_referenced_locally
let activity = $state(row?.id ? String(row.id) : "");

onMount(async () => {
	try {
		activities = await session.client.api<CoachedActivity[]>(
			"/student_affairs/extracurriculars/mine",
		);
		if (!activity && activities.length === 1) activity = activities[0].id;
	} catch (e) {
		error = e instanceof Error ? e.message : "Daftar ekskul gagal dimuat.";
	}
});

const source = $derived(
	activity
		? `${PATH}?${new URLSearchParams({ extracurricular_id: activity })}`
		: null,
);
</script>

<MarkSheet
	title="Isi nilai ekstrakurikuler"
	{source}
	target={PATH}
	context={{ extracurricular_id: activity }}
	choices={PREDICATES}
	notes
	person="peserta"
	pickHint="Pilih ekstrakurikuler untuk menampilkan pesertanya."
	emptyText="Belum ada peserta semester ini. Pilih dulu lewat tombol Pilih peserta di menu Ekstrakurikuler, modul Kesiswaan."
	{onClose}
	{onDone}
>
	{#snippet picker(locked)}
		<div class="sm:col-span-2">
			<label for="sheet-activity" class="{fieldLabelTextClass} text-sm">Ekstrakurikuler <span class="text-rose-600">*</span></label>
			<select id="sheet-activity" class={controlClass} disabled={locked} aria-describedby={error ? "sheet-activity-error" : undefined} bind:value={activity}>
				<option value="" disabled>Pilih ekstrakurikuler yang Anda bina</option>
				{#each activities as one (one.id)}<option value={one.id}>{one.name} ({one.member_count} peserta)</option>{/each}
			</select>
			{#if error}<p id="sheet-activity-error" class="mt-1 text-xs font-medium text-rose-700">{error}</p>{/if}
		</div>
	{/snippet}
</MarkSheet>
