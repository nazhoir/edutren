import { describe, expect, test } from "bun:test";
import { restartAndWait } from "./restartService";

const noPause = async () => {};

describe("restarting the service", () => {
	test("waits until the server answers again", async () => {
		let asked = 0;
		const back = await restartAndWait(
			{
				restartServer: async () => ({}),
				getModulePlacements: async () => {
					if (++asked < 4) throw new Error("offline");
				},
			},
			noPause,
		);
		expect(back).toBe(true);
		expect(asked).toBe(4);
	});

	test("says so when the server stays away", async () => {
		const down = async () => {
			throw new Error("offline");
		};
		expect(
			await restartAndWait({ restartServer: async () => ({}), getModulePlacements: down }, noPause),
		).toBe(false);
	});

	test("a refusal is passed on without waiting", async () => {
		const refused = async () => {
			throw new Error("ditolak");
		};
		await expect(
			restartAndWait({ restartServer: refused, getModulePlacements: async () => ({}) }, noPause),
		).rejects.toThrow("ditolak");
	});
});
