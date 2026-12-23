import React, { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Globe2, TrendingUp, Sparkles, RefreshCw } from 'lucide-react';
import { api } from '../api/client';
import type { ChartCountry, MoodCategory, Shelf } from '../types/api';
import { useSettings } from '../store/SettingsContext';
import { ShelfCarousel } from '../components/ShelfCarousel';

const DEFAULT_COUNTRIES: ChartCountry[] = [
  { code: 'TH', name: 'Thailand' },
  { code: 'ZZ', name: 'Global' },
  { code: 'US', name: 'United States' },
  { code: 'JP', name: 'Japan' },
  { code: 'KR', name: 'South Korea' },
  { code: 'GB', name: 'United Kingdom' },
];

export const ExplorePage: React.FC = () => {
  const { t } = useSettings();
  const navigate = useNavigate();

  const [country, setCountry] = useState<string>('TH');
  const [countries, setCountries] = useState<ChartCountry[]>(DEFAULT_COUNTRIES);
  const [editorial, setEditorial] = useState<Shelf | null>(null);
  const [exploreShelves, setExploreShelves] = useState<Shelf[]>([]);
  const [chartShelves, setChartShelves] = useState<Shelf[]>([]);
  const [moods, setMoods] = useState<MoodCategory[]>([]);
  const [loading, setLoading] = useState(true);
  const [chartsLoading, setChartsLoading] = useState(false);

  const loadExplore = async (cc: string) => {
    setLoading(true);
    try {
      const [exp, charts] = await Promise.all([api.getExplore(cc), api.getCharts(cc)]);
      setEditorial(exp.editorial ?? null);
      setExploreShelves(exp.shelves ?? []);
      setMoods(exp.moods ?? []);
      setChartShelves(charts.shelves ?? []);
      if (charts.countries?.length) setCountries(charts.countries);
    } catch {
      // keep prior state on error
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadExplore(country);
  }, []);

  const handleCountryChange = async (code: string) => {
    setCountry(code);
    setChartsLoading(true);
    try {
      const res = await api.getCharts(code);
      setChartShelves(res.shelves ?? []);
      if (res.countries?.length) setCountries(res.countries);
    } catch {
      // ignore
    } finally {
      setChartsLoading(false);
    }
  };

  return (
    <div className="space-y-9 pb-6">
      {/* Header */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-xs font-bold uppercase tracking-[0.1em] text-[var(--accent)] mb-1">
            {t('explore.newReleases')} & {t('explore.charts')}
          </p>
          <h1 className="text-3xl sm:text-[34px] font-extrabold tracking-[-0.025em]">
            {t('explore.title')}
          </h1>
        </div>
        <button
          type="button"
          onClick={() => void loadExplore(country)}
          className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs font-semibold hover:bg-[var(--bg-surface-2)]"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />
          <span>{t('common.retry')}</span>
        </button>
      </div>

      {/* Editorial Spotlight */}
      {editorial && <ShelfCarousel shelf={editorial} />}

      {/* Regional & Global Top Charts with Country Selector */}
      <section className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <TrendingUp className="w-5 h-5 text-[var(--accent)]" />
            <h2 className="text-[22px] font-bold tracking-[-0.015em]">
              {t('explore.topCharts')}
            </h2>
          </div>

          <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar py-0.5">
            <Globe2 className="w-4 h-4 text-[var(--text-muted)] shrink-0 mr-1" />
            {countries.map((c) => {
              const active = c.code === country;
              return (
                <button
                  key={c.code}
                  type="button"
                  onClick={() => void handleCountryChange(c.code)}
                  className={`px-3.5 py-1.5 rounded-full text-xs font-bold shrink-0 transition-all press-card ${
                    active
                      ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow'
                      : 'bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {c.code === 'ZZ' ? 'GLOBAL' : c.code} · {c.name}
                </button>
              );
            })}
          </div>
        </div>

        {chartsLoading || (loading && chartShelves.length === 0) ? (
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-4 animate-pulse">
            {[1, 2, 3, 4].map((i) => (
              <div key={i} className="aspect-square rounded-[18px] bg-[var(--bg-surface-2)]" />
            ))}
          </div>
        ) : (
          <div className="space-y-8">
            {chartShelves.map((shelf, idx) => (
              <ShelfCarousel key={`chart-${shelf.id}-${idx}`} shelf={shelf} />
            ))}
          </div>
        )}
      </section>

      {/* Explore & New Releases Shelves */}
      {exploreShelves.length > 0 && (
        <div className="space-y-8">
          {exploreShelves.map((shelf, idx) => (
            <ShelfCarousel key={`exp-${shelf.id}-${idx}`} shelf={shelf} />
          ))}
        </div>
      )}

      {/* Duotone Moods & Genres Grid */}
      {moods.length > 0 && (
        <section className="space-y-4">
          <div className="flex items-center gap-2">
            <Sparkles className="w-5 h-5 text-[var(--accent)]" />
            <h2 className="text-[22px] font-bold tracking-[-0.015em]">{t('explore.moods')}</h2>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
            {moods.map((mood, idx) => (
              <button
                key={`${mood.browseId}-${mood.params || idx}`}
                type="button"
                onClick={() =>
                  navigate(
                    `/browse/${encodeURIComponent(mood.browseId)}${
                      mood.params ? `?params=${encodeURIComponent(mood.params)}` : ''
                    }`
                  )
                }
                className="relative overflow-hidden h-[72px] rounded-[16px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] hover:bg-[var(--bg-surface-2)] px-4 flex items-center text-left press-card"
              >
                <span
                  className="absolute left-0 top-0 bottom-0 w-1.5"
                  style={{ backgroundColor: mood.colorHex || 'var(--accent)' }}
                />
                <span
                  className="pointer-events-none absolute -right-4 -bottom-4 w-16 h-16 rounded-full opacity-20 blur-xl"
                  style={{ backgroundColor: mood.colorHex || 'var(--accent)' }}
                />
                <span className="font-bold text-sm leading-snug line-clamp-2 pl-1.5">
                  {mood.title}
                </span>
              </button>
            ))}
          </div>
        </section>
      )}
    </div>
  );
};
