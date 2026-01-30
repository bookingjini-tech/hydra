'use client';

import { Header } from '@/components/Header';
import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';
import { format, formatDistanceToNow } from 'date-fns';
import Link from 'next/link';
import { Activity, FileText, AlertTriangle } from 'lucide-react';

export default function ServicesPage() {
  const { data: services = [], isLoading } = useQuery({
    queryKey: ['services'],
    queryFn: api.getServices,
  });

  return (
    <>
      <Header title="Services" subtitle={`${services.length} services discovered`} />
      <div className="flex-1 overflow-auto p-6">
        {isLoading ? (
          <div className="flex items-center justify-center h-32 text-[var(--text-secondary)]">Loading...</div>
        ) : services.length === 0 ? (
          <div className="flex flex-col items-center justify-center h-64 text-[var(--text-secondary)]">
            <p className="text-lg mb-2">No services discovered yet</p>
            <p className="text-sm">Start sending telemetry data to see services here</p>
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            {services.map(service => (
              <div
                key={service.name}
                className="bg-[var(--bg-primary)] border border-[var(--border-weak)] rounded-lg p-4 hover:border-[var(--border-medium)] transition-colors"
              >
                <div className="flex items-center justify-between mb-4">
                  <h3 className="font-medium truncate">{service.name}</h3>
                  <span className="text-xs text-[var(--text-secondary)]">
                    {formatDistanceToNow(new Date(service.last_seen), { addSuffix: true })}
                  </span>
                </div>
                <div className="grid grid-cols-3 gap-4 mb-4">
                  <div className="text-center">
                    <div className="flex items-center justify-center gap-1 text-[var(--accent-primary)]">
                      <Activity size={14} />
                      <span className="font-semibold">{service.span_count}</span>
                    </div>
                    <p className="text-xs text-[var(--text-secondary)]">Spans</p>
                  </div>
                  <div className="text-center">
                    <div className="flex items-center justify-center gap-1 text-[var(--accent-success)]">
                      <FileText size={14} />
                      <span className="font-semibold">{service.log_count}</span>
                    </div>
                    <p className="text-xs text-[var(--text-secondary)]">Logs</p>
                  </div>
                  <div className="text-center">
                    <div className="flex items-center justify-center gap-1 text-[var(--accent-error)]">
                      <AlertTriangle size={14} />
                      <span className="font-semibold">{service.error_count}</span>
                    </div>
                    <p className="text-xs text-[var(--text-secondary)]">Errors</p>
                  </div>
                </div>
                <div className="flex gap-2">
                  <Link
                    href={`/traces?service=${service.name}`}
                    className="flex-1 text-center py-2 text-sm bg-[var(--bg-secondary)] rounded hover:bg-[var(--bg-hover)] transition-colors"
                  >
                    View Traces
                  </Link>
                  <Link
                    href={`/logs?service=${service.name}`}
                    className="flex-1 text-center py-2 text-sm bg-[var(--bg-secondary)] rounded hover:bg-[var(--bg-hover)] transition-colors"
                  >
                    View Logs
                  </Link>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </>
  );
}
