'use client';

import { Server, ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

interface ServiceFilterProps {
  value: string;
  onChange: (value: string) => void;
}

export function ServiceFilter({ value, onChange }: ServiceFilterProps) {
  const [isOpen, setIsOpen] = useState(false);
  const { data: services = [] } = useQuery({
    queryKey: ['services'],
    queryFn: api.getServices,
  });

  return (
    <div className="relative">
      <button
        onClick={() => setIsOpen(!isOpen)}
        className="flex items-center gap-2 px-3 py-2 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded text-sm hover:border-[var(--border-medium)] transition-colors min-w-[160px]"
      >
        <Server size={14} />
        <span className="flex-1 text-left truncate">{value || 'All services'}</span>
        <ChevronDown size={14} />
      </button>
      {isOpen && (
        <>
          <div className="fixed inset-0 z-10" onClick={() => setIsOpen(false)} />
          <div className="absolute top-full mt-1 left-0 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded shadow-lg z-20 min-w-[200px] max-h-[300px] overflow-auto">
            <button
              onClick={() => {
                onChange('');
                setIsOpen(false);
              }}
              className={`w-full px-3 py-2 text-left text-sm hover:bg-[var(--bg-hover)] transition-colors ${
                !value ? 'text-[var(--accent-primary)]' : ''
              }`}
            >
              All services
            </button>
            {services.map(service => (
              <button
                key={service.name}
                onClick={() => {
                  onChange(service.name);
                  setIsOpen(false);
                }}
                className={`w-full px-3 py-2 text-left text-sm hover:bg-[var(--bg-hover)] transition-colors ${
                  value === service.name ? 'text-[var(--accent-primary)]' : ''
                }`}
              >
                {service.name}
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
