// @ts-nocheck
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import nacl from "tweetnacl";
import {
  allowlistAllows,
  base64UrlToBytes,
  coerceFormValues,
  isCacheFresh,
  ManifestError,
  nextExpiry,
  resolvePath,
  utf8Encode,
  validateForm,
  validateManifestPayload,
  verifyManifest,
  type ManifestPayload,
  type RawManifest,
} from "./sdui";

const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

function b64url(bytes: Uint8Array): string {
  let out = "";
  for (let index = 0; index < bytes.length; index += 3) {
    const a = bytes[index] ?? 0;
    const b = bytes[index + 1] ?? 0;
    const c = bytes[index + 2] ?? 0;
    out += B64[a >> 2];
    out += B64[((a & 3) << 4) | (b >> 4)];
    if (index + 1 < bytes.length) out += B64[((b & 15) << 2) | (c >> 6)];
    if (index + 2 < bytes.length) out += B64[c & 63];
  }
  return out;
}

function b64urlText(value: string): string {
  return b64url(utf8Encode(value));
}

const samplePayload: ManifestPayload = {
  v: 1,
  renderer_version: 1,
  ttl_seconds: 300,
  channel: "production",
  brand: null,
  features: ["my_invoices"],
  screens: [
    {
      key: "my_invoices",
      title: "Tagihan Anak",
      type: "list",
      renderer: "sdui",
      feature: "my_invoices",
      capabilities: [],
      allowlist: ["GET /portal/invoicing"],
      loads: [
        {
          id: "invoices",
          path: "/portal/invoicing",
          fields: [{ key: "invoice_number", label: "Nomor" }],
        },
      ],
    },
  ],
};

function sign(
  payload: ManifestPayload,
  options: { kid?: string; tamperSignature?: boolean } = {},
) {
  const keyPair = nacl.sign.keyPair();
  const kid = options.kid ?? "kunci-uji";
  const payloadText = JSON.stringify(payload);
  const headerPart = b64urlText(JSON.stringify({ alg: "EdDSA", kid, typ: "JWT" }));
  const payloadPart = b64urlText(payloadText);
  const signature = nacl.sign.detached(utf8Encode(`${headerPart}.${payloadPart}`), keyPair.secretKey);
  if (options.tamperSignature) signature[0] = (signature[0] ?? 0) ^ 0xff;
  const manifest: RawManifest = {
    payload: payloadText,
    alg: "EdDSA",
    kid,
    signature: `${headerPart}.${payloadPart}.${b64url(signature)}`,
  };
  return {
    manifest,
    jwks: {
      keys: [{ kty: "OKP", crv: "Ed25519", kid, alg: "EdDSA", x: b64url(keyPair.publicKey) }],
    },
  };
}

describe("manifest SDUI bertanda tangan (T-271)", () => {
  test("menerima manifest EdDSA yang sah", () => {
    const { manifest, jwks } = sign(samplePayload);
    const result = verifyManifest(manifest, jwks);
    expect(result.renderer_version).toBe(1);
    expect(result.screens[0]?.key).toBe("my_invoices");
  });

  test("menolak tanda tangan salah", () => {
    const { manifest, jwks } = sign(samplePayload, { tamperSignature: true });
    expect(() => verifyManifest(manifest, jwks)).toThrow(ManifestError);
  });

  test("menolak payload yang dipalsukan", () => {
    const { manifest, jwks } = sign(samplePayload);
    const tampered = { ...samplePayload, features: ["lain"] };
    expect(() =>
      verifyManifest({ ...manifest, payload: JSON.stringify(tampered) }, jwks),
    ).toThrow(ManifestError);
  });

  test("menolak manifest tanpa tanda tangan saat kid dikirim", () => {
    const { manifest, jwks } = sign(samplePayload);
    expect(() => verifyManifest({ ...manifest, signature: null }, jwks)).toThrow(
      "Manifest layar tanpa tanda tangan.",
    );
  });

  test("menolak kunci yang tidak dikenal dan renderer tak didukung", () => {
    const { manifest, jwks } = sign(samplePayload);
    expect(() =>
      verifyManifest(manifest, { keys: [{ ...jwks.keys[0], kid: "lain" }] }),
    ).toThrow("Kunci verifikasi manifest tidak ditemukan.");
    const future = sign({ ...samplePayload, renderer_version: 2 });
    expect(() => verifyManifest(future.manifest, future.jwks)).toThrow(
      "Versi renderer manifest tidak didukung.",
    );
  });

  test("base64url dan utf8 bolak-balik", () => {
    const bytes = utf8Encode("tagihan-ü-日本語");
    expect(b64url(bytes)).not.toContain("=");
    expect(utf8Encode("abc").length).toBe(3);
    expect(() => base64UrlToBytes("***")).toThrow(ManifestError);
  });
});

describe("allowlist, path, dan validasi form (T-271)", () => {
  test("allowlist hanya menerima method+path yang cocok", () => {
    const allowlist = [
      "GET /approvals",
      "POST /approvals/{id}/decide",
      "POST /accounting/journals/{id}/reverse",
    ];
    expect(allowlistAllows(allowlist, "GET", "/approvals")).toBe(true);
    expect(allowlistAllows(allowlist, "GET", "/approvals?limit=10")).toBe(true);
    expect(allowlistAllows(allowlist, "post", "/approvals/abc/decide")).toBe(true);
    expect(allowlistAllows(allowlist, "POST", "/approvals/abc/delete")).toBe(false);
    expect(allowlistAllows(allowlist, "GET", "/approvals/abc/decide")).toBe(false);
    expect(allowlistAllows(allowlist, "POST", "/approvals//decide")).toBe(false);
    expect(allowlistAllows(allowlist, "POST", "/accounting/journals/j-1/reverse")).toBe(true);
  });

  test("resolvePath mengisi placeholder dan menolak nilai kosong", () => {
    expect(resolvePath("/wallet/{id}/topup", { id: "abc/def" })).toBe(
      "/wallet/abc%2Fdef/topup",
    );
    expect(() => resolvePath("/wallet/{id}/topup", {})).toThrow(ManifestError);
    expect(() => resolvePath("/wallet/{id}/topup", { id: " " })).toThrow(ManifestError);
  });

  test("validasi skema dan konversi nilai form", () => {
    const form = {
      id: "payroll",
      fields: [
        { name: "period", label: "Periode", type: "text", required: true },
        { name: "cutoff_date", label: "Cutoff", type: "date", required: false },
        { name: "amount_minor", label: "Jumlah", type: "number", required: true },
        { name: "receipt_key", label: "Nota", type: "image", default: "manual-entry" },
      ],
      schema: {
        type: "object",
        required: ["period", "amount_minor"],
        properties: {
          period: { type: "string", minLength: 1 },
          cutoff_date: { type: ["string", "null"], pattern: "^\\d{4}-\\d{2}-\\d{2}$" },
          amount_minor: { type: "number", minimum: 0 },
          receipt_key: { type: "string" },
        },
      },
    };
    const values = coerceFormValues(form, {
      period: "2026-12",
      cutoff_date: "",
      amount_minor: "1500",
      receipt_key: "",
    });
    expect(values).toEqual({
      period: "2026-12",
      cutoff_date: null,
      amount_minor: 1500,
      receipt_key: "manual-entry",
    });
    expect(validateForm(form.schema, values)).toBeNull();
    expect(validateForm(form.schema, { ...values, period: "  " })).toContain("period");
    expect(validateForm(form.schema, { ...values, amount_minor: -5 })).toContain("minimal");
    expect(validateForm(form.schema, { ...values, cutoff_date: "16-12-2026" })).toContain(
      "formatnya",
    );
    const journal = {
      type: "object",
      required: ["journal_id"],
      properties: { journal_id: { type: "string", format: "uuid" } },
    };
    expect(validateForm(journal, { journal_id: "bukan-uuid" })).toContain("UUID");
    expect(
      validateForm(journal, { journal_id: "019a0000-0000-7000-8000-000000000000" }),
    ).toBeNull();
  });
});

describe("cache offline berversi dan TTL (T-275)", () => {
  test("entri segar sesuai TTL dan kedaluwarsa ditolak", () => {
    const now = 1_000_000;
    const expires = nextExpiry(now, 300);
    expect(expires).toBe(now + 300_000);
    expect(isCacheFresh({ expires_at: expires }, now)).toBe(true);
    expect(isCacheFresh({ expires_at: expires }, expires)).toBe(false);
    expect(nextExpiry(now, 1)).toBe(now + 30_000);
    expect(nextExpiry(now, 999_999)).toBe(now + 86_400_000);
  });
});

describe("manifest layar server (T-271/T-274)", () => {
  test("berkas manifest berisi layar SDUI dan native yang valid", () => {
    const url = new URL(
      "../../../../backend/crates/postren-core/src/mobile_manifest.json",
      import.meta.url,
    );
    const document = JSON.parse(readFileSync(url, "utf8")) as {
      screens: ManifestPayload["screens"];
    };
    const payload: ManifestPayload = {
      v: 1,
      renderer_version: 1,
      screens: document.screens,
    };
    expect(() => validateManifestPayload(payload)).not.toThrow();
    const byKey = Object.fromEntries(document.screens.map((screen) => [screen.key, screen]));
    expect(byKey.approvals?.renderer).toBe("sdui");
    expect(byKey.expenses?.renderer).toBe("sdui");
    expect(byKey.wallet?.renderer).toBe("sdui");
    expect(byKey.operasional?.renderer).toBe("sdui");
    expect(byKey.my_invoices?.renderer).toBe("sdui");
    expect(byKey.my_invoices?.type).toBe("list");
    expect(byKey.absen?.renderer).toBe("native");
    expect(byKey.absen?.capabilities).toContain("location");
    expect(byKey.ecard?.renderer).toBe("native");
    for (const screen of document.screens) {
      if (screen.renderer !== "sdui") continue;
      for (const load of screen.loads ?? []) {
        expect(allowlistAllows(screen.allowlist, "GET", load.path)).toBe(true);
      }
      for (const form of screen.forms ?? []) {
        if (form.submit) {
          expect(allowlistAllows(screen.allowlist, form.submit.method, form.submit.path)).toBe(
            true,
          );
        }
      }
      for (const load of screen.loads ?? []) {
        for (const action of load.row_actions ?? []) {
          expect(allowlistAllows(screen.allowlist, action.method, action.path)).toBe(true);
        }
      }
    }
  });
});
