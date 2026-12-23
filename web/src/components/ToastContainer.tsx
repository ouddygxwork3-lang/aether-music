import React from 'react';
import { CheckCircle2, AlertCircle, Sparkles } from 'lucide-react';
import { useLibrary } from '../store/LibraryContext';

export const ToastContainer: React.FC = () => {
  const { toasts } = useLibrary();
  if (toasts.length === 0) return null;

  return (
    <div className="fixed top-4 right-4 z-[95] flex flex-col gap-2 pointer-events-none max-w-xs sm:max-w-sm">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className="pointer-events-auto flex items-center gap-2.5 px-4 py-2.5 rounded-full glass-elevated text-sm font-medium shadow-2xl"
        >
          {toast.tone === 'success' ? (
            <CheckCircle2 className="w-4 h-4 text-[#30D158] shrink-0" />
          ) : toast.tone === 'error' ? (
            <AlertCircle className="w-4 h-4 text-[var(--error)] shrink-0" />
          ) : (
            <Sparkles className="w-4 h-4 text-[var(--accent)] shrink-0" />
          )}
          <span className="truncate">{toast.message}</span>
        </div>
      ))}
    </div>
  );
};
