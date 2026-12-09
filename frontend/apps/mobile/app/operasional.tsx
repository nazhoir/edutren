import { useCallback, useEffect, useState } from "react";
import { Alert, ScrollView, Text, TextInput, TouchableOpacity, View } from "react-native";
import { ApiError, list, post } from "../lib/api";
import { styles } from "../lib/styles";

interface RunRow {
  id: string;
  period: string;
  cutoff_date: string | null;
  status: string;
}

interface JobRow {
  id: string;
  direction: string;
  status: string;
  transport_status: string;
  transport_attempts: number;
  last_error: string | null;
}

export default function OperationsScreen() {
  const [runs, setRuns] = useState<RunRow[]>([]);
  const [jobs, setJobs] = useState<JobRow[]>([]);
  const [period, setPeriod] = useState("");
  const [cutoff, setCutoff] = useState("");
  const [journalId, setJournalId] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const [nextRuns, nextJobs] = await Promise.all([
        list<RunRow>("/payroll/runs"),
        list<JobRow>("/pddikti/jobs"),
      ]);
      setRuns(nextRuns);
      setJobs(nextJobs);
    } catch (error) {
      Alert.alert("Operasional", error instanceof ApiError ? error.message : "Gagal memuat data.");
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function createRun() {
    setBusy(true);
    try {
      await post("/payroll/runs", { period, cutoff_date: cutoff || null });
      setPeriod("");
      setCutoff("");
      await load();
      Alert.alert("Penggajian", "Run dibuat dengan cutoff.");
    } catch (error) {
      Alert.alert("Penggajian gagal", error instanceof ApiError ? error.message : "Permintaan gagal.");
    } finally {
      setBusy(false);
    }
  }

  async function reverseJournal() {
    setBusy(true);
    try {
      await post(`/accounting/journals/${journalId.trim()}/reverse`, {});
      setJournalId("");
      Alert.alert("Jurnal", "Jurnal dibalik.");
    } catch (error) {
      Alert.alert("Jurnal gagal", error instanceof ApiError ? error.message : "Permintaan gagal.");
    } finally {
      setBusy(false);
    }
  }

  async function dispatch(job: JobRow) {
    setBusy(true);
    try {
      const row = await post<JobRow>(`/pddikti/jobs/${job.id}/dispatch`, {});
      await load();
      Alert.alert(
        "Feeder",
        row.transport_status === "SENT"
          ? `Terkirim dalam ${row.transport_attempts} percobaan.`
          : `Gagal: ${row.last_error ?? "tanpa pesan"}`,
      );
    } catch (error) {
      Alert.alert("Feeder gagal", error instanceof ApiError ? error.message : "Permintaan gagal.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Operasional</Text>
      <Text style={styles.note}>Cutoff penggajian, pembalikan jurnal, dan pengiriman feeder.</Text>

      <Text style={styles.title}>Penggajian</Text>
      <TextInput
        style={styles.input}
        placeholder="Periode (2026-12)"
        value={period}
        onChangeText={setPeriod}
      />
      <TextInput
        style={styles.input}
        placeholder="Cutoff (YYYY-MM-DD)"
        value={cutoff}
        onChangeText={setCutoff}
      />
      <TouchableOpacity style={styles.button} onPress={() => void createRun()} disabled={busy}>
        <Text style={styles.buttonText}>Buat Run</Text>
      </TouchableOpacity>
      {runs.map((run) => (
        <Text key={run.id} style={styles.note}>
          {run.period} · cutoff {run.cutoff_date ?? "—"} · {run.status}
        </Text>
      ))}

      <Text style={styles.title}>Balik Jurnal</Text>
      <TextInput
        style={styles.input}
        placeholder="ID Jurnal (UUID)"
        value={journalId}
        onChangeText={setJournalId}
        autoCapitalize="none"
      />
      <TouchableOpacity style={styles.button} onPress={() => void reverseJournal()} disabled={busy}>
        <Text style={styles.buttonText}>Balik Jurnal</Text>
      </TouchableOpacity>

      <Text style={styles.title}>Antrean Feeder</Text>
      {jobs.length === 0 ? <Text style={styles.note}>Belum ada job sinkronisasi.</Text> : null}
      {jobs.map((job) => (
        <View key={job.id} style={styles.card}>
          <Text style={styles.note}>
            {job.direction} · pre-flight {job.status} · kirim {job.transport_status}
            {job.transport_attempts > 0 ? ` · ${job.transport_attempts}x` : ""}
          </Text>
          <TouchableOpacity
            style={styles.button}
            onPress={() => void dispatch(job)}
            disabled={busy || job.direction !== "PUSH"}
          >
            <Text style={styles.buttonText}>Kirim</Text>
          </TouchableOpacity>
        </View>
      ))}
    </ScrollView>
  );
}
