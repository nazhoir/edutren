import { useEffect, useState } from "react";
import { Stack } from "expo-router";
import { StatusBar } from "expo-status-bar";
import { subscribeTheme } from "../lib/bootstrap";
import { registerPushToken } from "../lib/push";

type Theme = {
  primary_color: string;
  background_color: string;
  surface_color: string;
  text_color: string;
};

export default function RootLayout() {
  const [theme, setTheme] = useState<Theme | null>(null);

  useEffect(() => {
    void registerPushToken();
    return subscribeTheme(setTheme);
  }, []);

  return (
    <>
      <StatusBar style="dark" />
      <Stack
        screenOptions={{
          headerStyle: { backgroundColor: theme?.surface_color ?? "#ffffff" },
          headerTintColor: theme?.text_color ?? "#0f172a",
          contentStyle: { backgroundColor: theme?.background_color ?? "#f8fafc" },
        }}
      />
    </>
  );
}
