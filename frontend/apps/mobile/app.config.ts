import type { ConfigContext, ExpoConfig } from "expo/config";

import base from "./app.json";

// Hanya slug huruf kecil, angka, dan tanda hubung; juga dipakai sebagai kunci branding.
const SLUG_PATTERN = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const DEFAULT_PRIMARY_COLOR = "#0f766e";
const DEFAULT_SPLASH = "./assets/splash.png";

function packageId(slug: string, override: string | undefined): string {
  if (override && override.trim()) return override.trim();
  return `id.edutren.${slug.replace(/[^a-z0-9]/g, "")}.mobile`;
}

// Project ID EAS dipakai untuk URL OTA; tanpa itu expo-updates memakai bundel di perangkat.
const projectId =
  process.env.EAS_PROJECT_ID?.trim() ||
  process.env.EXPO_PUBLIC_EAS_PROJECT_ID?.trim();

// T-272: sertifikat kode penanda tangan pembaruan (PEM) diberikan operator lewat
// berkas; tanpa itu pembaruan OTA tidak wajib bertanda tangan.
const updatesCertificate = process.env.EXPO_UPDATES_CODE_SIGNING_CERTIFICATE?.trim();
const updatesKeyId = process.env.EXPO_UPDATES_CODE_SIGNING_KEY_ID?.trim() || "main";

// T-273: gabungan kapabilitas native yang dibangun untuk merek ini. Nilai ini
// dilaporkan klien ke `/mobile/bootstrap` saat negosiasi fitur.
function mobileCapabilities(): string[] {
  const raw = process.env.EXPO_PUBLIC_MOBILE_CAPABILITIES?.trim() || "camera,location";
  const values: string[] = [];
  for (const value of raw.split(",")) {
    const normalized = value.trim().toLowerCase();
    if (normalized && !values.includes(normalized)) values.push(normalized);
  }
  return values;
}

function withReleaseConfig(
  cfg: ExpoConfig,
  primaryColor: string,
  splash: string,
): ExpoConfig {
  const plugins: NonNullable<ExpoConfig["plugins"]> = [...(cfg.plugins ?? [])];
  const has = (name: string) =>
    plugins.some((plugin) => (Array.isArray(plugin) ? plugin[0] : plugin) === name);
  if (!has("expo-splash-screen")) {
    plugins.push([
      "expo-splash-screen",
      {
        backgroundColor: primaryColor,
        image: splash,
        imageWidth: 240,
        resizeMode: "contain",
      },
    ]);
  }
  if (!has("expo-updates")) {
    plugins.push("expo-updates");
  }
  if (!has("expo-build-properties")) {
    plugins.push([
      "expo-build-properties",
      {
        android: {
          enableProguardInReleaseBuilds: true,
          enableShrinkResourcesInReleaseBuilds: true,
        },
      },
    ]);
  }
  const updates: NonNullable<ExpoConfig["updates"]> = {
    ...(projectId
      ? {
          url: `https://u.expo.dev/${projectId}`,
          checkAutomatically: "ON_LOAD" as const,
          fallbackToCacheTimeout: 0,
        }
      : {}),
    ...(updatesCertificate
      ? {
          codeSigningCertificate: updatesCertificate,
          codeSigningMetadata: {
            keyid: updatesKeyId,
            alg: "rsa-v1_5-sha256" as const,
          },
        }
      : {}),
  };
  return {
    ...cfg,
    plugins,
    runtimeVersion: { policy: "appVersion" },
    ...(projectId || updatesCertificate ? { updates } : {}),
    extra: {
      ...cfg.extra,
      mobileCapabilities: mobileCapabilities(),
      ...(projectId ? { eas: { projectId } } : {}),
    },
  };
}

export default ({ config }: ConfigContext): ExpoConfig => {
  const slug = process.env.BRAND_TENANT_SLUG?.trim();
  if (!slug) {
    return withReleaseConfig(
      { ...base.expo, ...config } as ExpoConfig,
      DEFAULT_PRIMARY_COLOR,
      DEFAULT_SPLASH,
    );
  }
  if (!SLUG_PATTERN.test(slug)) {
    throw new Error(`BRAND_TENANT_SLUG tidak valid: ${slug}`);
  }

  const appName = (process.env.BRAND_APP_NAME?.trim() || base.expo.name).slice(0, 30);
  const scheme = `edutren-${slug}`;
  const icon = process.env.BRAND_ICON_PATH?.trim();
  const splash = process.env.BRAND_SPLASH_PATH?.trim() || DEFAULT_SPLASH;
  const primaryColor = process.env.BRAND_PRIMARY_COLOR?.trim() || DEFAULT_PRIMARY_COLOR;

  return withReleaseConfig(
    {
      ...base.expo,
      ...config,
      name: appName,
      slug: `edutren-${slug}`,
      scheme,
      version: base.expo.version,
      icon: icon || undefined,
      android: {
        ...base.expo.android,
        package: packageId(slug, process.env.BRAND_ANDROID_PACKAGE),
      },
      ios: {
        ...base.expo.ios,
        bundleIdentifier: packageId(slug, process.env.BRAND_IOS_BUNDLE_IDENTIFIER),
      },
      extra: { LOCKED_BRAND_SLUG: slug, brandPrimaryColor: primaryColor },
    } as ExpoConfig,
    primaryColor,
    splash,
  );
};
