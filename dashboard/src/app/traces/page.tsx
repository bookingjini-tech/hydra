'use client';

import { Header } from '@/components/Header';
import { TimeRangeFilter, getTimeRange, ServiceFilter, SearchFilter, type TimeRangeValue } from '@/components/filters';
import { StatusBadge } from '@/components/StatusBadge';
import { DurationBar } from '@/components/DurationBar';
import { useQuery } from '@tanstack/react-query';
import { api, type Span } from '@/lib/api';
import { useState, useMemo } from 'react';
import { useSearchParams, useRouter } from 'next/navigation';
import { format } from 'date-fns';
import { AlertTriangle } from 'lucide-react';

export default function TracesPage() {
  const searchParams = useSearchParams();
  const router = useRouter();

  const [timeRange, setTimeRange] = useState<string | TimeRangeValue>('');
  const [service, setService] = useState(searchParams.get('service') || '');
  const [search, setSearch] = useState('');
  const [errorsOnly, setErrorsOnly] = useState(searchParams.get('errors_only') === 'true');
  const [minDuration, setMinDuration] = useState('');

  const { data: spans = [], isLoading } = useQuery({
    queryKey: ['traces', service, JSON.stringify(timeRange), errorsOnly, minDuration],
    queryFn: () => {
      const { from, to } = getTimeRange(timeRange);
      return api.getTraces({
        service: service || undefined,
        from: from || undefined,
        to: to || undefined,
        errors_only: errorsOnly || undefined,
        min_duration_ms: minDuration ? parseFloat(minDuration) : undefined,
        limit: 200,
      });
    },
  });

  // Group spans by trace_id and get root spans
  const traces = useMemo(() => {
    const grouped = new Map<string, Span[]>();
    spans.forEach(span => {
      const existing = grouped.get(span.trace_id) || [];
      existing.push(span);
      grouped.set(span.trace_id, existing);
    });

    return Array.from(grouped.entries()).map(([traceId, traceSpans]) => {
      const rootSpan = traceSpans.find(s => !s.parent_span_id) || traceSpans[0];
      const hasError = traceSpans.some(s => s.status.code === 'error');
      const totalDuration = Math.max(...traceSpans.map(s => s.duration_ms));
      return { traceId, rootSpan, spanCount: traceSpans.length, hasError, totalDuration };
    }).filter(t => !search || t.rootSpan.name.toLowerCase().includes(search.toLowerCase()));
  }, [spans, search]);

  const maxDuration = Math.max(...traces.map(t => t.totalDuration), 1);

  const updateUrl = (key: string, value: string) => {
    const params = new URLSearchParams(searchParams.toString());
    if (value) params.set(key, value);
    else params.delete(key);
    router.push(`/traces?${params.toString()}`);
  };

  return (
    <>
      <Header title="Traces" subtitle={`${traces.length} traces found`} />
      <div className="p-4 border-b border-[var(--border-weak)] bg-[var(--bg-primary)]">
        <div className="flex flex-wrap items-center gap-3">
          <ServiceFilter value={service} onChange={v => { setService(v); updateUrl('service', v); }} />
          <TimeRangeFilter value={timeRange} onChange={setTimeRange} />
          <SearchFilter value={search} onChange={setSearch} placeholder="Search traces..." />
          <label className="flex items-center gap-2 px-3 py-2 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded text-sm cursor-pointer hover:border-[var(--border-medium)]">
            <input
              type="checkbox"
              checked={errorsOnly}
              onChange={e => { setErrorsOnly(e.target.checked); updateUrl('errors_only', e.target.checked ? 'true' : ''); }}
              className="accent-[var(--accent-error)]"
            />
            <AlertTriangle size={14} className="text-[var(--accent-error)]" />
            Errors only
          </label>
          <input
            type="number"
            value={minDuration}
            onChange={e => setMinDuration(e.target.value)}
            placeholder="Min duration (ms)"
            className="px-3 py-2 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded text-sm w-36 focus:outline-none focus:border-[var(--accent-primary)]"
          />
        </div>
      </div>
      <div className="flex-1 overflow-auto">
        {isLoading ? (
          <div className="flex items-center justify-center h-32 text-[var(--text-secondary)]">Loading...</div>
        ) : traces.length === 0 ? (
          <div className="flex items-center justify-center h-32 text-[var(--text-secondary)]">No traces found</div>
        ) : (
          <table className="w-full">
            <thead className="bg-[var(--bg-secondary)] sticky top-0">
              <tr className="text-left text-xs text-[var(--text-secondary)]">
                <th className="px-4 py-3 font-medium">Trace ID</th>
                <th className="px-4 py-3 font-medium">Service</th>
                <th className="px-4 py-3 font-medium">Name</th>
                <th className="px-4 py-3 font-medium">Status</th>
                <th className="px-4 py-3 font-medium">Spans</th>
                <th className="px-4 py-3 font-medium w-48">Duration</th>
                <th className="px-4 py-3 font-medium">Time</th>
              </tr>
            </thead>
            <tbody>
              {traces.map(({ traceId, rootSpan, spanCount, hasError, totalDuration }) => (
                <tr
                  key={traceId}
                  className="border-b border-[var(--border-weak)] hover:bg-[var(--bg-hover)] cursor-pointer"
                  onClick={() => router.push(`/traces/${traceId}`)}
                >
                  <td className="px-4 py-3 font-mono text-xs text-[var(--accent-primary)]">
                    {traceId.slice(0, 16)}...
                  </td>
                  <td className="px-4 py-3 text-sm">{rootSpan.service_name}</td>
                  <td className="px-4 py-3 text-sm font-mono truncate max-w-xs">{rootSpan.name}</td>
                  <td className="px-4 py-3">
                    <StatusBadge status={hasError ? 'error' : rootSpan.status.code} />
                  </td>
                  <td className="px-4 py-3 text-sm text-[var(--text-secondary)]">{spanCount}</td>
                  <td className="px-4 py-3">
                    <DurationBar duration={totalDuration} maxDuration={maxDuration} isError={hasError} />
                  </td>
                  <td className="px-4 py-3 text-xs text-[var(--text-secondary)]">
                    {format(new Date(rootSpan.start_time), 'HH:mm:ss')}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </>
  );
}
