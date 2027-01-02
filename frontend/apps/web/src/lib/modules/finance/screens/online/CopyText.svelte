<script lang="ts">
// A long address with a button that copies it.
import { Button } from "../../../../shared/ui/index";

const { text, label }: { text: string; label: string } = $props();
let copied = $state(false);

async function copy() {
	try {
		await navigator.clipboard.writeText(text);
		copied = true;
	} catch {
		// The text can still be selected by hand.
		copied = false;
	}
}
</script>

<div class="flex flex-col items-start gap-2">
	<code class="block w-full select-all rounded-md border border-slate-200 bg-slate-50 p-3 font-mono text-xs break-all text-slate-900">{text}</code>
	<Button size="sm" icon={copied ? "check" : "copy"} onclick={() => void copy()}>{copied ? "Tersalin" : label}</Button>
</div>
