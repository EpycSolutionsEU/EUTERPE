/** React entry point for the EUTERPE desktop UI. */

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import App from "./app/app";

import { isTauriRuntime } from "./lib/api";
// Importing the module initialises i18next before the first render.
import "./lib/i18n";

import TrayPanel from "./features/tray/tray-panel";

import "./styles.css";

const container = document.getElementById("root");
if (!container)
  throw new Error("EUTERPE: #root container is missing from index.html");

/**
 * Whether this webview is the Windows tray mixer popup.
 *
 * The tray window opens the same `index.html` with `?surface=tray` (see
 * `src-tauri/src/tray.rs`), so it renders the compact mixer instead of the
 * full application shell.
 */
function isTraySurface(): boolean {
  return new URLSearchParams(window.location.search).get("surface") === "tray";
}

// The tray popup is a rounded, floating surface over a transparent OS window
// (see `src-tauri/src/tray.rs`), so the document must not paint an opaque
// background; `styles.css` reads this marker to drop it.
if (isTraySurface()) document.documentElement.dataset.surface = "tray";

/**
 * Shown when the page is opened outside the Tauri webview (e.g. the dev server
 * visited in a browser). Without the Tauri bridge no command works, so a clear
 * message is shown instead of a silently broken UI.
 */
const OutsideShell: React.FC = () => {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-3 bg-surface p-8 text-center">
      <div className="text-lg font-semibold tracking-wide text-content">
        EUTERPE
      </div>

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
};

createRoot(container).render(
  <StrictMode>
    {isTraySurface() ? (
      <TrayPanel />
    ) : isTauriRuntime() ? (
      <App />
    ) : (
      <OutsideShell />
    )}
  </StrictMode>,
);
