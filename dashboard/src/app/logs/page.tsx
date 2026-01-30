'use client';

import { Header } from '@/components/Header';
import { TimeRangeFilter, getTimeRange, ServiceFilter, SeverityFilter, SearchFilter, getSeverityColor, type TimeRangeValue } from '@/components/filters';
import { LogDetailDialog } from '@/components/LogDetailDialog';
import { useQuery } from '@tanstack/react-query';
import { api, type LogRecord } from '@/lib/api';
import { useState } from 'react';
import { format } from 'date-fns';
import Link from 'next/link';

export default function LogsPage() {
  const [timeRange, setTimeRange] = useState<string | TimeRangeValue>('');
  const [service, setService] = useState('');
  const [severity, setSeverity] = useState('');
  const [search, setSearch] = useState('');
  const [selectedLog, setSelectedLog] = useState<LogRecord | null>(null);

  const { data: logs = [], isLoading } = useQuery({
    queryKey: ['logs', service, JSON.stringify(timeRange), severity, search],
    queryFn: () => {
      const { from, to } = getTimeRange(timeRange);
      return api.getLogs({
        service: service || undefined,
        from: from || undefined,
        to: to || undefined,
        severity: severity || undefined,
        search: search || undefined,
        limit: 500,
      });
    },
  });

  return (
    <>
      <Header title="Logs" subtitle={`${logs.length} logs found`} />
      <div className="p-4 border-b border-[var(--border-weak)] bg-[var(--bg-primary)]">
        <div className="flex flex-wrap items-center gap-3">
          <ServiceFilter value={service} onChange={setService} />
          <SeverityFilter value={severity} onChange={setSeverity} />
          <TimeRangeFilter value={timeRange} onChange={setTimeRange} />
          <SearchFilter value={search} onChange={setSearch} placeholder="Search logs..." />
        </div>
      </div>
      <div className="flex-1 overflow-auto font-mono text-sm">
        {isLoading ? (
          <div className="flex items-center justify-center h-32 text-[var(--text-secondary)]">Loading...</div>
        ) : logs.length === 0 ? (
          <div className="flex items-center justify-center h-32 text-[var(--text-secondary)]">No logs found</div>
        ) : (
          <div className="divide-y divide-[var(--border-weak)]">
            {logs.map((log, i) => (
              <div
                key={i}
                onClick={() => setSelectedLog(log)}
                className="px-4 py-2 hover:bg-[var(--bg-hover)] flex items-start gap-3 cursor-pointer"
              >
                <span className="text-xs text-[var(--text-secondary)] shrink-0 w-20">
                  {format(new Date(log.timestamp), 'HH:mm:ss')}
                </span>
                <span
                  className="px-1.5 py-0.5 rounded text-xs font-medium shrink-0 w-14 text-center"
                  style={{ background: `${getSeverityColor(log.severity)}20`, color: getSeverityColor(log.severity) }}
                >
                  {log.severity.toUpperCase()}
                </span>
                <span className="text-xs text-[var(--accent-info)] shrink-0 w-28 truncate">{log.service_name}</span>
                <span className="flex-1 break-all line-clamp-2">{log.body}</span>
                {log.trace_id && (
                  <Link
                    href={`/traces/${log.trace_id}`}
                    className="text-xs text-[var(--accent-primary)] hover:underline shrink-0"
                    onClick={e => e.stopPropagation()}
                  >
                    trace
                  </Link>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      {selectedLog && (
        <LogDetailDialog log={selectedLog} onClose={() => setSelectedLog(null)} />
      )}
    </>
  );
}
