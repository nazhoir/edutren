import { describe, expect, test } from "bun:test";
import { AnswerQueue, type SaveStatus } from "./answerQueue";

function setup(send: (answers: Record<string, unknown>) => Promise<void>) {
	const kept = new Map<string, string>();
	const statuses: SaveStatus[] = [];
	const finals: unknown[] = [];
	const make = () =>
		new AnswerQueue({
			send,
			onStatus: (status) => statuses.push(status),
			isFinal: (error) => (error as Error).message === "habis",
			onFinal: (error) => finals.push(error),
			store: {
				getItem: (key) => kept.get(key) ?? null,
				setItem: (key, value) => void kept.set(key, value),
				removeItem: (key) => void kept.delete(key),
			},
			key: "ujian",
			delayMs: 1,
			retryMs: 1,
		});
	return { make, kept, statuses, finals };
}

const wait = (ms = 15) => new Promise((resolve) => setTimeout(resolve, ms));

describe("antrean jawaban", () => {
	test("hanya jawaban terakhir yang dikirim, lalu antrean kosong", async () => {
		const sent: Record<string, unknown>[] = [];
		const { make, kept } = setup(async (answers) => void sent.push(answers));
		const queue = make();
		queue.set("1", "A");
		queue.set("1", "B");
		queue.set("2", "C");
		expect(kept.size).toBe(1);
		await wait();
		expect(sent).toEqual([{ "1": "B", "2": "C" }]);
		expect(queue.pending.size).toBe(0);
		expect(kept.size).toBe(0);
	});

	test("koneksi putus: dicoba lagi sampai masuk", async () => {
		let tries = 0;
		const { make, statuses } = setup(async () => {
			tries += 1;
			if (tries < 3) throw new Error("jaringan");
		});
		make().set("1", "A");
		await wait(60);
		expect(tries).toBe(3);
		expect(statuses).toContain("failed");
		expect(statuses.at(-1)).toBe("saved");
	});

	test("halaman dimuat ulang saat luring: jawaban masih ada", async () => {
		const { make } = setup(() => Promise.reject(new Error("jaringan")));
		const first = make();
		first.set("1", "A");
		await wait(5);
		first.pause();
		expect([...make().pending]).toEqual([["1", "A"]]);
	});

	test("jawaban yang diubah saat sedang dikirim tetap terkirim", async () => {
		const sent: Record<string, unknown>[] = [];
		let release = () => {};
		const { make } = setup((answers) => {
			sent.push(answers);
			return sent.length === 1
				? new Promise((resolve) => (release = resolve))
				: Promise.resolve();
		});
		const queue = make();
		queue.set("1", "A");
		const flushed = queue.flush();
		queue.set("1", "B");
		release();
		expect(await flushed).toBe(true);
		expect(sent).toEqual([{ "1": "A" }, { "1": "B" }]);
	});

	test("waktu habis: berhenti dan memberi tahu", async () => {
		let tries = 0;
		const { make, finals } = setup(async () => {
			tries += 1;
			throw new Error("habis");
		});
		const queue = make();
		queue.set("1", "A");
		await wait(30);
		expect(finals).toHaveLength(1);
		expect(tries).toBe(1);
		queue.stop();
		queue.set("1", "B");
		expect(queue.pending.size).toBe(0);
	});
});
