'use client';

import { useState } from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';

interface DatePickerProps {
  value: string;
  onChange: (value: string) => void;
  label: string;
}

export function DatePicker({ value, onChange, label }: DatePickerProps) {
  const [showCalendar, setShowCalendar] = useState(false);
  const [viewDate, setViewDate] = useState(() => value ? new Date(value) : new Date());
  const [time, setTime] = useState(() => {
    if (value) {
      const d = new Date(value);
      return `${d.getHours().toString().padStart(2, '0')}:${d.getMinutes().toString().padStart(2, '0')}`;
    }
    return '00:00';
  });

  const selectedDate = value ? new Date(value) : null;

  const daysInMonth = new Date(viewDate.getFullYear(), viewDate.getMonth() + 1, 0).getDate();
  const firstDayOfMonth = new Date(viewDate.getFullYear(), viewDate.getMonth(), 1).getDay();
  
  const days = [];
  for (let i = 0; i < firstDayOfMonth; i++) {
    days.push(null);
  }
  for (let i = 1; i <= daysInMonth; i++) {
    days.push(i);
  }

  const handleDayClick = (day: number) => {
    const [hours, minutes] = time.split(':').map(Number);
    const newDate = new Date(viewDate.getFullYear(), viewDate.getMonth(), day, hours, minutes);
    onChange(newDate.toISOString());
  };

  const handleTimeChange = (newTime: string) => {
    setTime(newTime);
    if (selectedDate) {
      const [hours, minutes] = newTime.split(':').map(Number);
      const newDate = new Date(selectedDate);
      newDate.setHours(hours, minutes);
      onChange(newDate.toISOString());
    }
  };

  const prevMonth = () => setViewDate(new Date(viewDate.getFullYear(), viewDate.getMonth() - 1));
  const nextMonth = () => setViewDate(new Date(viewDate.getFullYear(), viewDate.getMonth() + 1));

  const isSelected = (day: number) => {
    if (!selectedDate) return false;
    return selectedDate.getDate() === day && 
           selectedDate.getMonth() === viewDate.getMonth() && 
           selectedDate.getFullYear() === viewDate.getFullYear();
  };

  const isToday = (day: number) => {
    const today = new Date();
    return today.getDate() === day && 
           today.getMonth() === viewDate.getMonth() && 
           today.getFullYear() === viewDate.getFullYear();
  };

  const formatDisplay = () => {
    if (!selectedDate) return 'Select date';
    return selectedDate.toLocaleDateString('en-US', { 
      month: 'short', 
      day: 'numeric', 
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit'
    });
  };

  return (
    <div className="space-y-1">
      <label className="block text-xs text-[var(--text-secondary)]">{label}</label>
      <div className="relative">
        <button
          type="button"
          onClick={() => setShowCalendar(!showCalendar)}
          className="w-full px-3 py-2 bg-[var(--bg-canvas)] border border-[var(--border-weak)] rounded text-sm text-left hover:border-[var(--border-medium)] focus:outline-none focus:border-[var(--accent-primary)]"
        >
          {formatDisplay()}
        </button>

        {showCalendar && (
          <>
            <div className="fixed inset-0 z-20" onClick={() => setShowCalendar(false)} />
            <div className="absolute top-full mt-1 left-0 bg-[var(--bg-secondary)] border border-[var(--border-weak)] rounded shadow-lg z-30 p-3 w-64">
              {/* Month navigation */}
              <div className="flex items-center justify-between mb-3">
                <button onClick={prevMonth} className="p-1 hover:bg-[var(--bg-hover)] rounded">
                  <ChevronLeft size={16} />
                </button>
                <span className="text-sm font-medium">
                  {viewDate.toLocaleDateString('en-US', { month: 'long', year: 'numeric' })}
                </span>
                <button onClick={nextMonth} className="p-1 hover:bg-[var(--bg-hover)] rounded">
                  <ChevronRight size={16} />
                </button>
              </div>

              {/* Day headers */}
              <div className="grid grid-cols-7 gap-1 mb-1">
                {['Su', 'Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa'].map(d => (
                  <div key={d} className="text-xs text-center text-[var(--text-secondary)] py-1">
                    {d}
                  </div>
                ))}
              </div>

              {/* Days grid */}
              <div className="grid grid-cols-7 gap-1">
                {days.map((day, i) => (
                  <div key={i} className="aspect-square">
                    {day && (
                      <button
                        type="button"
                        onClick={() => handleDayClick(day)}
                        className={`w-full h-full text-xs rounded flex items-center justify-center transition-colors
                          ${isSelected(day) 
                            ? 'bg-[var(--accent-primary)] text-white' 
                            : isToday(day)
                              ? 'bg-[var(--accent-primary)]/20 text-[var(--accent-primary)]'
                              : 'hover:bg-[var(--bg-hover)]'
                          }`}
                      >
                        {day}
                      </button>
                    )}
                  </div>
                ))}
              </div>

              {/* Time picker */}
              <div className="mt-3 pt-3 border-t border-[var(--border-weak)]">
                <label className="block text-xs text-[var(--text-secondary)] mb-1">Time</label>
                <input
                  type="time"
                  value={time}
                  onChange={e => handleTimeChange(e.target.value)}
                  className="w-full px-2 py-1.5 bg-[var(--bg-canvas)] border border-[var(--border-weak)] rounded text-sm focus:outline-none focus:border-[var(--accent-primary)]"
                />
              </div>

              {/* Quick actions */}
              <div className="mt-2 flex gap-2">
                <button
                  type="button"
                  onClick={() => {
                    const now = new Date();
                    setTime(`${now.getHours().toString().padStart(2, '0')}:${now.getMinutes().toString().padStart(2, '0')}`);
                    onChange(now.toISOString());
                    setShowCalendar(false);
                  }}
                  className="flex-1 px-2 py-1 text-xs bg-[var(--bg-hover)] rounded hover:bg-[var(--border-weak)]"
                >
                  Now
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onChange('');
                    setShowCalendar(false);
                  }}
                  className="flex-1 px-2 py-1 text-xs bg-[var(--bg-hover)] rounded hover:bg-[var(--border-weak)]"
                >
                  Clear
                </button>
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
