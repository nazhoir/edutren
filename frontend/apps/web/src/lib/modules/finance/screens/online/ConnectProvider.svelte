<script lang="ts">
// The keys of one provider. They are tried at the provider before anything is saved.
import { session } from "#lib";
import { errorCode, errorText } from "../../../services/google-workspace/api";
import { controlClass } from "../../../../shared/ui/form/control";
import PasswordInput from "../../../../shared/ui/form/PasswordInput.svelte";
import { Banner, Button, confirmDialog, Dialog } from "../../../../shared/ui/index";
import { type GatewaySettings, PROVIDER_GUIDE, type ProviderStatus } from "../../online";

interface Props {
	target: ProviderStatus;
	onClose: () => void;
	onSaved: (settings: GatewaySettings) => void;
}
const { target, onClose, onSaved }: Props = $props();

const guide = $derived(PROVIDER_GUIDE[target.provider]);
// svelte-ignore state_referenced_locally
let mode = $state<"TEST" | "LIVE">(target.connection?.mode ?? "LIVE");
let keys = $state({ client_id: "", secret: "", callback_token: "" });
let busy = $state(false);
let error = $state<string | null>(null);
const missing = $derived(
	guide.fields.find(({ name }) => !keys[name].trim())?.label ?? null,
);

async function save(force = false): Promise<void> {
	if (busy) return;
	if (missing) {
		error = `Isi ${missing}.`;
		return;
	}
	busy = true;
	error = null;
	const sent = Object.fromEntries(
		guide.fields.map(({ name }) => [name, keys[name].trim()]),
	);
	try {
		const { data } = await session.client.apiWrite<GatewaySettings>(
			`/api/v1/invoicing/gateways/${target.provider.toLowerCase()}`,
			{ method: "PUT", body: JSON.stringify({ mode, ...sent, ...(force ? { force } : {}) }) },
		);
		onSaved(data);
	} catch (e) {
		busy = false;
		if (errorCode(e) === "GATEWAY_PAYMENTS_OPEN" && !force) {
			const accepted = await confirmDialog({
				title: `Ganti kunci ${target.label}?`,
				message: errorText(e, ""),
				confirmLabel: "Ganti kunci",
				tone: "danger",
			});
			if (accepted) await save(true);
			return;
		}
		error = errorText(e, `${target.label} gagal dihubungkan.`);
	} finally {
		busy = false;
	}
}
</script>

<Dialog open title={target.connection ? `Ganti kunci ${target.label}` : `Hubungkan ${target.label}`} {onClose}>
	<form id="connect-provider" class="space-y-4 text-sm text-slate-700" novalidate onsubmit={(event) => { event.preventDefault(); void save(); }}>
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		<p>{guide.where} <a class="font-medium text-teal-800 underline underline-offset-2" href={guide.dashboard} target="_blank" rel="noopener noreferrer">Buka dashboard {target.label}</a></p>
		<fieldset>
			<legend class="mb-1.5 font-medium text-slate-800">Kunci ini untuk</legend>
			<div class="grid gap-2 sm:grid-cols-2">
				{#each [{ value: "LIVE", label: "Sungguhan", hint: "Uang masuk ke rekening sekolah" }, { value: "TEST", label: "Uji coba", hint: "Hanya petugas yang melihat kanalnya" }] as option (option.value)}
					<label class="flex cursor-pointer items-start gap-3 rounded-lg border px-3 py-2.5 {mode === option.value ? 'border-teal-600 bg-teal-50' : 'border-slate-300 bg-white'}">
						<input type="radio" name="gateway-mode" class="mt-0.5 size-4 accent-teal-700" value={option.value} bind:group={mode} />
						<span><span class="block font-medium text-slate-900">{option.label}</span><span class="text-xs text-slate-600">{option.hint}</span></span>
					</label>
				{/each}
			</div>
		</fieldset>
		{#each guide.fields as field (field.name)}
			{#if field.name === "client_id"}
				<div>
					<label class="mb-1 block font-medium text-slate-800" for="gateway-client">{field.label}</label>
					<input id="gateway-client" class={controlClass} autocomplete="off" spellcheck="false" placeholder={field.placeholder} bind:value={keys[field.name]} />
				</div>
			{:else}
				<PasswordInput label={field.label} bind:value={keys[field.name]} />
			{/if}
		{/each}
		<p class="text-xs text-slate-600">Kunci dicoba dulu ke {target.label}, lalu disimpan terenkripsi di server ini dan tidak pernah ditampilkan lagi.</p>
	</form>
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Batal</Button>
		<Button variant="primary" loading={busy} reason={missing ? `Isi ${missing}.` : null} onclick={() => (document.getElementById("connect-provider") as HTMLFormElement | null)?.requestSubmit()}>{target.connection ? "Ganti kunci" : "Hubungkan"}</Button>
	{/snippet}
</Dialog>
