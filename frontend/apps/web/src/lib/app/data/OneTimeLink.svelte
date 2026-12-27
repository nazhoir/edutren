<script lang="ts">
// A link that is shown once, for an admin to hand over: copy it, or let the owner scan it.
import Button from "../../shared/ui/Button.svelte";
import { controlMonoClass } from "../../shared/ui/form/control";
import QrCode from "../../shared/ui/QrCode.svelte";

const { url, label }: { url: string; label: string } = $props();

let copied = $state(false);
let field = $state<HTMLInputElement | null>(null);

async function copy() {
	try {
		await navigator.clipboard.writeText(url);
		copied = true;
	} catch {
		// Without clipboard access the link is selected, ready for Ctrl+C.
		field?.select();
	}
}
</script>

<div class="flex flex-wrap items-start gap-4">
	<div class="w-32 shrink-0 rounded-md border border-slate-200 bg-white p-1"><QrCode value={url} label="QR {label}" /></div>
	<div class="min-w-0 flex-1 basis-56 space-y-2">
		<input
			bind:this={field}
			readonly
			value={url}
			aria-label={label}
			onfocus={(event) => event.currentTarget.select()}
			class={controlMonoClass}
		/>
		<Button icon={copied ? "check" : "copy"} onclick={() => void copy()}>{copied ? "Link disalin" : "Salin link"}</Button>
		<p class="text-xs text-slate-600">Berikan langsung kepada pemilik akun. Link ini hanya tampil sekali dan hanya bisa dipakai sekali.</p>
	</div>
</div>
