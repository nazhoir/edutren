// F1.05: web security headers.
import { describe, expect, test } from "bun:test";

import { applySecurityHeaders } from "./security-headers";

describe("header keamanan web", () => {
	test("semua header dipasang", () => {
		const headers = new Headers();
		applySecurityHeaders(headers);
		expect(headers.get("x-content-type-options")).toBe("nosniff");
		expect(headers.get("referrer-policy")).toBe("no-referrer");
		expect(headers.get("x-frame-options")).toBe("DENY");
		expect(headers.get("strict-transport-security")).toBe("max-age=31536000");
		expect(headers.get("permissions-policy")).toBe(
			"camera=(), microphone=(), payment=()",
		);
		expect(headers.get("cross-origin-opener-policy")).toBe("same-origin");
		expect(headers.get("cross-origin-resource-policy")).toBe("same-origin");
		expect(headers.get("cross-origin-embedder-policy")).toBeNull();
	});

	test("nilai dari backend tidak dapat melemahkan header", () => {
		const headers = new Headers({ "x-frame-options": "ALLOWALL" });
		applySecurityHeaders(headers);
		expect(headers.get("x-frame-options")).toBe("DENY");
	});
});
