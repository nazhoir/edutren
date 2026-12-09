import type { RequestHandler } from "./$types";

// Proksi /api/v1/* ke API internal supaya browser cukup memakai origin yang sama
// (tanpa CORS dan tanpa URL API yang terpatri saat build).
const apiBase = (
	process.env.PUBLIC_API_BASE_URL_INTERNAL ??
	process.env.PUBLIC_API_BASE_URL ??
	"http://127.0.0.1:8080/api/v1"
).replace(/\/$/, "");
// Rute ini dipasang di /api, jadi buang suffix /api/v1 dari basis lalu pasang /api.
const apiRoot = apiBase.endsWith("/api/v1")
	? apiBase.slice(0, -"/api/v1".length)
	: apiBase;

const skipRequest = new Set(["host", "connection", "content-length", "accept-encoding"]);
const skipResponse = new Set([
	"content-encoding",
	"content-length",
	"transfer-encoding",
	"connection",
]);

export const fallback: RequestHandler = async ({ request, params, url }) => {
	const headers = new Headers();
	request.headers.forEach((value, name) => {
		if (!skipRequest.has(name)) headers.set(name, value);
	});

	const hasBody = request.method !== "GET" && request.method !== "HEAD";
	const response = await fetch(`${apiRoot}/api/${params.path}${url.search}`, {
		method: request.method,
		headers,
		body: hasBody ? request.body : undefined,
		duplex: "half",
	} as RequestInit);

	const out = new Headers();
	response.headers.forEach((value, name) => {
		if (!skipResponse.has(name)) out.set(name, value);
	});
	return new Response(response.body, { status: response.status, headers: out });
};
