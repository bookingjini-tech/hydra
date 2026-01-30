'use client';

import { Header } from '@/components/Header';
import { StatusBadge } from '@/components/StatusBadge';
import { useQuery } from '@tanstack/react-query';
import { api, type Span, type LogRecord } from '@/lib/api';
import { useParams } from 'next/navigation';
import { format } from 'date-fns';
import { useState } from 'react';
import { ChevronRight, ChevronDown } from 'lucide-react';
import { getSeverityColor } from '@/components/filters';

export default function TraceDetailPage() {
  const { traceId } = useParams<{ traceId: string }>();
  const [expandedSpans, setExpandedSpans] = useState<Set<string>>(new Set());
  const [activeTab, setActiveTab] = useState<'timeline' | 'logs'>('timeline');

  const { data, isLoading } = useQuery({
    queryKey: ['trace', traceId],
    queryFn: () => api.getTrace(traceId),
  });

  const toggleSpan = (spanId: string) => {
    const next = new Set(expandedSpans);
    if (next.has(spanId)) next.delete(spanId);
    else next.add(spanId);
    setExpandedSpans(next);
  };

  if (isLoading) {
    return (
      <>
        <Header title="Trace Details" />
        <div className="flex items-center justify-center h-32 text-[var(--text-secondary)]">Loading...</div>
      </>
    );
  }

  if (!data) {
    return (
      <>
        <Header title="Trace Details" />
        <div className="flex items-center justify-center h-32 text-[var(--text-secondary)]">Trace not found</div>
      </>
    );
  }

  const { spans, logs } = data;
  const rootSpan = spans.find(s => !s.parent_span_id) || spans[0];
  const minTime = Math.min(...spans.map(s => new Date(s.start_time).getTime()));
  const maxTime = Math.max(...spans.map(s => new Date(s.end_time).getTime()));
  const totalDuration = maxTime - minTime;

  // Build span tree
  const buildTree = (parentId: string | null): Span[] => {
    return spans
      .filter(s => s.parent_span_id === parentId || (!parentId && !s.parent_span_id))
      .sort((a, b) => new Date(a.start_time).getTime() - new Date(b.start_time).getTime());
  };

  const renderSpan = (span: Span, depth: number = 0): React.ReactNode => {
    const children = buildTree(span.span_id);
    const hasChildren = children.length > 0;
    const isExpanded = expandedSpans.has(span.span_id);
    const startOffset = ((new Date(span.start_time).getTime() - minTime) / totalDuration) * 100;
    const width = (span.duration_ms / (totalDuration || 1)) * 100;

    return (
      <div key={span.span_id}>
        <div
          className="flex items-center border-b border-[var(--border-weak)] hover:bg-[var(--bg-hover)] cursor-pointer"
          onClick={() => hasChildren && toggleSpan(span.span_id)}
        >
          <div className="w-1/3 px-4 py-2 flex items-center gap-2" style={{ paddingLeft: `${depth * 20 + 16}px` }}>
            {hasChildren ? (
              isExpanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />
            ) : (
              <span className="w-3.5" />
            )}
            <span className="text-xs text-[var(--text-secondary)]">{span.service_name}</span>
            <span className="text-sm font-mono truncate">{span.name}</span>
          </div>
          <div className="w-1/3 px-4 py-2 flex items-center gap-2">
            <StatusBadge status={span.status.code} />
            <span className="text-xs text-[var(--text-secondary)]">{span.kind}</span>
          </div>
          <div className="w-1/3 px-4 py-2">
            <div className="relative h-4 bg-[var(--bg-secondary)] rounded">
              <div
                className="absolute h-full rounded"
                style={{
                  left: `${startOffset}%`,
                  width: `${Math.max(width, 0.5)}%`,
                  background: span.status.code === 'error' ? 'var(--accent-error)' : 'var(--accent-primary)',
                }}
              />
            </div>
            <span className="text-xs text-[var(--text-secondary)]">{span.duration_ms.toFixed(2)}ms</span>
          </div>
        </div>
        {hasChildren && isExpanded && children.map(child => renderSpan(child, depth + 1))}
      </div>
    );
  };

  return (
    <>
      <Header title={`Trace: ${traceId.slice(0, 16)}...`} subtitle={rootSpan?.name} />
      <div className="p-4 border-b border-[var(--border-weak)] bg-[var(--bg-primary)]">
        <div className="flex items-center gap-6 text-sm">
          <div>
            <span className="text-[var(--text-secondary)]">Service: </span>
            <span>{rootSpan?.service_name}</span>
          </div>
          <div>
            <span className="text-[var(--text-secondary)]">Duration: </span>
            <span>{totalDuration.toFixed(2)}ms</span>
          </div>
          <div>
            <span className="text-[var(--text-secondary)]">Spans: </span>
            <span>{spans.length}</span>
          </div>
          <div>
            <span className="text-[var(--text-secondary)]">Logs: </span>
            <span>{logs.length}</span>
          </div>
        </div>
      </div>
      <div className="border-b border-[var(--border-weak)] bg-[var(--bg-primary)]">
        <div className="flex">
          <button
            onClick={() => setActiveTab('timeline')}
            className={`px-4 py-2 text-sm border-b-2 transition-colors ${
              activeTab === 'timeline' ? 'border-[var(--accent-primary)] text-[var(--text-primary)]' : 'border-transparent text-[var(--text-secondary)]'
            }`}
          >
            Timeline ({spans.length})
          </button>
          <button
            onClick={() => setActiveTab('logs')}
            className={`px-4 py-2 text-sm border-b-2 transition-colors ${
              activeTab === 'logs' ? 'border-[var(--accent-primary)] text-[var(--text-primary)]' : 'border-transparent text-[var(--text-secondary)]'
            }`}
          >
            Logs ({logs.length})
          </button>
        </div>
      </div>
      <div className="flex-1 overflow-auto">
        {activeTab === 'timeline' ? (
          <div>
            <div className="flex items-center border-b border-[var(--border-weak)] bg-[var(--bg-secondary)] text-xs text-[var(--text-secondary)]">
              <div className="w-1/3 px-4 py-2">Operation</div>
              <div className="w-1/3 px-4 py-2">Status</div>
              <div className="w-1/3 px-4 py-2">Timeline</div>
            </div>
            {buildTree(null).map(span => renderSpan(span))}
          </div>
        ) : (
          <div className="divide-y divide-[var(--border-weak)]">
            {logs.length === 0 ? (
              <div className="p-4 text-[var(--text-secondary)] text-sm">No logs for this trace</div>
            ) : (
              logs.map((log, i) => (
                <div key={i} className="px-4 py-3 hover:bg-[var(--bg-hover)]">
                  <div className="flex items-center gap-3 mb-1">
                    <span className="text-xs text-[var(--text-secondary)]">
                      {format(new Date(log.timestamp), 'HH:mm:ss.SSS')}
                    </span>
                    <span
                      className="px-2 py-0.5 rounded text-xs font-medium"
                      style={{ background: `${getSeverityColor(log.severity)}20`, color: getSeverityColor(log.severity) }}
                    >
                      {log.severity.toUpperCase()}
                    </span>
                    <span className="text-xs text-[var(--text-secondary)]">{log.service_name}</span>
                  </div>
                  <p className="text-sm font-mono">{log.body}</p>
                </div>
              ))
            )}
          </div>
        )}
      </div>
    </>
  );
}
