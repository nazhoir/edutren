<script lang="ts">
// Attendance of one course meeting, everyone in the batch at once.
import type { ActionPanelProps } from "../../../../app/actions";
import { ATTENDANCE } from "./choices";
import MarkSheet from "./MarkSheet.svelte";

const { row, onClose, onDone }: ActionPanelProps = $props();

const address = $derived(
	`/courses/sessions/${encodeURIComponent(String(row.id))}/attendance`,
);
</script>

<MarkSheet
	title="Isi presensi"
	source={address}
	target={address}
	choices={ATTENDANCE}
	person="peserta"
	emptyText="Daftarkan peserta ke angkatan ini dulu, lalu isi presensinya."
	{onClose}
	{onDone}
/>
