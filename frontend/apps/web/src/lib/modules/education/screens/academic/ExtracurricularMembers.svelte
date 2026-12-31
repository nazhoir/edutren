<script lang="ts">
// The coach picks who takes part this semester; only they can be graded afterwards.
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import type { ClassRoster } from "./classMembers";
import RosterDialog from "./RosterDialog.svelte";

const { row, onClose, onDone }: ActionPanelProps = $props();

const path = $derived(
	`/student_affairs/extracurriculars/${encodeURIComponent(String(row.id))}/members`,
);
</script>

<RosterDialog
	group="ekstrakurikuler"
	load={async () =>
		(await session.client.apiList<{ data: ClassRoster }>(path)).data}
	save={({ add, remove }) =>
		session.client.apiWrite(path, {
			method: "PATCH",
			body: JSON.stringify({ add, remove }),
		})}
	{onClose}
	{onDone}
/>
