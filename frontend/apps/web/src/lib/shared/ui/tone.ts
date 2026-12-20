import type { Tone } from "../core/types";

export const BADGE: Record<Tone, string> = {
	neutral: "bg-slate-100 text-slate-700 ring-slate-300/70",
	info: "bg-sky-50 text-sky-800 ring-sky-300/70",
	success: "bg-emerald-50 text-emerald-800 ring-emerald-300/70",
	warning: "bg-amber-50 text-amber-900 ring-amber-300/80",
	danger: "bg-rose-50 text-rose-800 ring-rose-300/70",
	accent: "bg-teal-50 text-teal-800 ring-teal-300/70",
};

export const DOT: Record<Tone, string> = {
	neutral: "bg-slate-400",
	info: "bg-sky-500",
	success: "bg-emerald-500",
	warning: "bg-amber-500",
	danger: "bg-rose-500",
	accent: "bg-teal-600",
};

export const PANEL: Record<Tone, string> = {
	neutral: "border-slate-200 bg-slate-50 text-slate-800",
	info: "border-sky-200 bg-sky-50 text-sky-900",
	success: "border-emerald-200 bg-emerald-50 text-emerald-900",
	warning: "border-amber-200 bg-amber-50 text-amber-900",
	danger: "border-rose-200 bg-rose-50 text-rose-900",
	accent: "border-teal-200 bg-teal-50 text-teal-900",
};

export const BAR: Record<Tone, string> = {
	neutral: "bg-slate-400",
	info: "bg-sky-500",
	success: "bg-emerald-500",
	warning: "bg-amber-500",
	danger: "bg-rose-500",
	accent: "bg-teal-600",
};

export const ICON_FOR: Record<Tone, string> = {
	neutral: "info",
	info: "info",
	success: "check-circle",
	warning: "alert",
	danger: "x-circle",
	accent: "info",
};
