import { describe, expect, mock, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

mock.module("#lib", () => ({ session: {} }));

const { guidesForModule, guidesForView, positionOf, stepView, WORKFLOWS } =
	await import("./workflows");
const { MODULES } = await import("../shared/modules/index");

const admin = {
	enabledModules: MODULES.map((module) => module.code),
	roleCode: "INSTITUTION_ADMIN",
	isSuperadmin: true,
	institutionCategory: "FORMAL",
	scopeType: "INSTITUTION",
};
const steps = WORKFLOWS.flatMap((flow) =>
	flow.steps.map((step) => ({ flow: flow.key, ...step })),
);

/** Every string of the app outside the guides, to look button names up in. */
function interfaceText(): string {
	const root = join(import.meta.dir, "..");
	return readdirSync(root, { recursive: true, encoding: "utf8" })
		.filter(
			(file) =>
				/\.(ts|svelte)$/.test(file) &&
				!/(\.test\.ts|workflows\.ts)$/.test(file),
		)
		.map((file) => readFileSync(join(root, file), "utf8"))
		.join("\n");
}

describe("workflow data", () => {
	test("every step names a screen that exists", () => {
		const broken = steps.flatMap((step) =>
			[step.view, ...(step.also ?? [])].flatMap((ref) => {
				if (!ref) return [];
				const target = stepView(ref);
				return target && !target.view.hidden ? [] : [`${step.flow}: ${ref}`];
			}),
		);
		expect(broken).toEqual([]);
	});

	test("keys are unique and no text uses an em dash", () => {
		expect(new Set(WORKFLOWS.map((flow) => flow.key)).size).toBe(
			WORKFLOWS.length,
		);
		expect(JSON.stringify(WORKFLOWS)).not.toContain("\u2014");
	});

	test("buttons are named as they are labelled", () => {
		const app = interfaceText();
		const missing = steps.flatMap((step) =>
			[...step.text.matchAll(/(?:[Tt]ekan|menekan) ([A-Z][^.,;:]*)/g)].flatMap(
				([, phrase]) => {
					// The label is the start of the phrase; the rest is the sentence.
					const words = phrase.split(" ");
					const known = words.some((_, i) => {
						const label = words.slice(0, i + 1).join(" ");
						return [`"${label}"`, `>${label}<`].some((form) =>
							app.includes(form),
						);
					});
					return known ? [] : [`${step.flow}: ${phrase}`];
				},
			),
		);
		expect(missing).toEqual([]);
	});
});

describe("guides", () => {
	const guide = (code: string, view: string, extra = {}) =>
		guidesForView(code, view, { ...admin, ...extra });

	test("marks the steps of the current screen", () => {
		const [semester] = guide("academic", "rombel");
		expect(semester.key).toBe("semester-setup");
		expect(positionOf(semester)).toBe("langkah 4 dan 5 dari 8");
		expect(semester.steps[3].link).toBeNull();
		expect(semester.steps[1].link?.href).toStartWith("/modules/academic/");
	});

	test("shows on the facet's own screen too", () => {
		expect(guide("report_cards", "rapor").map(({ key }) => key)).toEqual(
			guide("academic", "rapor").map(({ key }) => key),
		);
		expect(guide("report_cards", "rapor")[0].steps.some((s) => s.here)).toBe(
			true,
		);
	});

	test("follows the institution type", () => {
		const campus = { institutionCategory: "HIGHER_ED" };
		expect(guide("academic", "periode", campus).map(({ key }) => key)).toEqual([
			"campus-semester",
		]);
		expect(guide("academic", "periode").map(({ key }) => key)).toEqual([
			"semester-setup",
		]);
	});

	test("says why a step cannot be opened", () => {
		const hiring = (enabledModules: string[]) =>
			guide("recruitment", "pelamar", { enabledModules })[0].steps.at(-1);
		expect(hiring(["recruitment"])?.link).toBeNull();
		expect(hiring(["recruitment"])?.note).toContain("belum aktif");
		expect(hiring(["recruitment", "employees"])?.link).not.toBeNull();
	});

	test("semesters kept by the foundation are only read below it", () => {
		const [semester] = guide("academic", "rombel", { foundationId: "f" });
		expect(semester.steps[1].note).toStartWith("Diatur Yayasan");
		expect(guide("academic", "rombel")[0].steps[1].note).toBeNull();
	});

	test("screens outside any workflow stay without a guide", () => {
		expect(guide("library", "anggota")).toEqual([]);
	});

	test("the module home lists its own work", () => {
		const keys = (code: string) =>
			guidesForModule(code, admin).map(({ key }) => key);
		expect(keys("payroll")).toEqual(["payroll"]);
		expect(keys("academic")).toEqual([
			"semester-setup",
			"report-cards",
			"promotion",
		]);
	});
});
