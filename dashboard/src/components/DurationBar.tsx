interface DurationBarProps {
  duration: number;
  maxDuration: number;
  isError?: boolean;
}

export function DurationBar({ duration, maxDuration, isError }: DurationBarProps) {
  const percentage = Math.min((duration / maxDuration) * 100, 100);
  const color = isError ? 'var(--accent-error)' : 'var(--accent-primary)';

  return (
    <div className="flex items-center gap-2">
      <div className="flex-1 h-1.5 bg-[var(--bg-hover)] rounded overflow-hidden">
        <div
          className="h-full rounded transition-all"
          style={{ width: `${percentage}%`, background: color }}
        />
      </div>
      <span className="text-xs text-[var(--text-secondary)] w-16 text-right">
        {duration < 1 ? `${(duration * 1000).toFixed(0)}µs` : duration < 1000 ? `${duration.toFixed(1)}ms` : `${(duration / 1000).toFixed(2)}s`}
      </span>
    </div>
  );
}
