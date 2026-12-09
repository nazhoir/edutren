import { useState } from "react";
import { Alert, ScrollView, Text, TextInput, TouchableOpacity, View } from "react-native";
import * as Location from "expo-location";
import { ApiError, post } from "../lib/api";
import { styles } from "../lib/styles";

export default function AttendanceScreen() {
  const [personId, setPersonId] = useState("");
  const [personType, setPersonType] = useState("GTK");
  const [busy, setBusy] = useState(false);

  async function checkIn() {
    const permission = await Location.requestForegroundPermissionsAsync();
    if (!permission.granted) {
      Alert.alert("Presensi", "Izin lokasi diperlukan untuk presensi GPS.");
      return;
    }
    setBusy(true);
    try {
      const position = await Location.getCurrentPositionAsync({});
      const today = new Date().toISOString().slice(0, 10);
      await post("/attendance", {
        person_id: personId.trim(),
        person_type: personType,
        attendance_date: today,
        method: "GPS",
        latitude: position.coords.latitude,
        longitude: position.coords.longitude,
      });
      Alert.alert("Presensi", "Kehadiran tercatat.");
    } catch (error) {
      const message = error instanceof ApiError ? error.message : "Gagal mencatat presensi.";
      Alert.alert("Presensi gagal", message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Presensi GPS</Text>
      <Text style={styles.note}>Lokasi dibandingkan dengan geofence lembaga di server.</Text>
      <TextInput
        style={styles.input}
        placeholder="ID Orang (UUID)"
        value={personId}
        onChangeText={setPersonId}
      />
      <TextInput
        style={styles.input}
        placeholder="GTK atau STUDENT"
        value={personType}
        onChangeText={setPersonType}
      />
      <TouchableOpacity style={styles.button} onPress={() => void checkIn()} disabled={busy}>
        <Text style={styles.buttonText}>Catat Kehadiran</Text>
      </TouchableOpacity>
    </ScrollView>
  );
}
