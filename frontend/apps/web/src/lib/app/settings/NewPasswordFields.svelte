<script lang="ts">
// Choosing a password: the field, how strong it is, and a repeat. Used for activation and reset.
import PasswordInput from "../../shared/ui/form/PasswordInput.svelte";
import Progress from "../../shared/ui/Progress.svelte";

interface Props {
	password: string;
	confirm: string;
	/** Prefix of the field ids, one per page. */
	prefix: string;
}

let {
	password = $bindable(),
	confirm = $bindable(),
	prefix,
}: Props = $props();

const STRENGTH = ["sangat lemah", "lemah", "cukup", "kuat", "sangat kuat"];
const score = $derived(
	[
		password.length >= 8,
		/[a-z]/.test(password) && /[A-Z]/.test(password),
		/\d/.test(password),
		/[^A-Za-z0-9]/.test(password),
	].filter(Boolean).length,
);
const mismatch = $derived(confirm.length > 0 && confirm !== password);
</script>

<PasswordInput id="{prefix}-password" label="Kata sandi baru" bind:value={password} />
<Progress
	value={score}
	max={4}
	tone={score >= 3 ? "success" : score >= 2 ? "warning" : "danger"}
	label="Kekuatan: {STRENGTH[score]}"
/>
<PasswordInput
	id="{prefix}-confirm"
	label="Ulangi kata sandi"
	bind:value={confirm}
	invalid={mismatch}
	describedby="{prefix}-confirm-hint"
/>
<p id="{prefix}-confirm-hint" class="text-xs text-rose-700" aria-live="polite">
	{mismatch ? "Belum sama dengan kata sandi baru." : ""}
</p>
