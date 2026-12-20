import React, { useEffect, useLayoutEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import { FluentProvider, webDarkTheme, webLightTheme } from "@fluentui/react-components";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { App, type Prefs } from "./App";
import { resolveTheme } from "./model/theme";
import { t } from "./i18n";

const system = window.matchMedia("(prefers-color-scheme: dark)");

function Desktop() {
  const [prefs, setPrefs] = useState<Prefs>();
  const [systemDark, setSystemDark] = useState(system.matches);
  const [themeError, setThemeError] = useState("");
  const preference = prefs?.theme ?? "system";
  const theme = resolveTheme(preference, systemDark);

  useEffect(() => {
    const sync = () => setSystemDark(system.matches);
    system.addEventListener("change", sync);
    sync();
    return () => system.removeEventListener("change", sync);
  }, []);

  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    setThemeError("");
    getCurrentWindow().setTheme(preference === "system" ? null : preference)
      .catch(e => { if (active) setThemeError(t("themeFailure") + String(e)); });
    return () => { active = false; };
  }, [preference, theme]);

  return <FluentProvider theme={theme === "dark" ? webDarkTheme : webLightTheme}
    style={{ background: "var(--clear)" }}>
    <App prefs={prefs} setPrefs={setPrefs} themeError={themeError}/>
  </FluentProvider>;
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode><Desktop/></React.StrictMode>,
);
