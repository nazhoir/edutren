// Shared classes for form controls (input/select/textarea) so they are not copied on
// every page (K-53 P1-3). A 44 px size = a comfortable touch target.
export const controlClass =
	"min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm text-slate-900 placeholder:text-slate-400 focus:border-teal-700 focus:outline-2 focus:outline-offset-2 focus:outline-teal-700 disabled:bg-slate-50 disabled:text-slate-500 [&[readonly]]:bg-slate-100 [&[readonly]]:text-slate-700";

export const controlMonoClass = `${controlClass} font-mono`;

export const controlSmClass =
	"min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm text-slate-900";

export const searchClass =
	"min-h-11 w-full rounded-md border border-slate-300 bg-white py-2 pr-3 pl-9 text-sm text-slate-900";

/** Field wrapper label: label text + the control below it. */
export const fieldLabelClass = "block text-sm";
export const fieldLabelTextClass = "mb-1 block font-medium text-slate-800";
