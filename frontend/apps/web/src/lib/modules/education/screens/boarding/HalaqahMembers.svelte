<script lang="ts">
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import RosterDialog from "../academic/RosterDialog.svelte";
import { type HalaqahRoster, rosterOf } from "./halaqah";

const { row, onClose, onDone }: ActionPanelProps = $props();

const path = $derived(
	`/boarding/halaqahs/${encodeURIComponent(String(row.id))}`,
);
</script>

<RosterDialog
	group="halaqah"
	person="santri"
	load={async () =>
		rosterOf(
			(await session.client.apiList<{ data: HalaqahRoster }>(`${path}/roster`))
				.data,
		)}
	save={({ add, remove }) =>
		session.client.apiWrite(`${path}/members`, {
			method: "PATCH",
			body: JSON.stringify({ add, remove }),
		})}
	{onClose}
	{onDone}
/>
