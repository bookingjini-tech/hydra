'use client';

import { Header } from '@/components/Header';
import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';
import { Activity, FileText, Server, AlertTriangle } from 'lucide-react';
import Link from 'next/link';

export default function HomePage() {
  const { data: services = [] } = useQuery({
    queryKey: ['services'],
    queryFn: api.getServices,
  });

  const { data: health } = useQuery({
    queryKey: ['health'],
    queryFn: api.getHealth,
  });

  const totalSpans = services.reduce((acc, s) => acc + s.span_count, 0);
  const totalLogs = services.reduce((acc, s) => acc + s.log_count, 0);
  const totalErrors = services.reduce((acc, s) => acc + s.error_count, 0);

  const stats = [
    { label: 'Services', value: services.length, icon: Server, href: '/services', color: 'var(--accent-info)' },
    { label: 'Traces', value: totalSpans, icon: Activity, href: '/traces', color: 'var(--accent-primary)' },
    { label: 'Logs', value: totalLogs, icon: FileText, href: '/logs', color: 'var(--accent-success)' },
    { label: 'Errors', value: totalErrors, icon: AlertTriangle, href: '/traces?errors_only=true', color: 'var(--accent-error)' },
  ];

  return (
    <>
      <Header title="Hydra" subtitle="Local-first dev observability" />
      <div className="flex-1 overflow-auto p-6">
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4 mb-8">
          {stats.map(stat => (
            <Link
              key={stat.label}
              href={stat.href}
              className="bg-[var(--bg-primary)] border border-[var(--border-weak)] rounded-lg p-4 hover:border-[var(--border-medium)] transition-colors"
            >
              <div className="flex items-center gap-3">
                <div className="p-2 rounded" style={{ background: `${stat.color}20` }}>
                  <stat.icon size={20} style={{ color: stat.color }} />
                </div>
                <div>
                  <p className="text-2xl font-semibold">{stat.value.toLocaleString()}</p>
                  <p className="text-sm text-[var(--text-secondary)]">{stat.label}</p>
                </div>
              </div>
            </Link>
          ))}
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <div className="bg-[var(--bg-primary)] border border-[var(--border-weak)] rounded-lg p-4">
            <h2 className="text-lg font-medium mb-4">Recent Services</h2>
            {services.length === 0 ? (
              <p className="text-[var(--text-secondary)] text-sm">No services discovered yet. Start sending telemetry data.</p>
            ) : (
              <div className="space-y-2">
                {services.slice(0, 5).map(service => (
                  <Link
                    key={service.name}
                    href={`/traces?service=${service.name}`}
                    className="flex items-center justify-between p-3 bg-[var(--bg-secondary)] rounded hover:bg-[var(--bg-hover)] transition-colors"
                  >
                    <span className="font-mono text-sm">{service.name}</span>
                    <div className="flex items-center gap-4 text-xs text-[var(--text-secondary)]">
                      <span>{service.span_count} spans</span>
                      {service.error_count > 0 && (
                        <span className="text-[var(--accent-error)]">{service.error_count} errors</span>
                      )}
                    </div>
                  </Link>
                ))}
              </div>
            )}
          </div>

          <div className="bg-[var(--bg-primary)] border border-[var(--border-weak)] rounded-lg p-4">
            <h2 className="text-lg font-medium mb-4">System Status</h2>
            <div className="space-y-3">
              <div className="flex items-center justify-between p-3 bg-[var(--bg-secondary)] rounded">
                <span className="text-sm">Backend Status</span>
                <span className={`text-sm ${health?.status === 'healthy' ? 'text-[var(--accent-success)]' : 'text-[var(--accent-error)]'}`}>
                  {health?.status || 'Unknown'}
                </span>
              </div>
              <div className="flex items-center justify-between p-3 bg-[var(--bg-secondary)] rounded">
                <span className="text-sm">Storage</span>
                <span className="text-sm text-[var(--text-secondary)]">{health?.storage || 'Unknown'}</span>
              </div>
              <div className="flex items-center justify-between p-3 bg-[var(--bg-secondary)] rounded">
                <span className="text-sm">OTLP Endpoint</span>
                <span className="text-sm font-mono text-[var(--text-secondary)]">localhost:4317</span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
