'use client';

import { Clock, Calendar } from 'lucide-react';
import { useState } from 'react';
import { DatePicker } from './DatePicker';

const presets = [
  { label: 'No limit', value: '' },
  { label: 'Last 5m', value: '5m' },
  { label: 'Last 15m', value: '15m' },
  { label: 'Last 1h', value: '1h' },
  { label: 'Last 6h', value: '6h' },
  { label: 'Last 24h', value: '24h' },
  { label: 'Last 7d', value: '7d' },
];

export interface TimeRangeValue {
  preset: string;
  customFrom?: string;
  customTo?: string;
}

interface TimeRangeFilterProps {
  value: string | TimeRangeValue;
  onChange: (value: string | TimeRangeValue) => void;
}

export function TimeRangeFilter({ value, onChange }: TimeRangeFilterProps) {
  const [isOpen, setIsOpen] = useState(false);
  const [showCustom, setShowCustom] = useState(false);
  const [customFrom, setCustomFrom] = useState('');
  const [customTo, setCustomTo] = useState('');

  const currentValue = typeof value === 'string' ? value : value.preset;
  const isCustom = typeof value === 'object' && value.preset === 'custom';

  const getDisplayLabel = () => {
    if (isCustom) {
      const v = value as TimeRangeValue;
      if (v.customFrom && v.customTo) {
        return `${formatDateTime(v.customFrom)} - ${formatDateTime(v.customTo)}`;
      } else if (v.customFrom) {
        return `From ${formatDateTime(v.customFrom)}`;
      } else if (v.customTo) {
        return `Until ${formatDateTime(v.customTo)}`;
      }
      return 'Custom';
    }
    return presets.find(p => p.value === currentValue)?.label || 'Select time';
  };

  const handlePresetClick = (preset: string) => {
    onChange(preset);
    setIsOpen(false);
    setShowCustom(false);
  };

  const handleCustomApply = () => {
    onChange({
      preset: 'custom',
      customFrom: customFrom || undefined,
      customTo: customTo || undefined,
    });
    setIsOpen(false);
    setShowCustom(false);
  };

  return (
    <div className="relative">
      <button
        onClick={() => setIsOpen(!isOpen)}
        className="flex items-center gap-2 px-3 py-2 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded text-sm hover:border-[var(--border-medium)] transition-colors max-w-[280px]"
      >
        <Clock size={14} className="shrink-0" />
        <span className="truncate">{getDisplayLabel()}</span>
      </button>
      {isOpen && (
        <>
          <div className="fixed inset-0 z-10" onClick={() => { setIsOpen(false); setShowCustom(false); }} />
          <div className="absolute top-full mt-1 right-0 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded shadow-lg z-20 min-w-[280px]">
            {!showCustom ? (
              <>
                {presets.map(preset => (
                  <button
                    key={preset.value}
                    onClick={() => handlePresetClick(preset.value)}
                    className={`w-full px-3 py-2 text-left text-sm hover:bg-[var(--bg-hover)] transition-colors ${
                      currentValue === preset.value && !isCustom ? 'text-[var(--accent-primary)]' : ''
                    }`}
                  >
                    {preset.label}
                  </button>
                ))}
                <div className="border-t border-[var(--border-weak)]">
                  <button
                    onClick={() => setShowCustom(true)}
                    className={`w-full px-3 py-2 text-left text-sm hover:bg-[var(--bg-hover)] transition-colors flex items-center gap-2 ${
                      isCustom ? 'text-[var(--accent-primary)]' : ''
                    }`}
                  >
                    <Calendar size={14} />
                    Custom range...
                  </button>
                </div>
              </>
            ) : (
              <div className="p-3 space-y-3" onClick={e => e.stopPropagation()}>
                <div className="text-sm font-medium">Custom Time Range</div>
                
                <DatePicker
                  label="From"
                  value={customFrom}
                  onChange={setCustomFrom}
                />
                
                <DatePicker
                  label="To"
                  value={customTo}
                  onChange={setCustomTo}
                />

                <div className="flex gap-2 pt-2">
                  <button
                    onClick={() => setShowCustom(false)}
                    className="flex-1 px-3 py-2 text-sm border border-[var(--border-weak)] rounded hover:bg-[var(--bg-hover)]"
                  >
                    Back
                  </button>
                  <button
                    onClick={handleCustomApply}
                    disabled={!customFrom && !customTo}
                    className="flex-1 px-3 py-2 text-sm bg-[var(--accent-primary)] text-white rounded hover:opacity-90 disabled:opacity-50"
                  >
                    Apply
                  </button>
                </div>
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
}

function formatDateTime(dt: string): string {
  const d = new Date(dt);
  return d.toLocaleString('en-US', { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });
}

export function getTimeRange(value: string | TimeRangeValue): { from?: string; to?: string } {
  // Handle custom range
  if (typeof value === 'object') {
    if (value.preset === 'custom') {
      return {
        from: value.customFrom || undefined,
        to: value.customTo || undefined,
      };
    }
    return getTimeRange(value.preset);
  }

  // Handle preset
  if (!value) return {};
  
  const now = new Date();
  let from: Date;

  switch (value) {
    case '5m': from = new Date(now.getTime() - 5 * 60 * 1000); break;
    case '15m': from = new Date(now.getTime() - 15 * 60 * 1000); break;
    case '1h': from = new Date(now.getTime() - 60 * 60 * 1000); break;
    case '6h': from = new Date(now.getTime() - 6 * 60 * 60 * 1000); break;
    case '24h': from = new Date(now.getTime() - 24 * 60 * 60 * 1000); break;
    case '7d': from = new Date(now.getTime() - 7 * 24 * 60 * 60 * 1000); break;
    default: return {};
  }

  return { from: from.toISOString() };
}
