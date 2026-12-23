<script lang="ts">
import Button from "./Button.svelte";
import { answerConfirm, confirmState } from "./confirm.svelte";
import Dialog from "./Dialog.svelte";

const request = $derived(confirmState.current);
</script>

<Dialog
	open={Boolean(request)}
	title={request?.title ?? ""}
	size="sm"
	role="alertdialog"
	onClose={() => answerConfirm(false)}
>
	<p class="text-sm whitespace-pre-line text-slate-700">
		{request?.message ?? "Tindakan ini tidak dapat dibatalkan."}
	</p>
	{#snippet footer()}
		<Button onclick={() => answerConfirm(false)}>{request?.cancelLabel ?? "Batal"}</Button>
		<Button
			variant={request?.tone === "primary" ? "primary" : "danger"}
			onclick={() => answerConfirm(true)}
		>
			{request?.confirmLabel ?? "Hapus"}
		</Button>
	{/snippet}
</Dialog>
