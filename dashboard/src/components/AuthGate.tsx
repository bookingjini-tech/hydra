'use client';

import { useState, useEffect, type ReactNode } from 'react';
import { getAdminKey, setAdminKey, isAuthenticated } from '@/lib/auth';
import { api } from '@/lib/api';
import { Key, AlertCircle, Loader2 } from 'lucide-react';

interface AuthGateProps {
  children: ReactNode;
}

export function AuthGate({ children }: AuthGateProps) {
  const [isAuthed, setIsAuthed] = useState<boolean | null>(null);
  const [key, setKey] = useState('');
  const [error, setError] = useState('');
  const [isLoading, setIsLoading] = useState(false);

  useEffect(() => {
    // Check if we have a stored key
    const storedKey = getAdminKey();
    if (storedKey) {
      // Validate the stored key
      api.validateKey(storedKey).then(valid => {
        setIsAuthed(valid);
        if (!valid) {
          setError('Stored key is no longer valid');
        }
      });
    } else {
      setIsAuthed(false);
    }
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setIsLoading(true);

    try {
      const valid = await api.validateKey(key);
      if (valid) {
        setAdminKey(key);
        setIsAuthed(true);
      } else {
        setError('Invalid admin key');
      }
    } catch {
      setError('Failed to validate key. Is the server running?');
    } finally {
      setIsLoading(false);
    }
  };

  // Still checking auth status
  if (isAuthed === null) {
    return (
      <div className="min-h-screen flex items-center justify-center bg-[var(--bg-canvas)]">
        <Loader2 className="w-8 h-8 animate-spin text-[var(--accent-primary)]" />
      </div>
    );
  }

  // Not authenticated - show login
  if (!isAuthed) {
    return (
      <div className="min-h-screen flex items-center justify-center bg-[var(--bg-canvas)] p-4">
        <div className="w-full max-w-md">
          <div className="text-center mb-8">
            <div className="text-5xl mb-4">🐉</div>
            <h1 className="text-2xl font-semibold mb-2">Hydra Dashboard</h1>
            <p className="text-[var(--text-secondary)]">Enter your admin key to continue</p>
          </div>

          <form onSubmit={handleSubmit} className="bg-[var(--bg-primary)] border border-[var(--border-weak)] rounded-lg p-6">
            <div className="mb-4">
              <label className="block text-sm text-[var(--text-secondary)] mb-2">
                Admin Key
              </label>
              <div className="relative">
                <Key size={16} className="absolute left-3 top-1/2 -translate-y-1/2 text-[var(--text-secondary)]" />
                <input
                  type="password"
                  value={key}
                  onChange={e => setKey(e.target.value)}
                  placeholder="Enter your admin key"
                  className="w-full pl-10 pr-4 py-3 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded text-sm focus:outline-none focus:border-[var(--accent-primary)] transition-colors"
                  autoFocus
                />
              </div>
            </div>

            {error && (
              <div className="mb-4 p-3 bg-[var(--accent-error)]/10 border border-[var(--accent-error)]/30 rounded flex items-center gap-2 text-sm text-[var(--accent-error)]">
                <AlertCircle size={16} />
                {error}
              </div>
            )}

            <button
              type="submit"
              disabled={!key || isLoading}
              className="w-full py-3 bg-[var(--accent-primary)] text-white rounded font-medium hover:opacity-90 transition-opacity disabled:opacity-50 disabled:cursor-not-allowed flex items-center justify-center gap-2"
            >
              {isLoading ? (
                <>
                  <Loader2 size={16} className="animate-spin" />
                  Validating...
                </>
              ) : (
                'Connect'
              )}
            </button>
          </form>

          <p className="text-center text-xs text-[var(--text-secondary)] mt-4">
            The admin key is set in your Hydra server configuration
          </p>
        </div>
      </div>
    );
  }

  // Authenticated - render children
  return <>{children}</>;
}
