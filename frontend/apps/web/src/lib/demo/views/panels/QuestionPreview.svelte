<script lang="ts">
	import { enumLabel } from "../../core/labels";
	import Banner from "../../ui/Banner.svelte";
	import QuestionView from "../../widgets/QuestionView.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	let answer = $state("");
</script>

<div class="grid gap-4 lg:grid-cols-2">
	<section class="rounded-lg border border-slate-200 bg-white p-4"><h3 class="mb-3 text-sm font-semibold">Tampilan peserta ({enumLabel(row.question_type)})</h3><QuestionView question={row} number={1} {answer} onAnswer={(v) => (answer = v)} /></section>
	<section class="space-y-3 rounded-lg border border-slate-200 bg-white p-4"><h3 class="text-sm font-semibold">Dengan kunci jawaban</h3><QuestionView question={row} number={1} showKey /><Banner tone="info">Kunci tidak pernah dikirim ke peramban peserta; penilaian dilakukan server (WP-2.3).</Banner></section>
</div>
