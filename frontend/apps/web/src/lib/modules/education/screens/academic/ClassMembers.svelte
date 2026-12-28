<script lang="ts">
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import type { ClassRoster } from "./classMembers";
import RosterDialog from "./RosterDialog.svelte";

const { row, onClose, onDone }: ActionPanelProps = $props();

const path = $derived(
	`/academic/study-groups/${encodeURIComponent(String(row.id))}`,
);
</script>

<RosterDialog
	group="rombel"
	load={async () =>
		(await session.client.apiList<{ data: ClassRoster }>(`${path}/roster`)).data}
	save={(changes) =>
		session.client.apiWrite(`${path}/members`, {
			method: "PATCH",
			body: JSON.stringify(changes),
		})}
	{onClose}
	{onDone}
/>
