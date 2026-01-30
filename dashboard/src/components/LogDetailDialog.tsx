'use client';

import { X, ExternalLink, Copy, Check } from 'lucide-react';
import { format } from 'date-fns';
import { getSeverityColor } from './filters';
import type { LogRecord } from '@/lib/api';
import Link from 'next/link';
import { useState } from 'react';

interface LogDetailDialogProps {
  log: LogRecord;
  onClose: () => void;
}

export function LogDetailDialog({ log, onClose }: LogDetailDialogProps) {
  const [copied, setCopied] = useState<string | null>(null);

  const copyToClipboard = (text: string, key: string) => {
    navigator.clipboard.writeText(text);
    setCopied(key);
    setTimeout(() => setCopied(null), 2000);
  };

  return (
    <>
      <div className="fixed inset-0 bg-black/50 z-40" onClick={onClose} />
      <div className="fixed inset-4 md:inset-auto md:top-1/2 md:left-1/2 md:-translate-x-1/2 md:-translate-y-1/2 md:w-[600px] md:max-h-[80vh] bg-[var(--bg-primary)] border border-[var(--border-weak)] rounded-lg shadow-xl z-50 flex flex-col">
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-[var(--border-weak)]">
          <div className="flex items-center gap-3">
            <span
              className="px-2 py-1 rounded text-xs font-medium"
              style={{ background: `${getSeverityColor(log.severity)}20`, color: getSeverityColor(log.severity) }}
            >
              {log.severity.toUpperCase()}
            </span>
            <span className="text-sm text-[var(--text-secondary)]">Log Details</span>
          </div>
          <button
            onClick={onClose}
            className="p-1 hover:bg-[var(--bg-hover)] rounded transition-colors"
          >
            <X size={18} />
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 overflow-auto p-4 space-y-4">
          {/* Message */}
          <div>
            <label className="block text-xs text-[var(--text-secondary)] mb-1">Message</label>
            <div className="p-3 bg-[var(--bg-secondary)] rounded font-mono text-sm break-all">
              {log.body}
            </div>
          </div>

          {/* Metadata */}
          <div className="grid grid-cols-2 gap-4">
            <div>
              <label className="block text-xs text-[var(--text-secondary)] mb-1">Timestamp</label>
              <div className="p-2 bg-[var(--bg-secondary)] rounded text-sm">
                {format(new Date(log.timestamp), 'yyyy-MM-dd HH:mm:ss.SSS')}
              </div>
            </div>
            <div>
              <label className="block text-xs text-[var(--text-secondary)] mb-1">Service</label>
              <div className="p-2 bg-[var(--bg-secondary)] rounded text-sm">
                {log.service_name}
              </div>
            </div>
          </div>

          {/* Trace/Span IDs */}
          {(log.trace_id || log.span_id) && (
            <div className="grid grid-cols-2 gap-4">
              {log.trace_id && (
                <div>
                  <label className="block text-xs text-[var(--text-secondary)] mb-1">Trace ID</label>
                  <div className="p-2 bg-[var(--bg-secondary)] rounded text-sm font-mono flex items-center justify-between gap-2">
                    <span className="truncate">{log.trace_id}</span>
                    <div className="flex items-center gap-1 shrink-0">
                      <button
                        onClick={() => copyToClipboard(log.trace_id!, 'trace')}
                        className="p-1 hover:bg-[var(--bg-hover)] rounded"
                        title="Copy"
                      >
                        {copied === 'trace' ? <Check size={14} className="text-[var(--accent-success)]" /> : <Copy size={14} />}
                      </button>
                      <Link
                        href={`/traces/${log.trace_id}`}
                        className="p-1 hover:bg-[var(--bg-hover)] rounded text-[var(--accent-primary)]"
                        title="View trace"
                      >
                        <ExternalLink size={14} />
                      </Link>
                    </div>
                  </div>
                </div>
              )}
              {log.span_id && (
                <div>
                  <label className="block text-xs text-[var(--text-secondary)] mb-1">Span ID</label>
                  <div className="p-2 bg-[var(--bg-secondary)] rounded text-sm font-mono flex items-center justify-between gap-2">
                    <span className="truncate">{log.span_id}</span>
                    <button
                      onClick={() => copyToClipboard(log.span_id!, 'span')}
                      className="p-1 hover:bg-[var(--bg-hover)] rounded shrink-0"
                      title="Copy"
                    >
                      {copied === 'span' ? <Check size={14} className="text-[var(--accent-success)]" /> : <Copy size={14} />}
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}

          {/* Attributes */}
          {Object.keys(log.attributes).length > 0 && (
            <div>
              <label className="block text-xs text-[var(--text-secondary)] mb-1">Attributes</label>
              <div className="bg-[var(--bg-secondary)] rounded overflow-hidden">
                {Object.entries(log.attributes).map(([key, value]) => (
                  <div key={key} className="flex border-b border-[var(--border-weak)] last:border-0">
                    <div className="w-1/3 px-3 py-2 text-xs text-[var(--text-secondary)] bg-[var(--bg-canvas)] font-mono">
                      {key}
                    </div>
                    <div className="flex-1 px-3 py-2 text-sm font-mono break-all">
                      {value}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="p-4 border-t border-[var(--border-weak)] flex justify-end gap-2">
          <button
            onClick={() => copyToClipboard(JSON.stringify(log, null, 2), 'json')}
            className="px-3 py-2 text-sm border border-[var(--border-weak)] rounded hover:bg-[var(--bg-hover)] flex items-center gap-2"
          >
            {copied === 'json' ? <Check size={14} className="text-[var(--accent-success)]" /> : <Copy size={14} />}
            Copy JSON
          </button>
          <button
            onClick={onClose}
            className="px-4 py-2 text-sm bg-[var(--accent-primary)] text-white rounded hover:opacity-90"
          >
            Close
          </button>
        </div>
      </div>
    </>
  );
}
