import { describe, expect, test } from "bun:test";
import { planState } from "./studyPlan";

const plan = (status: string, total_sks = 12) => ({ id: "1", status, total_sks });

describe("KRS di portal mahasiswa", () => {
	test("mahasiswa mengajukan dan menarik, tidak pernah memutuskan", () => {
		expect(planState(plan("DRAFT")).next?.status).toBe("SUBMITTED");
		expect(planState(plan("REJECTED")).next?.status).toBe("SUBMITTED");
		expect(planState(plan("SUBMITTED")).next?.status).toBe("DRAFT");
		expect(planState(plan("APPROVED")).next).toBeUndefined();
	});

	test("KRS tanpa kelas belum bisa diajukan", () => {
		expect(planState(plan("DRAFT", 0)).next).toBeUndefined();
		expect(planState(plan("REJECTED", 0)).next).toBeUndefined();
	});

	test("kelas hanya bisa diubah sebelum diajukan atau setelah ditolak", () => {
		const open = ["DRAFT", "SUBMITTED", "APPROVED", "REJECTED"].filter(
			(status) => planState(plan(status)).open,
		);
		expect(open).toEqual(["DRAFT", "REJECTED"]);
	});
});
