import { useCallback, useEffect, useState } from "react";
import {
  Alert,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  TouchableOpacity,
  View,
} from "react-native";
import * as ImagePicker from "expo-image-picker";
import { ApiError, request } from "../lib/api";
import { cachedBootstrap, loadBootstrap, type LoadedBootstrap } from "../lib/bootstrap";
import {
  allowlistAllows,
  coerceFormValues,
  resolvePath,
  validateForm,
  type ManifestField,
  type ManifestForm,
  type ManifestFormField,
  type ManifestLoad,
  type ManifestRowAction,
} from "../lib/sdui";
import { styles } from "../lib/styles";

function errorMessage(error: unknown): string {
  return error instanceof ApiError || error instanceof Error
    ? error.message
    : "Permintaan gagal.";
}

function initialFormValues(form: ManifestForm): Record<string, string> {
  const values: Record<string, string> = {};
  for (const field of form.fields) values[field.name] = field.default ?? "";
  return values;
}

function buildBody(
  body: Record<string, unknown> | undefined,
  include: string[] | undefined,
  values: Record<string, unknown>,
): Record<string, unknown> {
  const out: Record<string, unknown> = { ...(body ?? {}) };
  for (const name of include ?? []) {
    if (Object.prototype.hasOwnProperty.call(values, name)) out[name] = values[name];
  }
  return out;
}

function itemList(raw: unknown): Record<string, unknown>[] {
  if (Array.isArray(raw)) {
    return raw.filter((item): item is Record<string, unknown> =>
      Boolean(item) && typeof item === "object",
    );
  }
  if (raw && typeof raw === "object") return [raw as Record<string, unknown>];
  return [];
}

function formatValue(value: unknown): string {
  if (value === null || value === undefined || value === "") return "-";
  if (typeof value === "object") return JSON.stringify(value);
  return String(value);
}

interface Props {
  screenKey: string;
  itemId?: string;
}

/**
 * Renderer SDUI v1 (T-271/T-274): merangkai komponen yang sudah ada di biner
 * dari manifest layar bertanda tangan. Semua aksi diperiksa allowlist manifest
 * dan tetap diotorisasi server.
 */
export function SduiScreen({ screenKey, itemId }: Props) {
  const [bootstrap, setBootstrap] = useState<LoadedBootstrap | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [values, setValues] = useState<Record<string, Record<string, string>>>({});
  const [data, setData] = useState<Record<string, unknown>>({});
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    void (async () => {
      const local = await cachedBootstrap();
      if (active && local) setBootstrap(local);
      try {
        const fresh = await loadBootstrap();
        if (active && fresh) {
          setBootstrap(fresh);
          setError(null);
        } else if (active && !local) {
          setError("Bootstrap tidak tersedia.");
        }
      } catch (caught) {
        if (active && !local) setError(errorMessage(caught));
      }
    })();
    return () => {
      active = false;
    };
  }, []);

  const screen = bootstrap?.manifestData?.screens.find((item) => item.key === screenKey) ?? null;

  useEffect(() => {
    if (!screen) return;
    const next: Record<string, Record<string, string>> = {};
    for (const form of screen.forms ?? []) next[form.id] = initialFormValues(form);
    setValues(next);
  }, [screen?.key]);

  const refreshLoads = useCallback(
    async (ids?: string[]) => {
      if (!screen) return;
      const loads = (screen.loads ?? []).filter((load) => !ids || ids.includes(load.id));
      const results: Record<string, unknown> = {};
      for (const load of loads) {
        let path = load.path;
        try {
          if (load.path.includes("{")) path = resolvePath(load.path, { id: itemId });
        } catch (caught) {
          Alert.alert(screen.title, errorMessage(caught));
          continue;
        }
        if (!allowlistAllows(screen.allowlist, "GET", path)) {
          Alert.alert("Ditolak", "Permintaan tidak ada dalam allowlist manifest.");
          continue;
        }
        try {
          results[load.id] = await request<unknown>(path);
        } catch (caught) {
          Alert.alert(screen.title, errorMessage(caught));
        }
      }
      if (Object.keys(results).length > 0) {
        setData((previous) => ({ ...previous, ...results }));
      }
    },
    [screen, itemId],
  );

  useEffect(() => {
    if (screen && screen.renderer === "sdui") void refreshLoads();
  }, [screen, refreshLoads]);

  function setField(formId: string, name: string, value: string) {
    setValues((previous) => ({
      ...previous,
      [formId]: { ...(previous[formId] ?? {}), [name]: value },
    }));
  }

  async function pickImage(formId: string, name: string) {
    try {
      const result = await ImagePicker.launchImageLibraryAsync({ quality: 0.7 });
      if (!result.canceled && result.assets[0]) setField(formId, name, result.assets[0].uri);
    } catch (caught) {
      Alert.alert("Gagal", errorMessage(caught));
    }
  }

  async function submitForm(form: ManifestForm) {
    const submit = form.submit;
    if (!submit || !screen) return;
    const coerced = coerceFormValues(form, values[form.id] ?? {});
    const validation = validateForm(form.schema, coerced);
    if (validation) {
      Alert.alert(form.title ?? screen.title, validation);
      return;
    }
    let path: string;
    try {
      path = resolvePath(submit.path, coerced);
    } catch (caught) {
      Alert.alert("Gagal", errorMessage(caught));
      return;
    }
    if (!allowlistAllows(screen.allowlist, submit.method, path)) {
      Alert.alert("Ditolak", "Aksi tidak ada dalam allowlist manifest.");
      return;
    }
    setBusy(true);
    try {
      await request(path, {
        method: submit.method,
        body: JSON.stringify(buildBody(submit.body, submit.include, coerced)),
      });
      if (submit.success) Alert.alert(screen.title, submit.success);
      setValues((previous) => ({ ...previous, [form.id]: initialFormValues(form) }));
      if (submit.refresh?.length) await refreshLoads(submit.refresh);
    } catch (caught) {
      Alert.alert(screen.title, errorMessage(caught));
    } finally {
      setBusy(false);
    }
  }

  async function executeRowAction(
    load: ManifestLoad,
    item: Record<string, unknown>,
    action: ManifestRowAction,
  ) {
    if (!screen) return;
    let actionValues: Record<string, unknown> = {};
    if (action.form) {
      const form = screen.forms?.find((candidate) => candidate.id === action.form);
      if (!form) {
        Alert.alert("Gagal", "Form aksi tidak ditemukan.");
        return;
      }
      actionValues = coerceFormValues(form, values[form.id] ?? {});
      const validation = validateForm(form.schema, actionValues);
      if (validation) {
        Alert.alert(form.title ?? screen.title, validation);
        return;
      }
    }
    let path: string;
    try {
      path = resolvePath(action.path, { ...item, ...actionValues });
    } catch (caught) {
      Alert.alert("Gagal", errorMessage(caught));
      return;
    }
    if (!allowlistAllows(screen.allowlist, action.method, path)) {
      Alert.alert("Ditolak", "Aksi tidak ada dalam allowlist manifest.");
      return;
    }
    setBusy(true);
    try {
      const result = await request<Record<string, unknown> | null>(path, {
        method: action.method,
        body: JSON.stringify(buildBody(action.body, action.include, actionValues)),
      });
      if (action.show_result === "pddikti") {
        const status = result?.transport_status;
        const attempts = result?.transport_attempts;
        const lastError = result?.last_error;
        Alert.alert(
          "Feeder",
          status === "SENT"
            ? `Terkirim dalam ${String(attempts ?? 0)} percobaan.`
            : `Gagal: ${String(lastError ?? "tanpa pesan")}`,
        );
      }
      if (action.refresh?.length) await refreshLoads(action.refresh);
    } catch (caught) {
      Alert.alert(screen.title, errorMessage(caught));
    } finally {
      setBusy(false);
    }
  }

  function handleRowAction(
    load: ManifestLoad,
    item: Record<string, unknown>,
    action: ManifestRowAction,
  ) {
    const run = () => void executeRowAction(load, item, action);
    if (action.confirm) {
      Alert.alert(screen?.title ?? "Konfirmasi", action.confirm, [
        { text: "Batal", style: "cancel" },
        { text: "Ya", onPress: run },
      ]);
    } else {
      run();
    }
  }

  function renderField(form: ManifestForm, field: ManifestFormField) {
    const value = values[form.id]?.[field.name] ?? "";
    if (field.type === "image") {
      const usingDefault = value === "" || value === field.default;
      return (
        <View key={field.name} style={sduiStyles.field}>
          <TouchableOpacity
            style={styles.button}
            onPress={() => void pickImage(form.id, field.name)}
          >
            <Text style={styles.buttonText}>
              {usingDefault ? field.label : `Ganti ${field.label}`}
            </Text>
          </TouchableOpacity>
          {usingDefault ? null : <Text style={styles.note}>{value}</Text>}
        </View>
      );
    }
    return (
      <TextInput
        key={field.name}
        style={styles.input}
        placeholder={field.placeholder ?? field.label}
        value={value}
        onChangeText={(text) => setField(form.id, field.name, text)}
        keyboardType={field.type === "number" ? "numeric" : "default"}
        autoCapitalize={field.type === "uuid" ? "none" : "sentences"}
      />
    );
  }

  function renderLoad(load: ManifestLoad) {
    const raw = data[load.id];
    const items = itemList(raw);
    return (
      <View key={load.id} style={sduiStyles.block}>
        {load.title ? <Text style={sduiStyles.sectionTitle}>{load.title}</Text> : null}
        {items.length === 0 ? (
          <Text style={styles.note}>{load.empty_text ?? "Belum ada data."}</Text>
        ) : (
          items.map((item, index) => (
            <View key={String(item.id ?? index)} style={styles.card}>
              {load.fields.map((field: ManifestField) => (
                <Text key={field.key} style={styles.note}>
                  {field.label}: {formatValue(item[field.key])}
                </Text>
              ))}
              {(load.row_actions ?? [])
                .filter(
                  (action) =>
                    !action.condition ||
                    item[action.condition.field] === action.condition.equals,
                )
                .map((action) => (
                  <TouchableOpacity
                    key={action.label}
                    style={styles.button}
                    disabled={busy}
                    onPress={() => handleRowAction(load, item, action)}
                  >
                    <Text style={styles.buttonText}>{action.label}</Text>
                  </TouchableOpacity>
                ))}
            </View>
          ))
        )}
      </View>
    );
  }

  if (!bootstrap) {
    return (
      <ScrollView contentContainerStyle={styles.container}>
        <Text style={styles.title}>Memuat layar…</Text>
        {error ? <Text style={styles.note}>{error}</Text> : null}
      </ScrollView>
    );
  }

  if (!screen) {
    const hidden = bootstrap.hidden_screens.find((item) => item.key === screenKey);
    return (
      <ScrollView contentContainerStyle={styles.container}>
        <Text style={styles.title}>{hidden?.title ?? "Layar tidak tersedia"}</Text>
        <Text style={styles.note}>
          {hidden?.message ?? "Layar tidak tersedia untuk akun atau perangkat ini."}
        </Text>
      </ScrollView>
    );
  }

  if (screen.renderer === "native") {
    return (
      <ScrollView contentContainerStyle={styles.container}>
        <Text style={styles.title}>{screen.title}</Text>
        <Text style={styles.note}>Layar ini berjalan native dan dibuka dari menu utama.</Text>
      </ScrollView>
    );
  }

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>{screen.title}</Text>
      {bootstrap.offline ? (
        <Text style={sduiStyles.notice}>Mode offline: menampilkan manifest terakhir.</Text>
      ) : null}
      {screen.note ? <Text style={styles.note}>{screen.note}</Text> : null}
      {(screen.forms ?? []).map((form) => (
        <View key={form.id} style={sduiStyles.block}>
          {form.title ? <Text style={sduiStyles.sectionTitle}>{form.title}</Text> : null}
          {form.fields.map((field) => renderField(form, field))}
          {form.submit ? (
            <TouchableOpacity
              style={styles.button}
              disabled={busy}
              onPress={() => void submitForm(form)}
            >
              <Text style={styles.buttonText}>{form.submit.label}</Text>
            </TouchableOpacity>
          ) : null}
        </View>
      ))}
      {(screen.loads ?? []).map((load) => renderLoad(load))}
    </ScrollView>
  );
}

export default SduiScreen;

const sduiStyles = StyleSheet.create({
  block: { gap: 8, marginBottom: 8 },
  sectionTitle: { fontSize: 18, fontWeight: "600", color: "#0f172a", marginTop: 8 },
  field: { gap: 6 },
  notice: {
    backgroundColor: "#fef3c7",
    borderRadius: 8,
    padding: 10,
    fontSize: 12,
    color: "#92400e",
  },
});
