import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import App from "./App.tsx";
import { initWasm } from "./glue.ts";

// Initialize WASM before rendering so the app is ready on first interaction.
async function bootstrap(): Promise<void> {
  const rootEl = document.getElementById("root")!;
  try {
    await initWasm();
  } catch (err) {
    console.error("[boot] WASM initialization failed:", err);
    const wrap = document.createElement("div");
    wrap.style.cssText =
      "min-height:100svh;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:12px;padding:24px;text-align:center;font-family:system-ui,-apple-system,sans-serif;";
    const heading = document.createElement("h1");
    heading.textContent = "Failed to start Taskman";
    heading.style.cssText = "margin:0;font-size:20px;";
    const detail = document.createElement("p");
    detail.textContent =
      err instanceof Error ? err.message : "Could not load WebAssembly core.";
    detail.style.cssText =
      "margin:0;max-width:480px;opacity:0.8;font-size:14px;";
    const retry = document.createElement("button");
    retry.type = "button";
    retry.textContent = "Reload";
    retry.style.cssText = "padding:8px 16px;font-size:14px;cursor:pointer;";
    retry.addEventListener("click", () => globalThis.location.reload());
    wrap.append(heading, detail, retry);
    rootEl.replaceChildren(wrap);
    return;
  }

  // Register the service worker (PWA shell caching + offline support).
  // updateViaCache: "none" so the browser always revalidates sw.js itself -
  // otherwise an HTTP-cached sw.js could pin the app to an old build.
  if ("serviceWorker" in navigator) {
    navigator.serviceWorker
      .register("./sw.js", {
        scope: "./",
        updateViaCache: "none",
      })
      .catch((err) =>
        console.warn("[pwa] service worker registration failed:", err),
      );
  }

  createRoot(rootEl).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

void bootstrap();
