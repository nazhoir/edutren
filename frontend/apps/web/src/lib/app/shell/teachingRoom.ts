// The teaching room: the pages of a teacher's day open the real module screens, where they can be
// filled in, instead of a copy that only shows the rows.

import type { NavLink, NavSection } from "../../shared/core/errors";
import { facetOfTable } from "../../modules/facets";
import { moduleByCode } from "../../modules/index";
import { viewHref } from "../viewSlugs";
import {
	buildLiveNav,
	buildTeacherNav,
	type LiveNavInput,
	openViews,
} from "./liveNav";
import { portalTarget } from "./portalRoutes";

/** The frame around the teaching room and around every module screen a teacher opens from it. */
export const TEACHING_FRAME = {
	areaLabel: "Ruang Pengajar",
	home: "/teacher",
	profileHref: "/teacher/profile",
	notificationsHref: "/teacher/notifications",
};

/** The module screen behind a `/teacher/...` page; `null` when this teacher has none to open. */
export function teachingScreen(
	href: string,
	input: LiveNavInput,
): string | null {
	const target = portalTarget(href);
	if (target?.kind !== "module") return href;
	const table = moduleByCode(target.code)?.views.find(
		({ key }) => key === target.view,
	)?.table;
	// A screen that got a module of its own opens there while that module is active.
	for (const code of [table && facetOfTable(table), target.code]) {
		const module = code ? moduleByCode(code) : undefined;
		if (!module || !input.enabledModules.includes(module.code)) continue;
		if (openViews(input, module).some(({ key }) => key === target.view)) {
			const query = new URLSearchParams(target.query).toString();
			return `${viewHref(module.code, target.view)}${query && `?${query}`}`;
		}
	}
	return null;
}

/** The teacher's daily work first, then every other module screen the role may open. */
export function buildTeachingNav(input: LiveNavInput): NavSection[] {
	const daily = buildTeacherNav(
		input.institutionCategory,
		input.unreadCount,
		input.enabledModules,
	)
		.map((section) => ({
			...section,
			links: section.links.flatMap((link): NavLink[] => {
				const href = teachingScreen(link.href, input);
				return href ? [{ ...link, href }] : [];
			}),
		}))
		.filter(({ links }) => links.length > 0);
	const modules = buildLiveNav(input)
		.flatMap(({ links }) => links)
		.filter(
			({ href }) =>
				href.startsWith("/modules/") &&
				!daily.some(({ links }) => links.some((link) => link.href === href)),
		);
	return modules.length > 0
		? [...daily, { title: "Semua modul", links: modules }]
		: daily;
}
