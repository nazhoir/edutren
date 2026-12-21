import { describe, expect, test } from "bun:test";

import { safeClientAddress } from "./client-address";

describe("safeClientAddress", () => {
	test("returns the address reported by the adapter", () => {
		expect(safeClientAddress(() => " 203.0.113.7 ")).toBe("203.0.113.7");
	});

	test("returns undefined when the adapter throws (missing ADDRESS_HEADER)", () => {
		expect(
			safeClientAddress(() => {
				throw new Error(
					"Address header was specified but is absent from request",
				);
			}),
		).toBeUndefined();
	});

	test("returns undefined for an empty address", () => {
		expect(safeClientAddress(() => "")).toBeUndefined();
	});
});
