import { useState } from "react";
import { Alert, StyleSheet, Text, TextInput, TouchableOpacity, View } from "react-native";
import { useRouter } from "expo-router";
import { ApiError, post, setToken } from "../lib/api";
import { loginWithSso, ssoConfigured } from "../lib/sso";

interface LoginResponse {
  access_token: string;
  refresh_token: string;
}

export default function LoginScreen() {
  const router = useRouter();
  const [identifier, setIdentifier] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);

  async function handleLogin() {
    if (!identifier.trim() || !password) {
      Alert.alert("Login", "Isi identitas dan kata sandi.");
      return;
    }
    setBusy(true);
    try {
      const result = await post<LoginResponse>("/auth/login", {
        identifier: identifier.trim(),
        password,
      });
      await setToken(result.access_token, result.refresh_token);
      router.replace("/");
    } catch (error) {
      const message = error instanceof ApiError ? error.message : "Gagal terhubung ke server.";
      Alert.alert("Login gagal", message);
    } finally {
      setBusy(false);
    }
  }

  // T-243: login lewat browser sistem (bukan WebView) dengan PKCE S256.
  async function handleSso() {
    setBusy(true);
    try {
      await loginWithSso();
      router.replace("/");
    } catch (error) {
      const message = error instanceof ApiError ? error.message : "Gagal terhubung ke server.";
      Alert.alert("Login SSO gagal", message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <View style={styles.container}>
      <Text style={styles.title}>Masuk ke Edutren</Text>
      <TextInput
        style={styles.input}
        placeholder="Email atau Nomor HP"
        value={identifier}
        onChangeText={setIdentifier}
        autoCapitalize="none"
      />
      <TextInput
        style={styles.input}
        placeholder="Kata Sandi"
        value={password}
        onChangeText={setPassword}
        secureTextEntry
      />
      <TouchableOpacity style={styles.button} onPress={() => void handleLogin()} disabled={busy}>
        <Text style={styles.buttonText}>{busy ? "Memproses" : "Masuk"}</Text>
      </TouchableOpacity>
      {ssoConfigured() ? (
        <TouchableOpacity
          style={styles.secondary}
          onPress={() => void handleSso()}
          disabled={busy}
        >
          <Text style={styles.secondaryText}>Masuk dengan SSO</Text>
        </TouchableOpacity>
      ) : null}
    </View>
  );
}

const styles = StyleSheet.create({
  container: { flex: 1, padding: 20, gap: 12, backgroundColor: "#f8fafc" },
  title: { fontSize: 24, fontWeight: "700", color: "#0f172a", marginBottom: 8 },
  input: {
    backgroundColor: "#ffffff",
    borderWidth: 1,
    borderColor: "#cbd5e1",
    borderRadius: 8,
    padding: 12,
    minHeight: 48,
    color: "#0f172a",
  },
  button: {
    backgroundColor: "#0f766e",
    borderRadius: 8,
    padding: 14,
    alignItems: "center",
    minHeight: 48,
  },
  buttonText: { color: "#ffffff", fontWeight: "600" },
  secondary: {
    borderWidth: 1,
    borderColor: "#0f766e",
    borderRadius: 8,
    padding: 14,
    alignItems: "center",
    minHeight: 48,
  },
  secondaryText: { color: "#0f766e", fontWeight: "600" },
});
