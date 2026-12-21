// Deterministic PRNG so sample data is the same on the server (SSR) and in the browser.

export class Rng {
	private state: number;

	constructor(seed: number | string) {
		this.state = typeof seed === "number" ? seed >>> 0 : hashString(seed);
		if (this.state === 0) this.state = 0x9e3779b9;
	}

	/** mulberry32 */
	next(): number {
		this.state = (this.state + 0x6d2b79f5) >>> 0;
		let t = this.state;
		t = Math.imul(t ^ (t >>> 15), t | 1);
		t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
		return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
	}

	int(min: number, max: number): number {
		return Math.floor(this.next() * (max - min + 1)) + min;
	}

	chance(p: number): boolean {
		return this.next() < p;
	}

	pick<T>(items: readonly T[]): T {
		return items[Math.floor(this.next() * items.length)] as T;
	}

	weighted<T>(items: readonly (readonly [T, number])[]): T {
		const total = items.reduce((sum, [, w]) => sum + w, 0);
		let roll = this.next() * total;
		for (const [item, weight] of items) {
			roll -= weight;
			if (roll <= 0) return item;
		}
		return items[items.length - 1]![0];
	}

	shuffle<T>(items: readonly T[]): T[] {
		const copy = [...items];
		for (let i = copy.length - 1; i > 0; i--) {
			const j = Math.floor(this.next() * (i + 1));
			[copy[i], copy[j]] = [copy[j] as T, copy[i] as T];
		}
		return copy;
	}

	sample<T>(items: readonly T[], count: number): T[] {
		return this.shuffle(items).slice(0, Math.min(count, items.length));
	}

	digits(length: number): string {
		let out = "";
		for (let i = 0; i < length; i++) out += String(this.int(0, 9));
		return out;
	}

	hex(length: number): string {
		let out = "";
		for (let i = 0; i < length; i++) out += "0123456789abcdef"[this.int(0, 15)];
		return out;
	}

	uuid(): string {
		const h = this.hex(32);
		return `${h.slice(0, 8)}-${h.slice(8, 12)}-7${h.slice(13, 16)}-${"89ab"[this.int(0, 3)]}${h.slice(17, 20)}-${h.slice(20, 32)}`;
	}
}

export function hashString(text: string): number {
	let h = 2166136261;
	for (let i = 0; i < text.length; i++) {
		h ^= text.charCodeAt(i);
		h = Math.imul(h, 16777619);
	}
	return h >>> 0;
}
