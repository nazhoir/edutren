import Constants from "expo-constants";
import * as Crypto from "expo-crypto";
import * as SecureStore from "expo-secure-store";
import { Platform } from "react-native";
import * as Updates from "expo-updates";
import { fetchPublicJson, requestMeta, type MetaResponse } from "./api";
import {
  CACHE_VERSION,
  isCacheFresh,
  nextExpiry,
  RENDERER_VERSION,
  verifyManifest,
  type BootstrapCacheEnvelope,
  type Jwks,
  type ManifestPayload,
} from "./sdui";

const INSTALL_ID_KEY = "postren_install_id";
export const BOOTSTRAP_CACHE_KEY = "postren_bootstrap_v2";
const LEGACY_BOOTSTRAP_CACHE_KEY = "postren_bootstrap_v1";

type Theme = MobileBootstrap["theme"];
let themeCache: Theme | null = null;
const themeListeners = new Set<(theme: Theme) => void>();

function publishTheme(theme: Theme) {
  themeCache = theme;
  for (const listener of themeListeners) listener(theme);
}

/** Tema terakhir yang diketahui; `_layout` memakainya sebelum bootstrap baru tiba. */
export function subscribeTheme(listener: (theme: Theme) => void): () => void {
  themeListeners.add(listener);
  if (themeCache) listener(themeCache);
  return () => {
    themeListeners.delete(listener);
  };
}

export async function clearBootstrapCache(): Promise<void> {
  themeCache = null;
  jwksCache = null;
  await SecureStore.deleteItemAsync(BOOTSTRAP_CACHE_KEY);
  await SecureStore.deleteItemAsync(LEGACY_BOOTSTRAP_CACHE_KEY);
}

export interface BootstrapFeature {
  key: string;
  label: string;
  modules: string[];
  enabled: boolean;
  reason: string | null;
  message: string | null;
}

export interface MobileBootstrap {
  server_time: string;
  app_version: string;
  platform: string;
  channel: string;
  brand: { slug: string; display_name: string; primary_color: string } | null;
  theme: {
    primary_color: string;
    background_color: string;
    surface_color: string;
    text_color: string;
  };
  terminology: Record<string, string>;
  features: BootstrapFeature[];
  screens: {
    key: string;
    kind: string;
    title: string;
    renderer?: string;
    feature?: string;
    note?: string | null;
  }[];
  hidden_screens: { key: string; title: string; reason: string; message: string | null }[];
  manifest: {
    payload: string;
    alg: string;
    kid: string | null;
    signature: string | null;
    renderer_version?: number;
    ttl_seconds?: number;
  };
  update: {
    channel: string;
    available: boolean;
    required: boolean;
    runtime_version: string | null;
    min_app_version: string | null;
    latest_version: string | null;
    rollout_percent: number | null;
    release_notes: string | null;
  };
}

export interface LoadedBootstrap extends MobileBootstrap {
  manifestData: ManifestPayload | null;
  offline?: boolean;
}

const CHANNELS = ["development", "preview", "production"];

function channel(): string {
  const running = Updates.channel ?? "production";
  return CHANNELS.includes(running) ? running : "production";
}

// Kapabilitas native build saat ini; pabrik white-label menambahkannya lewat
// `EXPO_PUBLIC_MOBILE_CAPABILITIES` sesuai modul native yang dipasang (T-273).
export function reportedCapabilities(): string[] {
  const raw = Constants.expoConfig?.extra?.mobileCapabilities as string | string[] | undefined;
  if (Array.isArray(raw)) return raw;
  return (raw ?? "camera,location")
    .split(",")
    .map((value) => value.trim().toLowerCase())
    .filter(Boolean);
}

async function installId(): Promise<string> {
  const stored = await SecureStore.getItemAsync(INSTALL_ID_KEY);
  if (stored) return stored;
  const created = Crypto.randomUUID();
  await SecureStore.setItemAsync(INSTALL_ID_KEY, created);
  return created;
}

let jwksCache: { fetchedAt: number; jwks: Jwks } | null = null;

async function fetchJwks(): Promise<Jwks | null> {
  const now = Date.now();
  if (jwksCache && now - jwksCache.fetchedAt < 300_000) return jwksCache.jwks;
  try {
    const jwks = await fetchPublicJson<Jwks>("/public/sso/jwks");
    jwksCache = { fetchedAt: now, jwks };
    return jwks;
  } catch {
    return jwksCache?.jwks ?? null;
  }
}

async function readCache(): Promise<BootstrapCacheEnvelope<MobileBootstrap> | null> {
  try {
    const raw = await SecureStore.getItemAsync(BOOTSTRAP_CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<BootstrapCacheEnvelope<MobileBootstrap>>;
    if (parsed.version !== CACHE_VERSION || !parsed.bootstrap || !parsed.manifest) return null;
    if (parsed.bootstrap.theme) publishTheme(parsed.bootstrap.theme);
    return parsed as BootstrapCacheEnvelope<MobileBootstrap>;
  } catch {
    return null;
  }
}

async function writeCache(entry: BootstrapCacheEnvelope<MobileBootstrap>): Promise<void> {
  try {
    await SecureStore.setItemAsync(BOOTSTRAP_CACHE_KEY, JSON.stringify(entry));
  } catch {
    // Penyimpanan aman penuh/tidak tersedia: sesi tetap berjalan tanpa cache.
  }
}

function fromCache(entry: BootstrapCacheEnvelope<MobileBootstrap>, offline = false): LoadedBootstrap {
  if (entry.bootstrap.theme) publishTheme(entry.bootstrap.theme);
  return { ...entry.bootstrap, manifestData: entry.manifest, offline };
}

async function cached(): Promise<LoadedBootstrap | null> {
  const entry = await readCache();
  return entry ? fromCache(entry) : null;
}

/** Bootstrap terbaru dari server; bila jaringan gagal, pakai salinan terakhir. */
export async function loadBootstrap(): Promise<LoadedBootstrap | null> {
  const entry = await readCache();
  const now = Date.now();
  if (entry && isCacheFresh(entry, now)) {
    return fromCache(entry);
  }
  const params = new URLSearchParams({
    app_version: Constants.expoConfig?.version ?? "0.1.0",
    runtime_version: Updates.runtimeVersion ?? "0.1.0",
    platform: Platform.OS === "ios" ? "ios" : "android",
    channel: channel(),
    capabilities: reportedCapabilities().join(","),
    install_id: await installId(),
    renderer_version: String(RENDERER_VERSION),
  });
  const brand = Constants.expoConfig?.extra?.LOCKED_BRAND_SLUG as string | undefined;
  if (brand) params.set("brand", brand);

  let meta: MetaResponse<MobileBootstrap>;
  try {
    meta = await requestMeta<MobileBootstrap>(
      `/mobile/bootstrap?${params.toString()}`,
      {},
      entry?.etag ?? null,
    );
  } catch (error) {
    if (entry) return fromCache(entry, true);
    throw error;
  }

  if (meta.notModified && entry) {
    const expires = nextExpiry(now, entry.manifest.ttl_seconds);
    await writeCache({ ...entry, saved_at: now, expires_at: expires, etag: meta.etag ?? entry.etag });
    return fromCache(entry);
  }
  if (!meta.data) throw new Error("Bootstrap kosong.");

  const fresh = meta.data;
  // Tanda tangan salah/payload palsu/versi renderer tak dikenal ditolak dan
  // tidak pernah menggantikan cache layar terverifikasi (T-271).
  const jwks = fresh.manifest.signature || fresh.manifest.kid ? await fetchJwks() : null;
  const manifest = verifyManifest(fresh.manifest, jwks);
  const expires = nextExpiry(now, manifest.ttl_seconds ?? fresh.manifest.ttl_seconds);
  await writeCache({
    version: CACHE_VERSION,
    saved_at: now,
    expires_at: expires,
    etag: meta.etag,
    bootstrap: fresh,
    manifest,
  });
  if (fresh.theme) publishTheme(fresh.theme);
  return { ...fresh, manifestData: manifest };
}

export async function cachedBootstrap(): Promise<LoadedBootstrap | null> {
  return cached();
}
