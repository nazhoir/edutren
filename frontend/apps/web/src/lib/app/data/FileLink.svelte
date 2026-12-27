<script lang="ts">
// Download button for a stored file of a record.
import { Icon } from "../../shared/ui/index";
import { downloadFile } from "./privateFile";

const { file }: { file: string } = $props();
let busy = $state(false);
let error = $state<string | null>(null);

async function download() {
	busy = true;
	error = null;
	try {
		await downloadFile(file);
	} catch (e) {
		error = e instanceof Error ? e.message : "Berkas gagal diunduh.";
	} finally {
		busy = false;
	}
}
</script>

<button
	type="button"
	class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-md px-2 text-sm font-medium text-teal-800 hover:bg-teal-50 disabled:cursor-not-allowed disabled:opacity-60"
	disabled={busy}
	onclick={() => void download()}
>
	<Icon name="download" size={15} />
	{busy ? "Menyiapkan…" : "Unduh berkas"}
</button>
{#if error}<p class="mt-1 text-xs text-rose-700" role="alert">{error}</p>{/if}
