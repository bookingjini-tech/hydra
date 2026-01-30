'use client';

import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { Activity, FileText, Server, Home, Settings } from 'lucide-react';

const navItems = [
  { href: '/', label: 'Home', icon: Home },
  { href: '/traces', label: 'Traces', icon: Activity },
  { href: '/logs', label: 'Logs', icon: FileText },
  { href: '/services', label: 'Services', icon: Server },
];

export function Sidebar() {
  const pathname = usePathname();

  return (
    <aside className="w-14 bg-[var(--bg-primary)] border-r border-[var(--border-weak)] flex flex-col items-center py-4 gap-2">
      <div className="text-2xl mb-4">🐉</div>
      {navItems.map(({ href, label, icon: Icon }) => {
        const isActive = pathname === href || (href !== '/' && pathname.startsWith(href));
        return (
          <Link
            key={href}
            href={href}
            title={label}
            className={`w-10 h-10 flex items-center justify-center rounded transition-colors ${
              isActive
                ? 'bg-[var(--accent-primary)] text-white'
                : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]'
            }`}
          >
            <Icon size={20} />
          </Link>
        );
      })}
      <div className="flex-1" />
      <Link
        href="/settings"
        title="Settings"
        className="w-10 h-10 flex items-center justify-center rounded text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        <Settings size={20} />
      </Link>
    </aside>
  );
}
