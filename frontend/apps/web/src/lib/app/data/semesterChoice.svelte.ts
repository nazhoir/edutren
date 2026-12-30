// The semester the lists show. One choice for every screen, so moving between lists keeps it;
// another workspace starts again at its own active semester.
import { session } from "#lib";
import { today } from "../actionFields";
import { currentSemester, type Semester } from "./semester";

class SemesterChoice {
	all = $state.raw<Semester[]>([]);
	/** Id of the chosen semester; empty shows every semester. */
	id = $state("");
	#workspace = "";
	#loading: Promise<void> | null = null;

	get selected(): Semester | undefined {
		return this.all.find(({ id }) => id === this.id);
	}

	/** Reads the semesters once per workspace. Without any, lists show everything. */
	load(): Promise<void> {
		const context = session.activeContext;
		const workspace = `${context?.institution_id ?? context?.foundation_id ?? ""}`;
		if (this.#loading && workspace === this.#workspace) return this.#loading;
		this.#workspace = workspace;
		this.#loading = session.client
			.api<Semester[]>("/api/v1/refs/semesters")
			.catch(() => {
				this.#loading = null;
				return [] as Semester[];
			})
			.then((all) => {
				if (workspace !== this.#workspace) return;
				this.all = all;
				this.id = currentSemester(all, today())?.id ?? "";
			});
		return this.#loading;
	}
}

export const semesterChoice = new SemesterChoice();
