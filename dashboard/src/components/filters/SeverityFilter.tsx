'use client';

import { AlertCircle, ChevronDown } from 'lucide-react';
import { useState } from 'react';

const severities = [
  { value: '', label: 'All levels' },
  { value: 'trace', label: 'Trace', color: 'var(--text-secondary)' },
  { value: 'debug', label: 'Debug', color: 'var(--accent-info)' },
  { value: 'info', label: 'Info', color: 'var(--accent-success)' },
  { value: 'warn', label: 'Warn', color: 'var(--accent-warning)' },
  { value: 'error', label: 'Error', color: 'var(--accent-error)' },
  { value: 'fatal', label: 'Fatal', color: '#ff4444' },
];

interface SeverityFilterProps {
  value: string;
  onChange: (value: string) => void;
}

export function SeverityFilter({ value, onChange }: SeverityFilterProps) {
  const [isOpen, setIsOpen] = useState(false);
  const selected = severities.find(s => s.value === value) || severities[0];

  return (
    <div className="relative">
      <button
        onClick={() => setIsOpen(!isOpen)}
        className="flex items-center gap-2 px-3 py-2 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded text-sm hover:border-[var(--border-medium)] transition-colors min-w-[120px]"
      >
        <AlertCircle size={14} style={{ color: selected.color }} />
        <span className="flex-1 text-left">{selected.label}</span>
        <ChevronDown size={14} />
      </button>
      {isOpen && (
        <>
          <div className="fixed inset-0 z-10" onClick={() => setIsOpen(false)} />
          <div className="absolute top-full mt-1 left-0 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded shadow-lg z-20 min-w-[140px]">
            {severities.map(sev => (
              <button
                key={sev.value}
                onClick={() => {
                  onChange(sev.value);
                  setIsOpen(false);
                }}
                className={`w-full px-3 py-2 text-left text-sm hover:bg-[var(--bg-hover)] transition-colors flex items-center gap-2 ${
                  value === sev.value ? 'text-[var(--accent-primary)]' : ''
                }`}
              >
                {sev.color && <span className="w-2 h-2 rounded-full" style={{ background: sev.color }} />}
                {sev.label}
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

export function getSeverityColor(severity: string): string {
  const sev = severities.find(s => s.value === severity);
  return sev?.color || 'var(--text-secondary)';
}
