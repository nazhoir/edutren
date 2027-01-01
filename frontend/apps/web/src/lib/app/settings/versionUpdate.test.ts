import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import {
	type UpdateInfo,
	runningUpdate,
	updateNotes,
	updateSteps,
	versionText,
} from "./versionUpdate";

const run = {
	id: "1",
	method: "SYSTEMD",
	from_version: "v0.1.6",
	target_version: "v0.2.0",
	status: "RUNNING" as const,
	message: null,
	requested_by_name: "Admin",
	requested_at: "2027-01-01T00:00:00Z",
	finished_at: null,
};
const info: UpdateInfo = {
	method: "SYSTEMD",
	blocked_reason: null,
	command: null,
	step: null,
	log: null,
	runs: [run],
};

describe("updating from the web", () => {
	test("steps before the current one are done", () => {
		expect(updateSteps("BACKUP").map((step) => step.state)).toEqual([
			"done",
			"done",
			"current",
			"waiting",
		]);
		expect(updateSteps(null).every((step) => step.state === "waiting")).toBe(true);
	});

	test("the steps are the ones update.sh reports", () => {
		const script = readFileSync(
			new URL("../../../../../../../infra/install/update.sh", import.meta.url),
			"utf8",
		);
		const reported = [...script.matchAll(/^step ([A-Z]+)$/gm)].map((match) => match[1]);
		expect(reported).toEqual(updateSteps(null).map((step) => step.code));
	});

	test("only the newest run can be running", () => {
		expect(runningUpdate(info)?.id).toBe("1");
		expect(runningUpdate({ ...info, runs: [{ ...run, status: "FAILED" }, run] })).toBeNull();
		expect(runningUpdate(null)).toBeNull();
	});

	test("a panel is not said to make a backup", () => {
		expect(updateNotes("WEBHOOK").join(" ")).toContain("tidak mencadangkan");
		expect(updateNotes("SYSTEMD").join(" ")).toContain("dicadangkan lebih dulu");
	});

	test("the tag prefix is not shown", () => {
		expect(versionText("v0.2.0")).toBe("0.2.0");
		expect(versionText("0.2.0")).toBe("0.2.0");
		expect(versionText(null)).toBe("");
	});
});
