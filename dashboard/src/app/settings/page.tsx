'use client';

import { Header } from '@/components/Header';
import { useState, useEffect } from 'react';
import { getAdminKey, setAdminKey, clearAdminKey } from '@/lib/auth';
import { api } from '@/lib/api';
import { Key, Check, X } from 'lucide-react';

export default function SettingsPage() {
  const [newKey, setNewKey] = useState('');
  const [hasKey, setHasKey] = useState(false);
  const [message, setMessage] = useState<{ type: 'success' | 'error'; text: string } | null>(null);

  useEffect(() => {
    setHasKey(!!getAdminKey());
  }, []);

  const handleUpdateKey = async () => {
    if (!newKey) return;
    
    const valid = await api.validateKey(newKey);
    if (valid) {
      setAdminKey(newKey);
      setNewKey('');
      setHasKey(true);
      setMessage({ type: 'success', text: 'Admin key updated successfully' });
    } else {
      setMessage({ type: 'error', text: 'Invalid admin key' });
    }
  };

  const handleClearKey = () => {
    clearAdminKey();
    window.location.reload();
  };

  return (
    <>
      <Header title="Settings" />
      <div className="flex-1 overflow-auto p-6">
        <div className="max-w-xl space-y-6">
          <div className="bg-[var(--bg-primary)] border border-[var(--border-weak)] rounded-lg p-6">
            <h2 className="text-lg font-medium mb-4 flex items-center gap-2">
              <Key size={20} />
              Authentication
            </h2>
            
            <div className="space-y-4">
              <div className="flex items-center justify-between p-3 bg-[var(--bg-secondary)] rounded">
                <span className="text-sm">Admin Key Status</span>
                <span className={`flex items-center gap-1 text-sm ${hasKey ? 'text-[var(--accent-success)]' : 'text-[var(--accent-error)]'}`}>
                  {hasKey ? <><Check size={14} /> Connected</> : <><X size={14} /> Not set</>}
                </span>
              </div>

              <div>
                <label className="block text-sm text-[var(--text-secondary)] mb-2">
                  Update Admin Key
                </label>
                <div className="flex gap-2">
                  <input
                    type="password"
                    value={newKey}
                    onChange={e => setNewKey(e.target.value)}
                    placeholder="Enter new admin key"
                    className="flex-1 px-3 py-2 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded text-sm focus:outline-none focus:border-[var(--accent-primary)]"
                  />
                  <button
                    onClick={handleUpdateKey}
                    disabled={!newKey}
                    className="px-4 py-2 bg-[var(--accent-primary)] text-white rounded text-sm hover:opacity-90 disabled:opacity-50"
                  >
                    Update
                  </button>
                </div>
              </div>

              {message && (
                <div className={`p-3 rounded text-sm ${
                  message.type === 'success' 
                    ? 'bg-[var(--accent-success)]/10 text-[var(--accent-success)]' 
                    : 'bg-[var(--accent-error)]/10 text-[var(--accent-error)]'
                }`}>
                  {message.text}
                </div>
              )}

              {hasKey && (
                <button
                  onClick={handleClearKey}
                  className="text-sm text-[var(--accent-error)] hover:underline"
                >
                  Logout and clear stored key
                </button>
              )}
            </div>
          </div>

          <div className="bg-[var(--bg-primary)] border border-[var(--border-weak)] rounded-lg p-6">
            <h2 className="text-lg font-medium mb-4">Connection Info</h2>
            <div className="space-y-2 text-sm">
              <div className="flex items-center justify-between p-3 bg-[var(--bg-secondary)] rounded">
                <span className="text-[var(--text-secondary)]">OTLP gRPC Endpoint</span>
                <code>localhost:4317</code>
              </div>
              <div className="flex items-center justify-between p-3 bg-[var(--bg-secondary)] rounded">
                <span className="text-[var(--text-secondary)]">OTLP HTTP Endpoint</span>
                <code>localhost:4318</code>
              </div>
              <div className="flex items-center justify-between p-3 bg-[var(--bg-secondary)] rounded">
                <span className="text-[var(--text-secondary)]">API Endpoint</span>
                <code>localhost:3000</code>
              </div>
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
