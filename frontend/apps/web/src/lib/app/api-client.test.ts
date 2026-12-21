// A session that signed in before the workspace was created carries a token without a scope: module
// endpoints answer 400 `NO_ACTIVE_WORKSPACE` even though `/auth/me` already has a context.
// The client must try once with the refreshed token, not give up.
import { afterEach, expect, test } from "bun:test";

import { EdutrenApiError, EdutrenClient } from "@edutren/api-client";

const realFetch = globalThis.fetch;

afterEach(() => {
	globalThis.fetch = realFetch;
});

function json(body: unknown, status: number): Response {
	return new Response(JSON.stringify(body), {
		status,
		headers: { "content-type": "application/json" },
	});
}

test("NO_ACTIVE_WORKSPACE memicu satu refresh lalu dicoba ulang", async () => {
	const calls: string[] = [];
	let refreshes = 0;
	globalThis.fetch = (async (input: RequestInfo | URL) => {
		const url =
			typeof input === "string"
				? input
				: input instanceof URL
					? input.href
					: input.url;
		calls.push(url);
		// The first request (old token) and the retry (new token).
		if (calls.length === 1) {
			return json(
				{
					error: { code: "NO_ACTIVE_WORKSPACE", message: "Pilih ruang kerja." },
				},
				400,
			);
		}
		return json({ data: [{ code: "invoicing" }] }, 200);
	}) as typeof fetch;

	const client = new EdutrenClient({
		baseUrl: "http://uji.local/api/v1",
		platform: "web",
		refresh: async () => {
			refreshes += 1;
			return true;
		},
	});

	await expect(client.listApps()).resolves.toEqual([{ code: "invoicing" }]);
	expect(refreshes).toBe(1);
	expect(calls.length).toBe(2);
});

test("kode galat lain tidak memicu refresh", async () => {
	const calls: string[] = [];
	let refreshes = 0;
	globalThis.fetch = (async (input: RequestInfo | URL) => {
		const url =
			typeof input === "string"
				? input
				: input instanceof URL
					? input.href
					: input.url;
		calls.push(url);
		return json(
			{ error: { code: "FORBIDDEN", message: "Tidak berhak." } },
			403,
		);
	}) as typeof fetch;

	const client = new EdutrenClient({
		baseUrl: "http://uji.local/api/v1",
		platform: "web",
		refresh: async () => {
			refreshes += 1;
			return true;
		},
	});

	await expect(client.listApps()).rejects.toBeInstanceOf(EdutrenApiError);
	expect(refreshes).toBe(0);
	expect(calls.length).toBe(1);
});
