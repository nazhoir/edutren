<script lang="ts">
	// Ruang ujian siswa: token → tata tertib → soal (navigasi, ragu-ragu, simpan otomatis, timer) → kirim → hasil.
	import { onDestroy } from "svelte";
	import { dateTimeId, timeId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import QuestionView from "../../widgets/QuestionView.svelte";
	import { mySessions } from "./ctx";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	let token = $state("");
	let tokenError = $state("");
	let tries = $state(0);
	let agreed = $state(false);
	let stage = $state<"token" | "rules">("token");
	let index = $state(0);
	let doubt = $state<Record<string, boolean>>({});
	let confirmSubmit = $state(false);
	let warnings = $state(0);
	let remaining = $state(0);
	let saved = $state(true);
	let timer: ReturnType<typeof setInterval> | undefined;

	const query = createQuery(() => {
		const s = db.get("cbt_exam_sessions", id);
		if (!s) throw new ApiError(404, "NOT_FOUND", "Sesi ujian tidak ditemukan.");
		if (!mySessions().some((x) => x.id === id)) throw new ApiError(403, "PERMISSION_DENIED", "Sesi ini bukan untuk rombel Anda.");
		return s;
	});
	const session = $derived(query.data);
	const exam = $derived(session ? db.get("cbt_exams", session.exam_id) : undefined);
	const questions = $derived(exam ? db.where("cbt_questions", (q) => q.bank_id === exam.bank_id) : []);
	const attempt = $derived(session ? db.first("cbt_student_attempts", (a) => a.session_id === session.id && a.student_id === db.persona.studentId) : undefined);
	const answerOf = (q: Row) => (attempt ? db.first("cbt_attempt_answers", (a) => a.attempt_id === attempt.id && a.question_id === q.id) : undefined);
	const answeredCount = $derived(questions.filter((q) => answerOf(q)?.answer).length);

	$effect(() => {
		if (attempt?.status !== "IN_PROGRESS" || !exam) return;
		remaining = Math.max(60, Number(exam.duration_minutes) * 60 - 6 * 60 - 48);
		timer = setInterval(() => {
			remaining = Math.max(0, remaining - 1);
			if (remaining === 0) void submit(true);
		}, 1000);
		return () => clearInterval(timer);
	});
	onDestroy(() => clearInterval(timer));

	function checkToken() {
		if (!exam) return;
		if (tries >= 3) return;
		if (token.trim().toUpperCase() !== String(exam.token)) {
			tries++;
			tokenError = tries >= 3 ? "Token salah 3 kali. Hubungi pengawas untuk reset login (TOKEN_LOCKED)." : `Token salah (INVALID_TOKEN). Sisa ${3 - tries} percobaan.`;
			return;
		}
		tokenError = "";
		stage = "rules";
	}

	async function start() {
		if (!session) return;
		await perform(() => db.insert("cbt_student_attempts", { session_id: session.id, student_id: db.persona.studentId, started_at: new Date().toISOString(), submitted_at: null, score: null, status: "IN_PROGRESS" }), { success: "Ujian dimulai. Semoga sukses!" });
	}

	function answer(q: Row, value: string) {
		if (!attempt) return;
		saved = false;
		const existing = answerOf(q);
		if (existing) db.update("cbt_attempt_answers", existing.id, { answer: value });
		else db.insert("cbt_attempt_answers", { attempt_id: attempt.id, question_id: q.id, answer: value, is_correct: null });
		setTimeout(() => (saved = true), 300);
	}

	function cheat() {
		if (!attempt) return;
		warnings++;
		db.insert("cbt_anti_cheat_events", { attempt_id: attempt.id, event_type: "FULLSCREEN_EXIT", detail: `Keluar layar penuh (peringatan ${warnings}/3)` });
		if (warnings >= 3) void submit(true);
	}

	async function submit(auto = false) {
		if (!attempt) return;
		clearInterval(timer);
		confirmSubmit = false;
		const hasEssay = questions.some((q) => q.question_type === "ESSAY");
		await perform(() => {
			let correct = 0;
			for (const q of questions) {
				const a = answerOf(q);
				const ok = q.question_type === "ESSAY" ? null : !!a && String(a.answer).trim().toUpperCase() === String(q.answer_key).trim().toUpperCase();
				if (a) db.update("cbt_attempt_answers", a.id, { is_correct: ok });
				if (ok) correct++;
			}
			const objective = questions.filter((q) => q.question_type !== "ESSAY").length;
			return db.update("cbt_student_attempts", attempt.id, { submitted_at: new Date().toISOString(), status: hasEssay ? "SUBMITTED" : "GRADED", score: hasEssay ? null : Math.round((correct / Math.max(1, objective)) * 100) });
		}, { success: auto ? "Waktu habis / pelanggaran: jawaban dikirim otomatis." : "Jawaban terkirim." , successTone: auto ? "warning" : "success" });
	}

	const clock = $derived(`${String(Math.floor(remaining / 60)).padStart(2, "0")}:${String(remaining % 60).padStart(2, "0")}`);
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(s)}
		<div class="mb-4 flex flex-wrap items-center justify-between gap-2">
			<div><a href="/demo/student/ujian" class="text-sm text-teal-800 hover:underline">← Daftar ujian</a><h1 class="text-xl font-semibold">{exam?.title}</h1><p class="text-sm text-slate-600">{s.room} · {exam?.duration_minutes} menit · {questions.length} soal</p></div>
			{#if attempt?.status === "IN_PROGRESS"}<div class="rounded-lg px-4 py-2 text-center {remaining < 300 ? 'bg-rose-50 text-rose-800' : 'bg-slate-900 text-white'}" role="timer" aria-live="off"><p class="text-[11px] uppercase opacity-80">Sisa waktu</p><p class="font-mono text-2xl font-semibold tabular-nums">{clock}</p></div>{/if}
		</div>

		{#if attempt && attempt.status !== "IN_PROGRESS"}
			<section class="mx-auto max-w-md rounded-xl border border-slate-200 bg-white p-6 text-center">
				<span class="mx-auto grid size-14 place-items-center rounded-full bg-emerald-50 text-emerald-700"><Icon name="check-circle" size={30} /></span>
				<h2 class="mt-3 text-lg font-semibold">Jawaban terkirim</h2>
				<p class="text-sm text-slate-600">{dateTimeId(attempt.submitted_at)}</p>
				{#if attempt.status === "GRADED"}<p class="mt-4 text-4xl font-semibold tabular-nums text-teal-800">{attempt.score}</p><p class="text-sm text-slate-600">{Number(attempt.score) >= 75 ? "Tuntas (KKTP 75)" : "Belum tuntas — ikuti remedial di kelas daring"}</p>{:else}<div class="mt-4"><Banner tone="info">Ada soal esai; nilai akhir tampil setelah guru menilai.</Banner></div>{/if}
			</section>
		{:else if s.status === "SCHEDULED"}
			<Banner tone="info" title="Ujian belum dibuka">Sesi dibuka pengawas pada {dateTimeId(exam?.starts_at)}. Siapkan perangkat dan pastikan baterai cukup.</Banner>
		{:else if s.status === "CLOSED" && !attempt}
			<Banner tone="neutral" title="Ujian sudah ditutup">Anda tidak tercatat mengikuti ujian ini. Hubungi wali kelas untuk ujian susulan.</Banner>
		{:else if !attempt}
			<section class="mx-auto max-w-md rounded-xl border border-slate-200 bg-white p-6">
				{#if stage === "token"}
					<h2 class="text-lg font-semibold">Masukkan token</h2>
					<p class="text-sm text-slate-600">Token dibacakan pengawas saat sesi dibuka (demo: {exam?.token}).</p>
					<input bind:value={token} maxlength="6" class="mt-3 min-h-12 w-full rounded-md border px-3 text-center font-mono text-2xl tracking-[0.4em] uppercase {tokenError ? 'border-rose-400' : 'border-slate-300'}" aria-label="Token ujian" aria-invalid={tokenError ? "true" : undefined} onkeydown={(e) => e.key === "Enter" && checkToken()} />
					{#if tokenError}<p class="mt-2 text-sm text-rose-700" role="alert">{tokenError}</p>{/if}
					<div class="mt-4"><Button variant="primary" full reason={tries >= 3 ? "Hubungi pengawas." : token.length < 6 ? "Token 6 karakter." : null} onclick={checkToken}>Lanjut</Button></div>
				{:else}
					<h2 class="text-lg font-semibold">Tata tertib</h2>
					<ul class="mt-2 list-inside list-disc space-y-1 text-sm text-slate-700"><li>Ujian berjalan layar penuh; keluar layar penuh/berpindah tab tercatat.</li><li>3 pelanggaran = jawaban dikirim otomatis.</li><li>Jawaban tersimpan otomatis; jika koneksi putus, lanjutkan dari perangkat yang sama.</li><li>Waktu berjalan sejak tombol Mulai ditekan ({timeId(exam?.ends_at)} batas akhir sesi).</li></ul>
					<label class="mt-4 flex items-center gap-2 text-sm"><input type="checkbox" bind:checked={agreed} class="size-4 accent-teal-700" />Saya memahami dan siap mengerjakan dengan jujur.</label>
					<div class="mt-4"><Button variant="primary" full icon="play" reason={agreed ? null : "Centang persetujuan tata tertib."} onclick={start}>Mulai ujian</Button></div>
				{/if}
			</section>
		{:else}
			{@const q = questions[index]}
			{#if warnings}<div class="mb-3"><Banner tone="danger" title="Peringatan {warnings}/3">Anda keluar dari layar penuh. Pelanggaran ketiga mengirim jawaban otomatis.</Banner></div>{/if}
			<div class="grid gap-4 lg:grid-cols-[1fr_16rem]">
				<section class="rounded-lg border border-slate-200 bg-white p-5">
					{#if q}
						{#key q.id}<QuestionView question={q} number={index + 1} answer={String(answerOf(q)?.answer ?? "")} onAnswer={(v) => answer(q, v)} />{/key}
						<div class="mt-5 flex flex-wrap items-center gap-2 border-t border-slate-100 pt-4">
							<Button icon="chevron-left" reason={index === 0 ? "Soal pertama." : null} onclick={() => index--}>Sebelumnya</Button>
							<label class="flex min-h-11 items-center gap-2 rounded-md border border-amber-300 bg-amber-50 px-3 text-sm text-amber-900"><input type="checkbox" checked={!!doubt[q.id]} onchange={() => (doubt = { ...doubt, [q.id]: !doubt[q.id] })} class="accent-amber-600" />Ragu-ragu</label>
							<span class="text-xs text-slate-500" aria-live="polite">{saved ? "Tersimpan" : "Menyimpan…"}</span>
							<span class="flex-1"></span>
							{#if index < questions.length - 1}<Button variant="primary" iconRight="chevron-right" onclick={() => index++}>Berikutnya</Button>{:else}<Button variant="primary" icon="send" onclick={() => (confirmSubmit = true)}>Selesai</Button>{/if}
						</div>
					{/if}
				</section>
				<aside class="space-y-3">
					<section class="rounded-lg border border-slate-200 bg-white p-3">
						<p class="text-sm font-medium">Nomor soal</p>
						<div class="mt-2 grid grid-cols-5 gap-1.5">
							{#each questions as qq, i (qq.id)}
								{@const ans = !!answerOf(qq)?.answer}
								<button type="button" class="grid size-10 place-items-center rounded text-sm font-medium {i === index ? 'ring-2 ring-teal-600' : ''} {doubt[qq.id] ? 'bg-amber-200 text-amber-900' : ans ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-700'}" aria-label="Soal {i + 1}{ans ? ', terjawab' : ''}{doubt[qq.id] ? ', ragu' : ''}" onclick={() => (index = i)}>{i + 1}</button>
							{/each}
						</div>
						<p class="mt-2 text-xs text-slate-600">{answeredCount}/{questions.length} terjawab</p>
					</section>
					<Button full variant="danger" icon="send" onclick={() => (confirmSubmit = true)}>Kirim jawaban</Button>
					<button type="button" class="w-full rounded-md border border-dashed border-slate-300 px-3 py-2 text-xs text-slate-500 hover:bg-slate-50" onclick={cheat}>Simulasikan keluar layar penuh</button>
				</aside>
			</div>
			<Dialog open={confirmSubmit} title="Kirim jawaban?" size="sm" onClose={() => (confirmSubmit = false)}>
				<p class="text-sm text-slate-700">{answeredCount} dari {questions.length} soal terjawab{Object.values(doubt).filter(Boolean).length ? `, ${Object.values(doubt).filter(Boolean).length} ditandai ragu-ragu` : ""}. Jawaban tidak dapat diubah setelah dikirim.</p>
				{#if answeredCount < questions.length}<div class="mt-3"><Banner tone="warning">{questions.length - answeredCount} soal belum dijawab.</Banner></div>{/if}
				{#snippet footer()}<Button onclick={() => (confirmSubmit = false)}>Periksa lagi</Button><Button variant="primary" icon="send" onclick={() => submit(false)}>Kirim</Button>{/snippet}
			</Dialog>
		{/if}
	{/snippet}
</QueryView>
