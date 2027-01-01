<script lang="ts">
// Question banks other institutions of the foundation share. A copy becomes the school's own bank,
// so changing it does not touch the original.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { viewHref } from "../../../app/viewSlugs";
import { Banner, Button, confirmDialog, EmptyState, PageHeader } from "../../../shared/ui/index";

const { code }: { code: string; viewKey: string } = $props();

interface SharedBank {
	id: string;
	name: string;
	subject: string;
	institution_name: string;
	question_count: number;
}

let rows = $state<SharedBank[] | null>(null);
let next = $state<string | null>(null);
let error = $state<string | null>(null);
let problem = $state<string | null>(null);
let copied = $state<{ id: string; name: string } | null>(null);
let busy = $state<string | null>(null);

async function load(cursor?: string) {
	error = null;
	try {
		const page = await session.client.apiList<{ data: SharedBank[]; meta?: { next_cursor?: string | null } }>(
			"/cbt/shared-banks",
			cursor ? `cursor=${encodeURIComponent(cursor)}` : "",
		);
		rows = cursor ? [...(rows ?? []), ...page.data] : page.data;
		next = page.meta?.next_cursor ?? null;
	} catch (e) {
		error = e instanceof Error ? e.message : "Bank bersama gagal dimuat.";
	}
}

async function copy(bank: SharedBank) {
	if (
		!(await confirmDialog({
			title: `Salin ${bank.name}?`,
			message: `${bank.question_count} soal beserta kuncinya disalin menjadi bank milik lembaga ini.`,
			confirmLabel: "Salin",
			tone: "primary",
		}))
	)
		return;
	busy = bank.id;
	problem = null;
	try {
		const { data } = await session.client.apiWrite<{ id: string; name: string }>(
			`/cbt/shared-banks/${encodeURIComponent(bank.id)}/copy`,
			{ method: "POST" },
		);
		copied = data;
	} catch (e) {
		problem = e instanceof Error ? e.message : "Bank gagal disalin.";
	} finally {
		busy = null;
	}
}

onMount(() => void load());
</script>

<PageHeader title="Bank dari lembaga lain" description="Bank soal yang dibagikan lembaga lain di yayasan Anda." icon="share" crumbs={[{ label: "Ujian CBT", href: `/modules/${code}` }, { label: "Bank dari lembaga lain" }]} />

<div class="space-y-4">
	{#if copied}
		<Banner tone="success">
			{copied.name} sudah menjadi bank lembaga ini.
			{#snippet actions()}<Button size="sm" href="{viewHref('cbt', 'bank-soal')}/{copied?.id}">Buka bank</Button>{/snippet}
		</Banner>
	{/if}
	{#if problem}<Banner tone="danger">{problem}</Banner>{/if}
	{#if error}
		<ErrorState message={error} onRetry={() => void load()} />
	{:else if !rows}
		<LoadingState label="Memuat bank soal…" />
	{:else if rows.length === 0}
		<EmptyState icon="database" title="Belum ada bank yang dibagikan" description="Lembaga lain membagikan banknya lewat pilihan Bagikan ke lembaga lain pada bank soal." />
	{:else}
		<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
			{#each rows as bank (bank.id)}
				<li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
					<div class="min-w-0 flex-1 basis-60">
						<p class="font-medium break-words text-slate-900">{bank.name}</p>
						<p class="text-sm text-slate-600">{bank.subject} · {bank.question_count} soal · {bank.institution_name}</p>
					</div>
					<Button icon="copy" loading={busy === bank.id} label="Salin {bank.name}" onclick={() => void copy(bank)}>Salin ke bank kami</Button>
				</li>
			{/each}
		</ul>
		{#if next}<Button onclick={() => void load(next ?? undefined)}>Muat lagi</Button>{/if}
	{/if}
</div>
