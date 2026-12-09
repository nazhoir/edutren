// Meneruskan 0.0.0.0:<listen> -> 127.0.0.1:<target>.
// Dipakai agar aplikasi bisa dibuka lewat IP Tailscale tanpa DNS/hostname:
//   node infra/scripts/tailnet-proxy.mjs 3000 3096
import http from "node:http";

const [listen = "3000", target = "3096"] = process.argv.slice(2);

http
	.createServer((req, res) => {
		const upstream = http.request(
			{
				host: "127.0.0.1",
				port: Number(target),
				path: req.url,
				method: req.method,
				headers: { ...req.headers, host: `127.0.0.1:${target}` },
			},
			(up) => {
				res.writeHead(up.statusCode ?? 502, up.headers);
				up.pipe(res);
			},
		);
		upstream.on("error", () => {
			res.writeHead(502);
			res.end("bad gateway");
		});
		req.pipe(upstream);
	})
	.listen(Number(listen), "0.0.0.0", () =>
		console.log(`tailnet-proxy ${listen} -> 127.0.0.1:${target}`),
	);
