import { type FormEvent, type ReactNode, useEffect, useId, useState } from "react";
import type { Strings } from "./i18n/en";
import { Rich } from "./i18n/rich";
import { LANGUAGE_NAMES, useStrings } from "./language";
import { type ListenerStatus, useListeners } from "./listeners";
import { stopListening } from "./live";
import {
  getSettings,
  type LanguageSetting,
  type LaunchAtLogin,
  launchAtLogin,
  onWindowFocused,
  type Settings,
  setLaunchAtLogin,
  setSettings,
} from "./settings";

/** The Settings window. Each change is saved and applied at once. */
export function SettingsWindow() {
  const [settings, setSaved] = useState<Settings | null>(null);
  const [atLogin, setAtLogin] = useState<LaunchAtLogin | null>(null);
  const [error, setError] = useState<string | null>(null);
  const listeners = useListeners();
  const t = useStrings();

  useEffect(() => {
    let active = true;
    const fail = (reason: unknown) => active && setError(String(reason));
    getSettings().then((saved) => active && setSaved(saved), fail);
    const refreshAtLogin = () =>
      launchAtLogin().then((state) => active && setAtLogin(state), fail);
    refreshAtLogin();
    // The window lives on, hidden, between uses; meanwhile the user may
    // change launch at login in the system settings.
    const listening = onWindowFocused(refreshAtLogin);
    return () => {
      active = false;
      stopListening(listening);
    };
  }, []);

  const save = (next: Settings) => {
    setError(null);
    setSettings(next).then(
      () => setSaved(next),
      (reason: unknown) => setError(String(reason)),
    );
  };
  const saveAtLogin = (enabled: boolean) => {
    setError(null);
    // Read back from the OS: macOS may wait for the user to allow it.
    setLaunchAtLogin(enabled)
      .then(launchAtLogin)
      .then(setAtLogin, (reason: unknown) => setError(String(reason)));
  };

  return (
    <div className="flex h-screen flex-col gap-5 overflow-y-auto bg-white p-5 text-sm text-neutral-900 dark:bg-neutral-900 dark:text-neutral-100">
      {settings !== null && (
        <>
          <LanguageField
            value={settings.language}
            onChange={(language) => save({ ...settings, language })}
          />
          <NumberField
            // A new saved value resets the field to it.
            key={`smtp-port-${settings.smtpPort}`}
            label={t.settings.smtpPort.label}
            saved={settings.smtpPort}
            max={65535}
            error={portInUse(listeners?.smtp, t)}
            onApply={(smtpPort) => save({ ...settings, smtpPort })}
          >
            <Rich text={t.settings.smtpPort.description("127.0.0.1")} />
          </NumberField>
          <NumberField
            key={`mcp-port-${settings.mcpPort}`}
            label={t.settings.mcpPort.label}
            saved={settings.mcpPort}
            max={65535}
            error={portInUse(listeners?.mcp, t)}
            onApply={(mcpPort) => save({ ...settings, mcpPort })}
          >
            <Rich text={t.settings.mcpPort.description(`http://127.0.0.1:${settings.mcpPort}/mcp`)} />
          </NumberField>
          <NumberField
            key={`retention-limit-${settings.retentionLimit}`}
            label={t.settings.retentionLimit.label}
            unit={t.settings.retentionLimit.unit}
            saved={settings.retentionLimit}
            onApply={(retentionLimit) => save({ ...settings, retentionLimit })}
          >
            {t.settings.retentionLimit.description}
          </NumberField>
          <Toggle
            label={t.settings.mcpMarksRead.label}
            checked={settings.mcpMarksRead}
            onChange={(mcpMarksRead) => save({ ...settings, mcpMarksRead })}
          >
            {t.settings.mcpMarksRead.description}
          </Toggle>
          <Toggle
            label={t.settings.notifyCodes.label}
            checked={settings.notifyCodes}
            onChange={(notifyCodes) => save({ ...settings, notifyCodes })}
          >
            {t.settings.notifyCodes.description}
          </Toggle>
          <Toggle
            label={t.settings.copyCodes.label}
            checked={settings.copyCodes}
            onChange={(copyCodes) => save({ ...settings, copyCodes })}
          >
            {t.settings.copyCodes.description}
          </Toggle>
          <Toggle
            label={t.settings.checkForUpdates.label}
            checked={settings.checkForUpdates}
            onChange={(checkForUpdates) => save({ ...settings, checkForUpdates })}
          >
            {t.settings.checkForUpdates.description}
          </Toggle>
        </>
      )}
      <Toggle
        label={t.settings.launchAtLogin.label}
        checked={atLogin === "on"}
        disabled={atLogin === null}
        error={atLogin === "needsApproval" ? t.settings.launchAtLogin.needsApproval : null}
        onChange={saveAtLogin}
      >
        {t.settings.launchAtLogin.description}
      </Toggle>
      {error !== null && (
        <p role="alert" className="text-xs text-red-600 dark:text-red-400">
          {error}
        </p>
      )}
    </div>
  );
}

/** What the Settings window says under a port another program holds; null if it listens. */
function portInUse(status: ListenerStatus | undefined, t: Strings): string | null {
  return status?.state === "portInUse" ? t.settings.portInUse(status.port) : null;
}

/** System, then each language Sendbox speaks by its own name; applied as soon as chosen. */
function LanguageField({
  value,
  onChange,
}: {
  value: LanguageSetting;
  onChange: (value: LanguageSetting) => void;
}) {
  const t = useStrings();
  const id = useId();

  return (
    <div>
      <label htmlFor={id} className="font-medium">
        {t.settings.language.label}
      </label>
      <select
        id={id}
        value={value}
        onChange={(event) => onChange(event.target.value as LanguageSetting)}
        className="mt-1.5 block rounded-md border border-neutral-300 bg-white px-2 py-1 dark:border-neutral-700 dark:bg-neutral-800"
      >
        <option value="system">{t.settings.language.system}</option>
        {LANGUAGE_NAMES.map(({ lang, name }) => (
          // Its own name, read out in its own language.
          <option key={lang} value={lang} lang={lang}>
            {name}
          </option>
        ))}
      </select>
      <p className="mt-1.5 text-xs text-neutral-500">{t.settings.language.description}</p>
    </div>
  );
}

/**
 * A whole number of at least 1, applied only on Apply or Enter: a value applied while typing
 * ("1" on the way to "100") would prune the Inbox or move a listener.
 */
function NumberField({
  label,
  unit,
  saved,
  max,
  error = null,
  onApply,
  children,
}: {
  label: string;
  /** The unit after the field, for the number in it. */
  unit?: (value: number) => string;
  saved: number;
  max?: number;
  error?: string | null;
  onApply: (value: number) => void;
  children: ReactNode;
}) {
  const [draft, setDraft] = useState(String(saved));
  const id = useId();
  const t = useStrings();
  const apply = (event: FormEvent) => {
    event.preventDefault();
    onApply(Number(draft));
  };

  return (
    <form onSubmit={apply}>
      <label htmlFor={id} className="font-medium">
        {label}
      </label>
      <div className="mt-1.5 flex items-center gap-2">
        <input
          id={id}
          type="number"
          required
          min={1}
          max={max}
          step={1}
          value={draft}
          aria-invalid={error !== null}
          onChange={(event) => setDraft(event.target.value)}
          className="w-24 rounded-md border border-neutral-300 bg-white px-2 py-1 tabular-nums aria-[invalid=true]:border-red-500 dark:border-neutral-700 dark:bg-neutral-800"
        />
        {unit !== undefined && <span>{unit(Number(draft))}</span>}
        <button
          type="submit"
          // With an error, applying the same value tries it again.
          disabled={draft === String(saved) && error === null}
          className="ml-auto rounded-md border border-neutral-300 px-3 py-1 font-medium enabled:hover:bg-neutral-100 disabled:opacity-40 dark:border-neutral-700 dark:enabled:hover:bg-neutral-800"
        >
          {t.settings.apply}
        </button>
      </div>
      {error !== null && (
        <p role="alert" className="mt-1.5 text-xs text-red-600 dark:text-red-400">
          {error}
        </p>
      )}
      <p className="mt-1.5 text-xs text-neutral-500">{children}</p>
    </form>
  );
}

function Toggle({
  label,
  checked,
  disabled = false,
  error = null,
  onChange,
  children,
}: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  error?: string | null;
  onChange: (checked: boolean) => void;
  children: ReactNode;
}) {
  const id = useId();

  return (
    <div className="flex items-start gap-3">
      <input
        id={id}
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
        className="mt-0.5 size-4 shrink-0"
      />
      <div>
        <label htmlFor={id} className="font-medium">
          {label}
        </label>
        {error !== null && (
          <p role="alert" className="text-xs text-red-600 dark:text-red-400">
            {error}
          </p>
        )}
        <p className="text-xs text-neutral-500">{children}</p>
      </div>
    </div>
  );
}
