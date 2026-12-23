/**
 * Pure, React-free helpers for `useAutoSave` so `node --test` can verify
 * status derivation and environment diagnosis without React/node_modules.
 */

export type SaveStatus =
  "idle" | "saving" | "error" | "disabled" | "unsupported";

export type AutoSaveBlockReason =
  "ok" | "insecure-context" | "flags-or-version" | "browser-unsupported";

export interface AutoSaveDiagnosis {
  /** True when the File System Access API is usable right here. */
  supported: boolean;
  reason: AutoSaveBlockReason;
  /** Fix-it text for the failing reason ("" when ok). */
  remediation: string;
}

/**
 * Map environment facts to a blocked-cause + remediation. Pure - unit
 * tested. Picker presence implies a usable context (browsers only expose
 * the pickers in secure contexts), so it is checked first.
 */
export function deriveAutoSaveDiagnosis(
  isSecureContext: boolean,
  hasSavePicker: boolean,
  hasOpenPicker: boolean,
  isChromiumLike: boolean,
): AutoSaveDiagnosis {
  if (hasSavePicker || hasOpenPicker) {
    return { supported: true, reason: "ok", remediation: "" };
  }
  if (!isSecureContext) {
    return {
      supported: false,
      reason: "insecure-context",
      remediation:
        "Auto-save needs a secure context - open the app at http://localhost:<port> " +
        "(loopback hosts such as localhost and 127.0.0.1 count as secure; LAN-IP hosts do not) or serve over https.",
    };
  }
  if (isChromiumLike) {
    return {
      supported: false,
      reason: "flags-or-version",
      remediation:
        "This Chromium build does not expose the File System Access API - check " +
        "chrome://flags/#file-system-access-api (Edge: edge://flags) or update the browser.",
    };
  }
  return {
    supported: false,
    reason: "browser-unsupported",
    remediation:
      "This browser has no File System Access API (e.g. Firefox/Safari) - " +
      "Save As falls back to a download; auto-save to a tracked file is unavailable.",
  };
}

/**
 * Derive the base status from state. Used as the default when no async
 * operation ("saving") or error is in progress.
 */
export function deriveBaseStatus(
  supported: boolean,
  autoSaveEnabled: boolean,
  hasHandle: boolean,
): SaveStatus {
  if (!supported) return "unsupported";
  if (!autoSaveEnabled) return "disabled";
  if (!hasHandle) return "disabled";
  return "idle";
}
