'use client';

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';
import { AuthGate } from '@/components/AuthGate';
import { AuthError } from '@/lib/api';
import { clearAdminKey } from '@/lib/auth';

export function Providers({ children }: { children: ReactNode }) {
  const [queryClient] = useState(() => new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 5000,
        refetchInterval: 10000,
        retry: (failureCount, error) => {
          // Don't retry on auth errors
          if (error instanceof AuthError) {
            clearAdminKey();
            window.location.reload();
            return false;
          }
          return failureCount < 3;
        },
      },
    },
  }));

  return (
    <QueryClientProvider client={queryClient}>
      <AuthGate>
        {children}
      </AuthGate>
    </QueryClientProvider>
  );
}
