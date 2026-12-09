import { useEffect } from "react";
import { Stack } from "expo-router";
import { StatusBar } from "expo-status-bar";
import { registerPushToken } from "../lib/push";

export default function RootLayout() {
  useEffect(() => {
    void registerPushToken();
  }, []);

  return (
    <>
      <StatusBar style="dark" />
      <Stack
        screenOptions={{
          headerStyle: { backgroundColor: "#ffffff" },
          headerTintColor: "#0f172a",
          contentStyle: { backgroundColor: "#f8fafc" },
        }}
      />
    </>
  );
}
