/** React entry point for the EUTERPE desktop UI. */

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import App from "./App";
import { isTauriRuntime } from "./lib/api";
import { I18nProvider } from "./lib/i18n";
import "./styles.css";

const container = document.getElementById("root");
if (!container) {
  throw new Error("EUTERPE: #root container is missing from index.html");
}

/**
 * Shown when the page is opened outside the Tauri webview (e.g. the dev server
 * visited in a browser). Without the Tauri bridge no command works, so a clear
 * message is shown instead of a silently broken UI.
 */
function OutsideShell() {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-3 bg-surface p-8 text-center">
      <div className="text-lg font-semibold tracking-wide text-content">EUTERPE</div>
      <p className="max-w-md text-sm text-content-secondary">
        This interface runs only inside the EUTERPE desktop shell. Start it with{" "}
        <code className="rounded bg-surface-overlay px-1.5 py-0.5 font-mono text-accent">
          npm run desktop:dev
        </code>{" "}
        instead of opening the dev server in a browser.
      </p>
      <p className="max-w-md text-xs text-content-muted">
        Diese Oberfläche läuft nur in der EUTERPE Desktop-Shell. Starte sie mit{" "}
        <code className="rounded bg-surface-overlay px-1.5 py-0.5 font-mono text-accent">
          npm run desktop:dev
        </code>{" "}
        und öffne nicht die Dev-Server-URL im Browser.
      </p>
    </div>
  );
}

createRoot(container).render(
  <StrictMode>
    <I18nProvider>{isTauriRuntime() ? <App /> : <OutsideShell />}</I18nProvider>
  </StrictMode>,
);
