import { describe, expect, it } from "bun:test";
import {
	allOn,
	type ChannelSetting,
	type Charge,
	choiceBody,
	choiceOf,
	grouped,
	isOpen,
	METHOD_OPTIONS,
	onlineProblem,
	sameChoice,
	withEdits,
} from "./online";

const channel = (
	method: string,
	providers: ChannelSetting["providers"],
	provider: ChannelSetting["provider"] = null,
): ChannelSetting => ({ method, label: method, group: "VA", providers, provider });

const channels = [
	channel("VA_BCA", ["MIDTRANS", "XENDIT"], "XENDIT"),
	channel("VA_BTN", ["DOKU"]),
	channel("VA_DANAMON", ["MIDTRANS", "DOKU"]),
];

describe("the ways to pay a school switches on", () => {
	it("keeps its choice when the rest is switched on", () => {
		const choice = allOn(channels, ["MIDTRANS", "XENDIT"], choiceOf(channels));
		// Nobody connected has BTN.
		expect(choice).toEqual({ VA_BCA: "XENDIT", VA_DANAMON: "MIDTRANS" });
		expect(sameChoice(choice, choiceOf(channels))).toBe(false);
		expect(choiceBody(choiceOf(channels))).toEqual({
			channels: [{ method: "VA_BCA", provider: "XENDIT" }],
		});
	});

	it("leaves out groups without channels", () => {
		expect(grouped(channels).map(({ code }) => code)).toEqual(["VA"]);
	});
});

describe("the payment page of a bill", () => {
	const charge: Charge = {
		id: "1",
		method: "QRIS",
		channel: "QRIS",
		amount_minor: 100,
		status: "PENDING",
		payment_url: "https://bayar.test",
		expires_at: "2027-01-02T10:00:00Z",
		note: null,
	};

	it("is offered again until it ends", () => {
		const before = Date.parse("2027-01-02T09:00:00Z");
		expect(isOpen(charge, before)).toBe(true);
		expect(isOpen(charge, before + 3_600_000)).toBe(false);
		expect(isOpen({ ...charge, status: "PAID" }, before)).toBe(false);
		expect(isOpen({ ...charge, payment_url: null }, before)).toBe(false);
		expect(isOpen(null)).toBe(false);
	});

	it("keeps unsaved changes and drops a provider that is gone", () => {
		const saved = { QRIS: "XENDIT", VA_BCA: "DOKU" } as const;
		const edits = { QRIS: null, VA_BRI: "MIDTRANS" } as const;
		expect(withEdits(saved, edits, ["MIDTRANS", "XENDIT", "DOKU"])).toEqual({ VA_BCA: "DOKU", VA_BRI: "MIDTRANS" });
		expect(withEdits(saved, edits, ["XENDIT"])).toEqual({});
	});

	it("names every way to pay the server knows", async () => {
		const source = await Bun.file(
			new URL("../../../../../../../backend/crates/modules/mod-invoicing/src/gateway/channels.rs", import.meta.url),
		).text();
		const codes = new Set(source.match(/"(VA_[A-Z]+|QRIS|GOPAY|OVO|DANA|SHOPEEPAY|LINKAJA|ALFAMART|INDOMARET|CARD)"/g)?.map((code) => code.slice(1, -1)));
		expect(METHOD_OPTIONS.map(({ value }) => value).sort()).toEqual([...codes].sort());
		expect(METHOD_OPTIONS.filter(({ label }) => label.includes("_"))).toEqual([]);
	});

	it("says what is missing", () => {
		expect(onlineProblem(0, 500, "QRIS")).toMatch(/nominal/);
		expect(onlineProblem(600, 500, "QRIS")).toMatch(/melebihi/);
		expect(onlineProblem(150, 500, "QRIS")).toMatch(/bulat/);
		expect(onlineProblem(500, 500, "")).toMatch(/cara bayar/);
		expect(onlineProblem(500, 500, "QRIS")).toBeNull();
	});
});
