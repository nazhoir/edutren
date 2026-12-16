<script lang="ts">
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { titleOf } from "../../data/titles";
	import { availableActions, type RowAction } from "../../data/workflows";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import ProctorBoard from "../../widgets/ProctorBoard.svelte";
	import { myGroups } from "./ctx";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
	const query = createQuery(() => {
		const s = db.get("cbt_exam_sessions", id);
		if (!s) throw new ApiError(404, "NOT_FOUND", "Sesi ujian tidak ditemukan.");
		if (!myGroups().some((g) => g.id === s.study_group_id)) throw new ApiError(403, "PERMISSION_DENIED", "Anda bukan pengawas sesi ini.");
		return s;
	});
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(s)}
		<PageHeader title={titleOf("cbt_exam_sessions", s)} description="Pengawasan langsung · data diperbarui otomatis" icon="eye" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Ujian", href: "/demo/teacher/ujian" }, { label: "Pengawasan" }]}>
			{#snippet meta()}<StatusBadge value={s.status} size="md" />{/snippet}
			{#snippet actions()}{#each availableActions("cbt_exam_sessions", s) as a (a.key)}<Button variant={a.tone === "danger" ? "danger" : "primary"} onclick={() => { target = [s]; action = a; }}>{a.label}</Button>{/each}{/snippet}
		</PageHeader>
		<ProctorBoard session={s} area="guru" />
		<ActionDialog table="cbt_exam_sessions" rows={target} {action} onClose={() => (action = null)} />
	{/snippet}
</QueryView>
