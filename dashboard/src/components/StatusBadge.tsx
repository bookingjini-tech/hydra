interface StatusBadgeProps {
  status: 'ok' | 'error' | 'unset';
}

export function StatusBadge({ status }: StatusBadgeProps) {
  const styles = {
    ok: 'bg-[var(--accent-success)]/20 text-[var(--accent-success)]',
    error: 'bg-[var(--accent-error)]/20 text-[var(--accent-error)]',
    unset: 'bg-[var(--text-secondary)]/20 text-[var(--text-secondary)]',
  };

  return (
    <span className={`px-2 py-0.5 rounded text-xs font-medium ${styles[status]}`}>
      {status.toUpperCase()}
    </span>
  );
}
