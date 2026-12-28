<script lang="ts">
// Extracurricular grade of a class: one activity, every student.
import type { Row } from "../../../../shared/core/index";
import { fieldLabelTextClass } from "../../../../shared/ui/form/control";
import EntityPicker from "../../../../app/data/EntityPicker.svelte";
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

let group = $state<string | null>(null);
// svelte-ignore state_referenced_locally
let activity = $state<string | null>(row?.id ? String(row.id) : null);

const context = $derived({
	study_group_id: group,
	extracurricular_id: activity,
});
const source = $derived(
	group && activity
		? `${PATH}?${new URLSearchParams({ study_group_id: group, extracurricular_id: activity })}`
		: null,
);
</script>

<MarkSheet
	title="Isi nilai ekstrakurikuler"
	{source}
	target={PATH}
	{context}
	choices={PREDICATES}
	notes
	pickHint="Pilih ekstrakurikuler dan rombel untuk menampilkan daftar siswa."
	emptyText="Masukkan siswa ke rombel ini dulu, lalu isi nilainya."
	{onClose}
	{onDone}
>
	{#snippet picker(locked)}
		<div>
			<label for="sheet-activity" class="{fieldLabelTextClass} text-sm">Ekstrakurikuler <span class="text-rose-600">*</span></label>
			<EntityPicker id="sheet-activity" table="saf_extracurriculars" value={activity} disabled={locked} placeholder="Cari ekstrakurikuler…" onChange={(value) => (activity = value)} />
		</div>
		<div>
			<label for="sheet-group" class="{fieldLabelTextClass} text-sm">Rombel <span class="text-rose-600">*</span></label>
			<EntityPicker id="sheet-group" table="edu_study_groups" value={group} disabled={locked} placeholder="Cari rombel…" onChange={(value) => (group = value)} />
		</div>
	{/snippet}
</MarkSheet>
