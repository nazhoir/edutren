import nacl from "tweetnacl";

export const RENDERER_VERSION = 1;
export const CACHE_VERSION = 2;
export const DEFAULT_TTL_SECONDS = 300;

const SCREEN_TYPES = ["list", "detail", "form", "dashboard", "approval", "scan"] as const;
const ALLOWLIST_RULE = /^(GET|POST|PUT|PATCH|DELETE) \/[^ ]*$/;

export interface ManifestField {
  key: string;
  label: string;
}

export interface ManifestRowAction {
  label: string;
  method: string;
  path: string;
  body?: Record<string, unknown>;
  form?: string;
  include?: string[];
  condition?: { field: string; equals: unknown };
  confirm?: string;
  refresh?: string[];
  show_result?: string;
}

export interface ManifestLoad {
  id: string;
  path: string;
  title?: string;
  empty_text?: string;
  fields: ManifestField[];
  row_actions?: ManifestRowAction[];
  result?: "list" | "object";
}

export interface ManifestFormField {
  name: string;
  label: string;
  type: string;
  required?: boolean;
  placeholder?: string;
  default?: string;
}

export interface ManifestSubmit {
  label: string;
  method: string;
  path: string;
  include?: string[];
  body?: Record<string, unknown>;
  refresh?: string[];
  success?: string;
}

export interface JsonSchema {
  type?: string | string[];
  required?: string[];
  properties?: Record<string, JsonSchema>;
  minLength?: number;
  minimum?: number;
  format?: string;
  pattern?: string;
}

export interface ManifestForm {
  id: string;
  title?: string;
  fields: ManifestFormField[];
  schema: JsonSchema;
  submit?: ManifestSubmit;
}

export interface ManifestScreen {
  key: string;
  title: string;
  type: string;
  renderer: "sdui" | "native";
  feature: string;
  capabilities?: string[];
  allowlist: string[];
  note?: string;
  forms?: ManifestForm[];
  loads?: ManifestLoad[];
}

export interface ManifestPayload {
  v: number;
  renderer_version: number;
  ttl_seconds?: number;
  channel?: string;
  brand?: string | null;
  features?: string[];
  screens: ManifestScreen[];
}

export interface RawManifest {
  payload: string;
  alg: string;
  kid: string | null;
  signature: string | null;
}

export interface Jwk {
  kty: string;
  crv?: string;
  x?: string;
  kid?: string;
  alg?: string;
}

export interface Jwks {
  keys: Jwk[];
}

export class ManifestError extends Error {}

const BASE64URL =
  "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

export function base64UrlToBytes(value: string): Uint8Array {
  const clean = value.replace(/-/g, "+").replace(/_/g, "/").replace(/=+$/, "");
  const bytes: number[] = [];
  let buffer = 0;
  let bits = 0;
  for (const char of clean) {
    const digit = BASE64URL.indexOf(char);
    if (digit < 0) throw new ManifestError("Base64url tidak sah.");
    buffer = (buffer << 6) | digit;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      bytes.push((buffer >> bits) & 0xff);
    }
  }
  return Uint8Array.from(bytes);
}

export function utf8Encode(value: string): Uint8Array {
  const bytes: number[] = [];
  for (const char of value) {
    const code = char.codePointAt(0) ?? 0;
    if (code < 0x80) bytes.push(code);
    else if (code < 0x800) {
      bytes.push(0xc0 | (code >> 6), 0x80 | (code & 0x3f));
    } else if (code < 0x10000) {
      bytes.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 0x3f), 0x80 | (code & 0x3f));
    } else {
      bytes.push(
        0xf0 | (code >> 18),
        0x80 | ((code >> 12) & 0x3f),
        0x80 | ((code >> 6) & 0x3f),
        0x80 | (code & 0x3f),
      );
    }
  }
  return Uint8Array.from(bytes);
}

export function utf8Decode(bytes: Uint8Array): string {
  let out = "";
  for (let index = 0; index < bytes.length; ) {
    const first = bytes[index++];
    let code: number;
    if (first < 0x80) code = first;
    else if ((first & 0xe0) === 0xc0) {
      code = ((first & 0x1f) << 6) | (bytes[index++] & 0x3f);
    } else if ((first & 0xf0) === 0xe0) {
      code =
        ((first & 0x0f) << 12) |
        ((bytes[index++] & 0x3f) << 6) |
        (bytes[index++] & 0x3f);
    } else {
      code =
        ((first & 0x07) << 18) |
        ((bytes[index++] & 0x3f) << 12) |
        ((bytes[index++] & 0x3f) << 6) |
        (bytes[index++] & 0x3f);
    }
    out += String.fromCodePoint(code);
  }
  return out;
}

/**
 * Verify the screen manifest's EdDSA JWS against the server JWKS, then
 * validate the payload shape. A wrong signature, a forged payload, or an
 * unknown renderer version throws `ManifestError`.
 */
export function verifyManifest(manifest: RawManifest, jwks: Jwks | null): ManifestPayload {
  if (manifest.alg !== "EdDSA") {
    throw new ManifestError("Algoritma manifest tidak didukung.");
  }
  if (manifest.signature) {
    const parts = manifest.signature.split(".");
    if (parts.length !== 3) throw new ManifestError("Format JWS tidak sah.");
    const [headerPart = "", payloadPart = "", signaturePart = ""] = parts;
    let header: { alg?: string; kid?: string };
    try {
      header = JSON.parse(utf8Decode(base64UrlToBytes(headerPart))) as {
        alg?: string;
        kid?: string;
      };
    } catch {
      throw new ManifestError("Header JWS tidak sah.");
    }
    if (header.alg !== "EdDSA") throw new ManifestError("Algoritma JWS tidak didukung.");
    const payloadText = utf8Decode(base64UrlToBytes(payloadPart));
    if (payloadText !== manifest.payload) {
      throw new ManifestError("Payload manifest tidak cocok dengan JWS.");
    }
    if (manifest.kid && header.kid !== manifest.kid) {
      throw new ManifestError("kid manifest tidak cocok.");
    }
    const kid = manifest.kid ?? header.kid;
    const key = jwks?.keys.find(
      (item) => item.kid === kid && item.kty === "OKP" && item.crv === "Ed25519",
    );
    if (!key?.x) throw new ManifestError("Kunci verifikasi manifest tidak ditemukan.");
    const publicKey = base64UrlToBytes(key.x);
    if (publicKey.length !== 32) throw new ManifestError("Kunci publik manifest tidak sah.");
    const signature = base64UrlToBytes(signaturePart);
    if (signature.length !== 64) throw new ManifestError("Tanda tangan manifest tidak sah.");
    const valid = nacl.sign.detached.verify(
      utf8Encode(`${headerPart}.${payloadPart}`),
      signature,
      publicKey,
    );
    if (!valid) throw new ManifestError("Tanda tangan manifest tidak sah.");
  } else if (manifest.kid) {
    throw new ManifestError("Manifest layar tanpa tanda tangan.");
  }
  let payload: ManifestPayload;
  try {
    payload = JSON.parse(manifest.payload) as ManifestPayload;
  } catch {
    throw new ManifestError("Payload manifest bukan JSON sah.");
  }
  validateManifestPayload(payload);
  return payload;
}

export function validateManifestPayload(payload: ManifestPayload): void {
  if (!payload || payload.v !== 1) throw new ManifestError("Versi manifest tidak didukung.");
  if (payload.renderer_version !== RENDERER_VERSION) {
    throw new ManifestError("Versi renderer manifest tidak didukung.");
  }
  if (!Array.isArray(payload.screens)) throw new ManifestError("Daftar layar manifest tidak sah.");
  const seen = new Set<string>();
  for (const screen of payload.screens) {
    if (typeof screen.key !== "string" || screen.key.length === 0 || seen.has(screen.key)) {
      throw new ManifestError("Kunci layar manifest tidak sah.");
    }
    seen.add(screen.key);
    if (!SCREEN_TYPES.includes(screen.type as (typeof SCREEN_TYPES)[number])) {
      throw new ManifestError(`Tipe layar '${screen.type}' tidak dikenal.`);
    }
    if (screen.renderer !== "sdui" && screen.renderer !== "native") {
      throw new ManifestError("Renderer layar tidak dikenal.");
    }
    if (!Array.isArray(screen.allowlist)) {
      throw new ManifestError("Allowlist layar tidak sah.");
    }
    if (screen.renderer === "sdui") {
      for (const rule of screen.allowlist) {
        if (typeof rule !== "string" || !ALLOWLIST_RULE.test(rule)) {
          throw new ManifestError("Aturan allowlist tidak sah.");
        }
      }
      if (screen.allowlist.length === 0) {
        throw new ManifestError("Layar SDUI wajib memiliki allowlist.");
      }
    }
  }
}

/** Match a concrete method+path against allowlist rules (`{id}` is one segment). */
export function allowlistAllows(allowlist: string[], method: string, path: string): boolean {
  const targetMethod = method.toUpperCase();
  const cleanPath = path.split("?")[0] ?? path;
  const actual = cleanPath.split("/");
  return allowlist.some((rule) => {
    const space = rule.indexOf(" ");
    if (space < 0) return false;
    if (rule.slice(0, space).toUpperCase() !== targetMethod) return false;
    const pattern = rule.slice(space + 1).split("/");
    if (pattern.length !== actual.length) return false;
    return pattern.every((segment, index) =>
      /^\{[A-Za-z0-9_]+\}$/.test(segment)
        ? (actual[index] ?? "").length > 0
        : segment === actual[index],
    );
  });
}

/** Fill `{name}` placeholders from a value object; each value is encoded. */
export function resolvePath(template: string, values: Record<string, unknown>): string {
  return template.replace(/\{([A-Za-z0-9_]+)\}/g, (_match, name: string) => {
    const value = values[name];
    if (value === null || value === undefined || String(value).trim() === "") {
      throw new ManifestError(`Nilai ${name} wajib diisi.`);
    }
    return encodeURIComponent(String(value));
  });
}

function schemaTypes(property: JsonSchema | undefined): string[] {
  if (!property?.type) return [];
  return Array.isArray(property.type) ? property.type : [property.type];
}

function coerceScalar(raw: string, numeric: boolean): unknown {
  if (!numeric) return raw;
  const value = Number(raw);
  return Number.isFinite(value) ? value : raw;
}

/** Convert text input values per the form schema; empty optional fields become null. */
export function coerceFormValues(
  form: ManifestForm,
  values: Record<string, string>,
): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const field of form.fields) {
    const property = form.schema.properties?.[field.name];
    const types = schemaTypes(property);
    const raw = (values[field.name] ?? "").trim();
    const numeric = types.includes("number") || types.includes("integer");
    const allowsNull = types.includes("null");
    if (raw === "") {
      if (field.default !== undefined && field.default !== "") {
        out[field.name] = coerceScalar(field.default, numeric);
      } else if (allowsNull || !(form.schema.required ?? []).includes(field.name)) {
        out[field.name] = null;
      } else {
        out[field.name] = "";
      }
    } else {
      out[field.name] = coerceScalar(raw, numeric);
    }
  }
  return out;
}

function matchesType(type: string, value: unknown): boolean {
  switch (type) {
    case "string":
      return typeof value === "string";
    case "number":
      return typeof value === "number" && Number.isFinite(value);
    case "integer":
      return typeof value === "number" && Number.isInteger(value);
    case "boolean":
      return typeof value === "boolean";
    case "null":
      return value === null;
    default:
      return true;
  }
}

/** Validate a form from the manifest's JSON schema; returns the first error message. */
export function validateForm(schema: JsonSchema, values: Record<string, unknown>): string | null {
  for (const name of schema.required ?? []) {
    const value = values[name];
    if (
      value === null ||
      value === undefined ||
      (typeof value === "string" && value.trim() === "")
    ) {
      return `${name} wajib diisi.`;
    }
  }
  for (const [name, property] of Object.entries(schema.properties ?? {})) {
    const value = values[name];
    if (value === null || value === undefined) continue;
    const types = schemaTypes(property);
    if (types.length > 0 && !types.some((type) => matchesType(type, value))) {
      return `${name} tidak valid.`;
    }
    if (typeof value === "number") {
      if (property.minimum !== undefined && value < property.minimum) {
        return `${name} minimal ${property.minimum}.`;
      }
    }
    if (typeof value === "string") {
      if (property.minLength !== undefined && value.trim().length < property.minLength) {
        return `${name} minimal ${property.minLength} karakter.`;
      }
      const text = property.format === "uuid" ? value.trim() : value;
      if (
        property.format === "uuid" &&
        !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(text)
      ) {
        return `${name} harus UUID yang sah.`;
      }
      if (property.pattern && !new RegExp(property.pattern).test(value)) {
        return `${name} formatnya tidak sah.`;
      }
    }
  }
  return null;
}

export interface BootstrapCacheEnvelope<TBootstrap> {
  version: number;
  saved_at: number;
  expires_at: number;
  etag: string | null;
  bootstrap: TBootstrap;
  manifest: ManifestPayload;
}

export function isCacheFresh(
  entry: { expires_at: number } | null | undefined,
  now = Date.now(),
): boolean {
  return !!entry && entry.expires_at > now;
}

export function nextExpiry(now: number, ttlSeconds?: number): number {
  const ttl = Math.max(30, Math.min(ttlSeconds ?? DEFAULT_TTL_SECONDS, 86400));
  return now + ttl * 1000;
}
