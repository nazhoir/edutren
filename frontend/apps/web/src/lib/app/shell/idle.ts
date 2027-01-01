// Signing out after a time without activity (`session_timeout_minutes`). The last activity is
// shared by every open tab, so working in one keeps the others signed in.
const KEY = "edutren_last_activity";
const EVENTS = ["pointerdown", "keydown", "wheel", "touchstart"] as const;
const CHECK_MS = 15_000;
/** Activity is written at most this often. */
const WRITE_MS = 5_000;

export function idleTooLong(last: number, now: number, minutes: number): boolean {
	return now - last >= minutes * 60_000;
}

/** Calls `onIdle` once after `minutes` without activity in any tab. Returns the way to stop. */
export function watchIdle(minutes: number, onIdle: () => void): () => void {
	const read = () => Number(localStorage.getItem(KEY)) || 0;
	let written = 0;
	const touch = () => {
		const now = Date.now();
		if (now - written < WRITE_MS) return;
		written = now;
		localStorage.setItem(KEY, String(now));
	};
	const check = () => {
		if (!idleTooLong(Math.max(read(), written), Date.now(), minutes)) return;
		stop();
		onIdle();
	};
	const onVisible = () => {
		if (document.visibilityState === "visible") check();
	};
	// The page was just opened or signed in to: that is activity.
	touch();
	for (const name of EVENTS)
		window.addEventListener(name, touch, { passive: true, capture: true });
	document.addEventListener("visibilitychange", onVisible);
	const timer = setInterval(check, CHECK_MS);
	function stop() {
		clearInterval(timer);
		for (const name of EVENTS)
			window.removeEventListener(name, touch, { capture: true });
		document.removeEventListener("visibilitychange", onVisible);
	}
	return stop;
}
