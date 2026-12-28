// Sends answers to the server while the student works. An answer leaves the queue only after the
// server has it, and the queue is kept on the device, so a dead connection or a refresh loses
// nothing.
export type SaveStatus = "saved" | "waiting" | "saving" | "failed";

export interface QueueOptions {
	send: (answers: Record<string, unknown>) => Promise<void>;
	onStatus: (status: SaveStatus) => void;
	/** Whether the server will never take this again (time is up, session closed). */
	isFinal: (error: unknown) => boolean;
	onFinal: (error: unknown) => void;
	store: Pick<Storage, "getItem" | "setItem" | "removeItem">;
	key: string;
	delayMs?: number;
	retryMs?: number;
}

export class AnswerQueue {
	readonly pending = new Map<string, unknown>();
	#options: QueueOptions;
	#timer: ReturnType<typeof setTimeout> | undefined;
	#sending: Promise<boolean> | null = null;
	#stopped = false;

	constructor(options: QueueOptions) {
		this.#options = options;
		try {
			const kept = JSON.parse(options.store.getItem(options.key) ?? "{}");
			for (const [id, value] of Object.entries(kept))
				this.pending.set(id, value);
		} catch {
			// Unreadable leftovers are not worth stopping an exam for.
		}
	}

	set(id: string, value: unknown) {
		if (this.#stopped) return;
		this.pending.set(id, value);
		this.#keep();
		if (!this.#sending) this.#options.onStatus("waiting");
		this.#schedule(this.#options.delayMs ?? 1200);
	}

	/** Send what is waiting now. `true` when the server has everything. */
	async flush(): Promise<boolean> {
		clearTimeout(this.#timer);
		if (this.#sending) await this.#sending;
		if (this.#stopped || this.pending.size === 0) return true;
		this.#sending = this.#send();
		const done = await this.#sending;
		this.#sending = null;
		return done && (this.pending.size === 0 || this.flush());
	}

	/** Nothing is sent or kept anymore. */
	stop() {
		this.#stopped = true;
		clearTimeout(this.#timer);
		this.pending.clear();
		try {
			this.#options.store.removeItem(this.#options.key);
		} catch {
			// See `#keep`.
		}
	}

	/** Leave the page: the timer ends, the queue on the device stays. */
	pause() {
		clearTimeout(this.#timer);
	}

	#schedule(ms: number) {
		clearTimeout(this.#timer);
		this.#timer = setTimeout(() => void this.flush(), ms);
	}

	#keep() {
		const { store, key } = this.#options;
		try {
			if (this.pending.size === 0) store.removeItem(key);
			else store.setItem(key, JSON.stringify(Object.fromEntries(this.pending)));
		} catch {
			// Storage may be full or blocked; the server still gets the answers.
		}
	}

	async #send(): Promise<boolean> {
		const batch = new Map(this.pending);
		this.#options.onStatus("saving");
		try {
			await this.#options.send(Object.fromEntries(batch));
		} catch (error) {
			if (this.#stopped) return false;
			if (this.#options.isFinal(error)) {
				this.#options.onFinal(error);
				return false;
			}
			this.#options.onStatus("failed");
			this.#schedule(this.#options.retryMs ?? 5000);
			return false;
		}
		// An answer changed while it was on its way still has to go.
		for (const [id, value] of batch)
			if (this.pending.get(id) === value) this.pending.delete(id);
		if (this.#stopped) return true;
		this.#keep();
		this.#options.onStatus(this.pending.size === 0 ? "saved" : "waiting");
		return true;
	}
}
