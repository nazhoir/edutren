import { describe, expect, it } from "bun:test";
import {
	spacedNumber,
	type Transfer,
	transferBody,
	transferProblem,
} from "./transfers";

const filled: Transfer = {
	account: "a1",
	amount: 50_000_00,
	paidOn: "2027-01-02",
	sender: " Ibu Siti ",
	proof: "file:1",
	note: "",
};
const problem = (change: Partial<Transfer>) =>
	transferProblem({ ...filled, ...change }, 50_000_00, "2027-01-02");

describe("bank transfers", () => {
	it("asks for the account, a fitting amount, a past day, the sender, and the proof", () => {
		expect(problem({})).toBeNull();
		expect(problem({ account: "" })).toContain("rekening tujuan");
		expect(problem({ amount: 0 })).toContain("Isi nominal");
		expect(problem({ amount: 50_000_01 })).toContain("melebihi");
		expect(problem({ paidOn: "2027-01-03" })).toContain("tidak boleh setelah");
		expect(problem({ sender: " " })).toContain("pengirim");
		expect(problem({ proof: null })).toContain("bukti transfer");
	});

	it("leaves an empty note out of the request", () => {
		expect(transferBody(filled)).toEqual({
			account_id: "a1",
			amount_minor: 50_000_00,
			paid_on: "2027-01-02",
			sender_name: "Ibu Siti",
			proof_file_key: "file:1",
		});
	});

	it("groups the digits of an account", () => {
		expect(spacedNumber("7123456789")).toBe("7123 4567 89");
		expect(spacedNumber("12345678")).toBe("1234 5678");
	});
});
