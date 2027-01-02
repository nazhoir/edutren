<script lang="ts">
// Which ways to pay are on, and through which connected provider each one goes.
import { session } from "#lib";
import { controlClass } from "../../../../shared/ui/form/control";
import { Banner, Button } from "../../../../shared/ui/index";
import {
	allOn,
	type ChannelSetting,
	type Choice,
	candidates,
	choiceBody,
	choiceOf,
	type GatewaySettings,
	grouped,
	type ProviderCode,
	sameChoice,
	withEdits,
} from "../../online";

interface Props {
	settings: GatewaySettings;
	canWrite: boolean;
	onSaved: (settings: GatewaySettings) => void;
}
const { settings, canWrite, onSaved }: Props = $props();

const names = $derived(
	Object.fromEntries(settings.providers.map(({ provider, label }) => [provider, label])),
);
const connected = $derived<ProviderCode[]>(
	settings.providers.filter(({ connection }) => connection).map(({ provider }) => provider),
);
const saved = $derived(choiceOf(settings.channels));
/** Not saved yet; kept while a provider is checked or connected above. */
let edits = $state.raw<Record<string, ProviderCode | null>>({});
const choice = $derived<Choice>(withEdits(saved, edits, connected));
let busy = $state(false);
let error = $state<string | null>(null);

const changed = $derived(!sameChoice(choice, saved));
const on = $derived(Object.keys(choice).length);

function toggle(channel: ChannelSetting, checked: boolean) {
	const [first] = candidates(channel, connected);
	edits = { ...edits, [channel.method]: checked ? (first ?? null) : null };
}

const needs = (channel: ChannelSetting) =>
	`Hubungkan ${channel.providers.map((provider) => names[provider]).join(" atau ")} untuk memakainya.`;

async function save() {
	busy = true;
	error = null;
	try {
		const { data } = await session.client.apiWrite<GatewaySettings>(
			"/api/v1/invoicing/online-channels",
			{ method: "PUT", body: JSON.stringify(choiceBody(choice)) },
		);
		edits = {};
		onSaved(data);
	} catch (e) {
		error = e instanceof Error ? e.message : "Kanal gagal disimpan.";
	} finally {
		busy = false;
	}
}
</script>

<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5" aria-labelledby="channel-settings">
	<div class="flex flex-wrap items-start gap-3">
		<div class="mr-auto min-w-0">
			<h2 id="channel-settings" class="text-base font-semibold text-slate-900">Kanal yang dipakai</h2>
			<p class="mt-0.5 text-sm text-slate-700">Hanya kanal yang dicentang yang bisa dipilih wali. Pastikan kanalnya juga sudah aktif di akun penyedianya.</p>
		</div>
		{#if canWrite}<Button size="sm" onclick={() => (edits = allOn(settings.channels, connected, choice))}>Nyalakan semua</Button>{/if}
	</div>
	{#if error}<div class="mt-3"><Banner tone="danger">{error}</Banner></div>{/if}
	<div class="mt-4 space-y-5">
		{#each grouped(settings.channels) as group (group.code)}
			<fieldset>
				<legend class="text-sm font-semibold text-slate-900">{group.label}</legend>
				<ul class="mt-1 divide-y divide-slate-100">
					{#each group.channels as channel (channel.method)}
						{@const options = candidates(channel, connected)}
						<li class="flex flex-wrap items-center gap-x-4 gap-y-1 py-1.5">
							<label class="flex min-h-11 min-w-0 flex-1 basis-48 items-center gap-3 text-sm {options.length ? 'cursor-pointer text-slate-900' : 'text-slate-600'}">
								<input type="checkbox" class="size-5 shrink-0 accent-teal-700" checked={channel.method in choice} disabled={!canWrite || options.length === 0} onchange={(event) => toggle(channel, event.currentTarget.checked)} />
								<span class="min-w-0 break-words">{channel.label}{#if options.length === 0}<span class="block text-xs">{needs(channel)}</span>{/if}</span>
							</label>
							{#if channel.method in choice}
								{#if options.length > 1}
									<select class="{controlClass} w-full sm:w-44" aria-label="Penyedia untuk {channel.label}" disabled={!canWrite} value={choice[channel.method]} onchange={(event) => (edits = { ...edits, [channel.method]: event.currentTarget.value as ProviderCode })}>
										{#each options as provider (provider)}<option value={provider}>{names[provider]}</option>{/each}
									</select>
								{:else}
									<span class="text-sm text-slate-700">lewat {names[choice[channel.method] ?? ""]}</span>
								{/if}
							{/if}
						</li>
					{/each}
				</ul>
			</fieldset>
		{/each}
	</div>
	{#if canWrite}
		<div class="mt-4 flex flex-wrap items-center gap-3 border-t border-slate-200 pt-4">
			<Button variant="primary" loading={busy} reason={changed ? null : "Belum ada yang diubah."} onclick={() => void save()}>Simpan kanal</Button>
			{#if changed}<Button variant="ghost" onclick={() => (edits = {})}>Batalkan perubahan</Button>{/if}
			<p class="text-sm text-slate-600" aria-live="polite">{on} kanal menyala{changed ? ", belum disimpan" : ""}</p>
		</div>
	{/if}
</section>
