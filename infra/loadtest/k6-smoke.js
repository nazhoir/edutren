// Uji beban baca: health + kanal publik (tanpa tulis, aman untuk data nyata).
// Jalankan: k6 run -e BASE_URL=http://127.0.0.1:8080 infra/loadtest/k6-smoke.js
import http from "k6/http";
import { check } from "k6";

const BASE_URL = __ENV.BASE_URL || "http://127.0.0.1:8080";

export const options = {
  scenarios: {
    read_paths: {
      executor: "ramping-vus",
      startVUs: 5,
      stages: [
        { duration: "30s", target: 50 },
        { duration: "1m", target: 50 },
        { duration: "15s", target: 0 },
      ],
      gracefulRampDown: "10s",
    },
  },
  thresholds: {
    http_req_failed: ["rate<0.01"],
    http_req_duration: ["p(95)<500"],
    "http_req_duration{endpoint:oai_list}": ["p(95)<800"],
  },
};

const endpoints = [
  { url: `${BASE_URL}/health/live`, name: "live", tag: "live" },
  { url: `${BASE_URL}/health/ready`, name: "ready", tag: "ready" },
  {
    url: `${BASE_URL}/api/v1/public/repository/oai?verb=Identify`,
    name: "oai_identify",
    tag: "oai_identify",
  },
  {
    url: `${BASE_URL}/api/v1/public/repository/oai?verb=ListRecords&metadataPrefix=oai_dc`,
    name: "oai_list",
    tag: "oai_list",
  },
];

export default function () {
  for (const endpoint of endpoints) {
    const res = http.get(endpoint.url, { tags: { endpoint: endpoint.tag } });
    check(res, {
      [`${endpoint.name} 2xx`]: (r) => r.status >= 200 && r.status < 300,
    });
  }
}