import { useEffect, useState, type FormEvent } from 'react';
import type { RommConfigInput } from '@/lib/romm';
import type { RommState } from '@/features/romm/useRomm';

export interface RommPanelProps {
  open: boolean;
  onClose: () => void;
  romm: RommState & {
    saveConfig: (input: RommConfigInput) => Promise<boolean>;
    testConnection: (serverUrl: string, token?: string) => Promise<unknown>;
    syncLibrary: () => Promise<boolean>;
    disconnect: () => Promise<boolean>;
  };
}

const ERROR_LABELS: Record<string, string> = {
  offline: 'Offline',
  auth: 'Sign-in failed',
  scope: 'Missing permission',
  config: 'Check the connection',
  secret: 'Keychain',
  server: 'RomM error',
};

function formatSyncTime(iso: string | null): string {
  if (!iso) return 'Never synced';
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return 'Previously synced';
  return `Last synced ${date.toLocaleString()}`;
}

export function RommPanel({ open, onClose, romm }: RommPanelProps) {
  const [serverUrl, setServerUrl] = useState('');
  const [token, setToken] = useState('');

  useEffect(() => {
    if (romm.status?.serverUrl) setServerUrl(romm.status.serverUrl);
  }, [romm.status?.serverUrl]);

  if (!open) return null;

  const configured = Boolean(romm.status?.configured);
  const busy = romm.busy;
  const disabled = busy || !romm.available;
  const gameCount = romm.library?.games.length ?? 0;
  const platformCount = romm.library?.platforms.length ?? 0;

  async function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const saved = await romm.saveConfig({
      serverUrl: serverUrl.trim(),
      token: token.trim() || undefined,
    });
    if (saved) setToken('');
  }

  async function handleTest() {
    await romm.testConnection(serverUrl.trim(), token.trim() || undefined);
  }

  async function handleDisconnect() {
    const done = await romm.disconnect();
    if (done) {
      setToken('');
      setServerUrl('');
    }
  }

  return (
    <>
      <button
        type="button"
        aria-label="Close RomM panel"
        onClick={onClose}
        className="fixed inset-0 z-20 cursor-default bg-ink-900/20"
      />
      <aside
        role="dialog"
        aria-modal="true"
        aria-label="RomM remote library"
        className="fixed inset-y-0 right-0 z-30 flex w-full max-w-md flex-col overflow-y-auto border-l border-ink-300/40 bg-surface-0 px-6 py-6"
        style={{ boxShadow: '0 12px 32px rgba(var(--shadow-warm) / 0.28)' }}
      >
        <header className="flex items-start justify-between gap-4 border-b border-ink-300/30 pb-4">
          <div>
            <p className="type-badge text-brass">Remote library</p>
            <h2 className="type-display mt-1 text-3xl">RomM</h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="type-badge border border-ink-300/50 px-3 py-1.5 uppercase text-ink-500 hover:border-brass hover:text-ink-900"
          >
            Close
          </button>
        </header>

        <p className="mt-4 text-sm text-ink-700">
          Connect to your own RomM server to show its platforms, titles, metadata and cover art
          beside your local collection. Vitrine only reads the catalogue; it never downloads ROMs
          or firmware.
        </p>

        {!romm.available && (
          <p className="mt-4 border border-ink-300/40 bg-surface-1 px-3 py-2 text-sm text-ink-700">
            RomM settings are available in the Vitrine desktop app.
          </p>
        )}

        <div className="mt-4 border border-ink-300/40 bg-surface-1 px-4 py-3">
          <p className="type-badge text-ink-500">Status</p>
          <p className="mt-1 text-sm text-ink-900">
            {romm.loading
              ? 'Checking RomM connection…'
              : configured
                ? `Connected to ${romm.status?.serverUrl ?? ''}`
                : 'Not connected'}
          </p>
          <p className="type-data mt-1 text-xs text-ink-500">
            {formatSyncTime(romm.status?.cachedAt ?? null)}
            {gameCount > 0 ? ` · ${gameCount} titles` : ''}
            {platformCount > 0 ? ` · ${platformCount} platforms` : ''}
          </p>
          {romm.stale && (
            <p className="mt-2 border border-brass/50 px-2 py-1 text-xs text-ink-700">
              Showing the last synced library. It could not be refreshed, so it may be out of date
              or offline.
            </p>
          )}
          {romm.library?.truncated && (
            <p className="mt-2 text-xs text-ink-500">
              This library is very large; the snapshot stops after {gameCount} titles.
            </p>
          )}
        </div>

        {romm.error && (
          <div
            role="alert"
            className="mt-4 border border-signal/60 bg-surface-1 px-4 py-3 text-sm text-ink-900"
          >
            <p className="type-badge text-signal">
              {ERROR_LABELS[romm.error.kind] ?? 'RomM error'}
            </p>
            <p className="mt-1">{romm.error.message}</p>
          </div>
        )}

        {romm.notice && !romm.error && (
          <div
            role="status"
            className="mt-4 border border-ink-300/40 bg-surface-1 px-4 py-3 text-sm text-ink-700"
          >
            {romm.notice}
          </div>
        )}

        <form onSubmit={handleSave} className="mt-6 flex flex-col gap-4">
          <label className="flex flex-col gap-1.5">
            <span className="type-badge text-ink-500">Server URL</span>
            <input
              type="url"
              inputMode="url"
              autoComplete="off"
              spellCheck={false}
              placeholder="https://romm.example.com"
              value={serverUrl}
              onChange={(event) => setServerUrl(event.target.value)}
              disabled={disabled}
              className="type-data w-full border border-ink-300/60 bg-surface-1 px-3 py-2 text-sm text-ink-900 placeholder:text-ink-500 focus:border-brass"
            />
          </label>

          <label className="flex flex-col gap-1.5">
            <span className="type-badge text-ink-500">Client API token</span>
            <input
              type="password"
              autoComplete="off"
              spellCheck={false}
              placeholder={
                romm.status?.hasToken
                  ? 'Stored in the OS keychain — leave blank to keep'
                  : 'rmm_… from RomM → Client API Tokens'
              }
              value={token}
              onChange={(event) => setToken(event.target.value)}
              disabled={disabled}
              className="type-data w-full border border-ink-300/60 bg-surface-1 px-3 py-2 text-sm text-ink-900 placeholder:text-ink-500 focus:border-brass"
            />
            <span className="text-xs text-ink-500">
              Create a token in RomM with <span className="type-data">roms.read</span>,{' '}
              <span className="type-data">platforms.read</span> and{' '}
              <span className="type-data">assets.read</span>. It is stored in your operating
              system&apos;s keychain, never in the library database.
            </span>
          </label>

          <div className="flex flex-wrap gap-2">
            <button
              type="submit"
              disabled={disabled || !serverUrl.trim()}
              className="type-badge border border-brass bg-brass px-3 py-2 uppercase text-on-accent hover:bg-brass-dim disabled:cursor-not-allowed disabled:opacity-50"
            >
              Save &amp; sync
            </button>
            <button
              type="button"
              onClick={() => void handleTest()}
              disabled={disabled || !serverUrl.trim()}
              className="type-badge border border-ink-300/60 px-3 py-2 uppercase text-ink-700 hover:border-brass hover:text-ink-900 disabled:cursor-not-allowed disabled:opacity-50"
            >
              Test connection
            </button>
            <button
              type="button"
              onClick={() => void romm.syncLibrary()}
              disabled={disabled || !configured}
              className="type-badge border border-ink-300/60 px-3 py-2 uppercase text-ink-700 hover:border-brass hover:text-ink-900 disabled:cursor-not-allowed disabled:opacity-50"
            >
              {busy ? 'Working…' : 'Sync now'}
            </button>
            <button
              type="button"
              onClick={() => void handleDisconnect()}
              disabled={disabled || (!configured && !romm.status?.hasToken)}
              className="type-badge border border-transparent px-3 py-2 uppercase text-ink-500 hover:border-signal hover:text-signal disabled:cursor-not-allowed disabled:opacity-50"
            >
              Disconnect
            </button>
          </div>
        </form>
      </aside>
    </>
  );
}
