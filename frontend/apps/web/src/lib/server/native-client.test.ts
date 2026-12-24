import { describe, expect, it } from "bun:test";
import { isNativeApp } from "./native-client";

describe("isNativeApp", () => {
	it("recognizes the phone app", () => {
		expect(isNativeApp(new Headers({ "X-Client-Platform": "android" }))).toBe(true);
		expect(isNativeApp(new Headers({ "X-Client-Platform": "iOS" }))).toBe(true);
	});

	it("never trusts the header when a browser sent the request", () => {
		expect(
			isNativeApp(
				new Headers({
					"X-Client-Platform": "android",
					Origin: "https://sekolah.id",
				}),
			),
		).toBe(false);
		expect(
			isNativeApp(
				new Headers({
					"X-Client-Platform": "android",
					"Sec-Fetch-Site": "same-origin",
				}),
			),
		).toBe(false);
		expect(isNativeApp(new Headers())).toBe(false);
	});
});
