<script lang="ts">
	import { dateTimeId, relative } from "../core/format";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { refLabel } from "../data/titles";
	import EmptyState from "./EmptyState.svelte";
	import Icon from "./Icon.svelte";

	interface Props {
		entityId?: string;
		rows?: Row[];
		limit?: number;
	}

	const { entityId, rows, limit = 30 }: Props = $props();
	const items = $derived([...(rows ?? db.where("core_audit_logs", (r) => r.entity_id === entityId))].sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))).slice(0, limit));
</script>

{#if items.length === 0}
	<EmptyState compact icon="history" title="Belum ada riwayat" description="Setiap perubahan dan aksi pada data ini akan tercatat di sini (audit gateway)." />
{:else}
	<ol class="relative space-y-4 border-l border-slate-200 pl-5">
		{#each items as item (item.id)}
			<li class="relative">
				<span class="absolute -left-[27px] top-0.5 grid size-5 place-items-center rounded-full border border-slate-200 bg-white text-slate-500"><Icon name="dot" size={14} /></span>
				<p class="text-sm text-slate-900"><span class="font-mono text-xs font-semibold text-slate-700">{item.action}</span>{#if item.detail} · {item.detail}{/if}</p>
				<p class="mt-0.5 text-xs text-slate-500">{refLabel("core_users", item.user_id)} · <time datetime={String(item.created_at)} title={dateTimeId(item.created_at)}>{relative(item.created_at)}</time> · IP {item.ip_address ?? "—"}</p>
			</li>
		{/each}
	</ol>
{/if}
