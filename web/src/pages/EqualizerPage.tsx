import React from 'react';
import { Sliders } from 'lucide-react';
import { EqualizerPanel } from '../components/EqualizerPanel';
import { useSettings } from '../store/SettingsContext';

export const EqualizerPage: React.FC = () => {
  const { t } = useSettings();
  return (
    <div className="space-y-6 pb-8">
      <div>
        <p className="text-xs font-bold uppercase tracking-[0.1em] text-[var(--accent)] mb-1">
          Cytomic SVF · 10-Band Audiophile DSP
        </p>
        <h1 className="text-3xl sm:text-[34px] font-extrabold tracking-[-0.025em] flex items-center gap-3">
          <Sliders className="w-8 h-8 text-[var(--accent)]" />
          {t('eq.title')}
        </h1>
      </div>
      <EqualizerPanel />
    </div>
  );
};
