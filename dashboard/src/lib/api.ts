import { getAdminKey } from './auth';

const API_BASE = process.env.NEXT_PUBLIC_API_URL || '';

export interface Service {
  name: string;
  first_seen: string;
  last_seen: string;
  span_count: number;
  log_count: number;
  error_count: number;
}

export interface SpanStatus {
  code: 'unset' | 'ok' | 'error';
  message?: string;
}

export interface Span {
  trace_id: string;
  span_id: string;
  parent_span_id?: string;
  name: string;
  service_name: string;
  kind: 'internal' | 'server' | 'client' | 'producer' | 'consumer';
  start_time: string;
  end_time: string;
  duration_ms: number;
  status: SpanStatus;
  attributes: Record<string, string>;
}

export interface LogRecord {
  timestamp: string;
  service_name: string;
  severity: 'trace' | 'debug' | 'info' | 'warn' | 'error' | 'fatal';
  body: string;
  trace_id?: string;
  span_id?: string;
  attributes: Record<string, string>;
}

export interface TraceResponse {
  trace_id: string;
  spans: Span[];
  logs: LogRecord[];
}

export interface TraceFilters {
  service?: string;
  from?: string;
  to?: string;
  min_duration_ms?: number;
  errors_only?: boolean;
  limit?: number;
}

export interface LogFilters {
  service?: string;
  from?: string;
  to?: string;
  severity?: string;
  search?: string;
  trace_id?: string;
  limit?: number;
}

export class AuthError extends Error {
  constructor(message: string = 'Unauthorized') {
    super(message);
    this.name = 'AuthError';
  }
}

async function fetchApi<T>(endpoint: string, params?: Record<string, string | number | boolean | undefined>): Promise<T> {
  const adminKey = getAdminKey();
  
  const url = new URL(`${API_BASE}${endpoint}`, window.location.origin);
  if (params) {
    Object.entries(params).forEach(([key, value]) => {
      if (value !== undefined && value !== '') {
        url.searchParams.set(key, String(value));
      }
    });
  }

  const headers: HeadersInit = {};
  if (adminKey) {
    headers['Authorization'] = `Bearer ${adminKey}`;
  }

  const res = await fetch(url.toString(), { headers });
  
  if (res.status === 401) {
    throw new AuthError('Invalid or missing admin key');
  }
  
  if (!res.ok) {
    throw new Error(`API error: ${res.status}`);
  }
  
  return res.json();
}

export const api = {
  getServices: () => fetchApi<Service[]>('/api/services'),
  getTraces: (filters?: TraceFilters) => fetchApi<Span[]>('/api/traces', filters as Record<string, string | number | boolean | undefined>),
  getTrace: (traceId: string) => fetchApi<TraceResponse>(`/api/traces/${traceId}`),
  getLogs: (filters?: LogFilters) => fetchApi<LogRecord[]>('/api/logs', filters as Record<string, string | number | boolean | undefined>),
  getHealth: () => fetchApi<{ status: string; storage: string; timestamp: string }>('/api/health'),
  
  // Test if the admin key is valid
  validateKey: async (key: string): Promise<boolean> => {
    try {
      const res = await fetch(`${API_BASE}/api/services`, {
        headers: { 'Authorization': `Bearer ${key}` },
      });
      return res.ok;
    } catch {
      return false;
    }
  },
};
