import React from 'react';
import { NavLink, useLocation, useNavigate } from 'react-router-dom';
import {
  Home,
  Compass,
  Search,
  Library,
  HardDrive,
  Sliders,
  Sparkles,
  Settings,
  Smartphone,
  X,
  AlertTriangle,
} from 'lucide-react';
import { useSettings } from '../store/SettingsContext';
import { usePlayer } from '../store/PlayerContext';
import { useLibrary } from '../store/LibraryContext';
import { APP_VERSION } from '../lib/version';
import { PlayerBar } from './PlayerBar';
import { NowPlayingOverlay } from './NowPlayingOverlay';
import { QueuePanel } from './QueuePanel';
import { LyricsPanel } from './LyricsPanel';
import { EqualizerPanel } from './EqualizerPanel';
import { AddToPlaylistModal } from './AddToPlaylistModal';
import { ToastContainer } from './ToastContainer';
import { DownloadHubContent } from './DownloadHubContent';

export const AppShell: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { t, serverOnline, resolvedTheme } = useSettings();
  const {
    currentTrack,
    activePalette,
    sidePanel,
    setSidePanel,
    eqModalOpen,
    setEqModalOpen,
    nowPlayingOpen,
    error,
    clearError,
  } = usePlayer();
  const { downloadModalOpen, setDownloadModalOpen } = useLibrary();
  const location = useLocation();
  const navigate = useNavigate();

  const mainNav = [
    { to: '/', label: t('nav.home'), icon: Home },
    { to: '/explore', label: t('nav.explore'), icon: Compass },
    { to: '/library', label: t('nav.library'), icon: Library },
    { to: '/search', label: t('nav.search'), icon: Search },
  ];

  const toolsNav = [
    { to: '/local', label: t('nav.local'), icon: HardDrive },
    { to: '/equalizer', label: t('nav.equalizer'), icon: Sliders },
    { to: '/replay', label: t('nav.replay'), icon: Sparkles },
  ];

  const systemNav = [
    { to: '/settings', label: t('nav.settings'), icon: Settings },
    { to: '/download', label: t('nav.download'), icon: Smartphone },
  ];

  const ambientBg =
    resolvedTheme === 'dark'
      ? `radial-gradient(ellipse 80% 45% at 50% -10%, ${activePalette.swirlColors[1]}28 0%, transparent 72%)`
      : `radial-gradient(ellipse 80% 45% at 50% -10%, ${activePalette.swirlColors[1]}18 0%, transparent 72%)`;

  return (
    <div
      className="min-h-screen flex bg-[var(--bg-canvas)] text-[var(--text-primary)] relative overflow-x-hidden"
      style={{ backgroundImage: ambientBg }}
    >
      {/* DESKTOP LIQUID GLASS SIDEBAR */}
      <aside className="hidden lg:flex fixed top-3 bottom-3 left-3 w-[236px] z-30 flex-col rounded-[26px] glass-surface p-3.5 justify-between">
        <div className="space-y-5 overflow-y-auto no-scrollbar">
          {/* Brand Header */}
          <button
            type="button"
            onClick={() => navigate('/')}
            className="w-full flex items-center gap-3 px-2.5 py-2 rounded-[16px] hover:bg-[var(--glass-pill-active)] transition-colors text-left"
          >
            <img
              src="/icons/rinoto-sidebar-72.png"
              alt="Rinoto"
              className="w-9 h-9 rounded-[10px] shadow-md"
            />
            <div className="min-w-0">
              <span className="block font-extrabold text-lg tracking-[-0.03em] leading-none">
                Rinoto
              </span>
              <span className="block text-[11px] font-medium text-[var(--text-muted)] truncate mt-0.5">
                {t('brand.tagline')}
              </span>
            </div>
          </button>

          {/* Primary Nav */}
          <nav className="space-y-1">
            {mainNav.map(({ to, label, icon: Icon }) => (
              <NavLink
                key={to}
                to={to}
                end={to === '/'}
                className={({ isActive }) =>
                  `flex items-center gap-3 px-3.5 py-2.5 rounded-[14px] text-sm font-semibold transition-all ${
                    isActive
                      ? 'bg-[var(--glass-pill-active)] text-[var(--text-primary)] shadow-sm'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--glass-pill-active)]/50'
                  }`
                }
              >
                {({ isActive }) => (
                  <>
                    <Icon
                      className={`w-[18px] h-[18px] ${
                        isActive ? 'text-[var(--accent)]' : ''
                      }`}
                    />
                    <span>{label}</span>
                  </>
                )}
              </NavLink>
            ))}
          </nav>

          <div className="border-t border-[var(--border-subtle)] mx-2" />

          {/* Audiophile Tools */}
          <nav className="space-y-1">
            {toolsNav.map(({ to, label, icon: Icon }) => (
              <NavLink
                key={to}
                to={to}
                className={({ isActive }) =>
                  `flex items-center gap-3 px-3.5 py-2.5 rounded-[14px] text-sm font-semibold transition-all ${
                    isActive
                      ? 'bg-[var(--glass-pill-active)] text-[var(--text-primary)] shadow-sm'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--glass-pill-active)]/50'
                  }`
                }
              >
                {({ isActive }) => (
                  <>
                    <Icon
                      className={`w-[18px] h-[18px] ${
                        isActive ? 'text-[var(--accent)]' : ''
                      }`}
                    />
                    <span>{label}</span>
                  </>
                )}
              </NavLink>
            ))}
          </nav>
        </div>

        {/* Bottom System + Server Pill */}
        <div className="space-y-1.5 pt-3 border-t border-[var(--border-subtle)]">
          {systemNav.map(({ to, label, icon: Icon }) => (
            <NavLink
              key={to}
              to={to}
              className={({ isActive }) =>
                `flex items-center gap-3 px-3.5 py-2 rounded-[14px] text-sm font-semibold transition-all ${
                  isActive
                    ? 'bg-[var(--glass-pill-active)] text-[var(--text-primary)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--glass-pill-active)]/50'
                }`
              }
            >
              {({ isActive }) => (
                <>
                  <Icon
                    className={`w-[18px] h-[18px] ${
                      isActive ? 'text-[var(--accent)]' : ''
                    }`}
                  />
                  <span>{label}</span>
                </>
              )}
            </NavLink>
          ))}

          <div className="px-3.5 pt-1.5 flex items-center justify-between text-[11px] text-[var(--text-muted)]">
            <span className="inline-flex items-center gap-1.5 font-medium">
              <span
                className={`w-2 h-2 rounded-full ${
                  serverOnline ? 'bg-[#30D158]' : 'bg-[#FF9F0A]'
                }`}
              />
              {serverOnline ? t('settings.serverOnline') : t('settings.serverOffline')}
            </span>
            <span className="font-mono">v{APP_VERSION}</span>
          </div>
        </div>
      </aside>

      {/* MOBILE TOP GLASS HEADER */}
      <header className="lg:hidden fixed top-0 left-0 right-0 z-30 px-4 py-3 glass-surface flex items-center justify-between">
        <button
          type="button"
          onClick={() => navigate('/')}
          className="flex items-center gap-2.5"
        >
          <img
            src="/icons/rinoto-sidebar-72.png"
            alt="Rinoto"
            className="w-8 h-8 rounded-[9px]"
          />
          <span className="font-extrabold text-lg tracking-[-0.025em]">Rinoto</span>
        </button>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => navigate('/local')}
            className={`p-2 rounded-full ${
              location.pathname === '/local'
                ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                : 'text-[var(--text-secondary)]'
            }`}
            aria-label={t('nav.local')}
          >
            <HardDrive className="w-[18px] h-[18px]" />
          </button>
          <button
            type="button"
            onClick={() => navigate('/equalizer')}
            className={`p-2 rounded-full ${
              location.pathname === '/equalizer'
                ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                : 'text-[var(--text-secondary)]'
            }`}
            aria-label={t('nav.equalizer')}
          >
            <Sliders className="w-[18px] h-[18px]" />
          </button>
          <button
            type="button"
            onClick={() => navigate('/download')}
            className={`p-2 rounded-full ${
              location.pathname === '/download'
                ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                : 'text-[var(--text-secondary)]'
            }`}
            aria-label={t('nav.download')}
          >
            <Smartphone className="w-[18px] h-[18px]" />
          </button>
          <button
            type="button"
            onClick={() => navigate('/settings')}
            className={`p-2 rounded-full ${
              location.pathname === '/settings'
                ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                : 'text-[var(--text-secondary)]'
            }`}
            aria-label={t('nav.settings')}
          >
            <Settings className="w-[18px] h-[18px]" />
          </button>
        </div>
      </header>

      {/* MAIN CONTENT STAGE */}
      <main
        className={`flex-1 min-w-0 lg:pl-[256px] pt-[70px] lg:pt-6 transition-all ${
          sidePanel !== 'closed' ? 'xl:pr-[376px]' : ''
        } ${currentTrack ? 'pb-[168px] lg:pb-[116px]' : 'pb-[96px] lg:pb-10'}`}
      >
        <div className="max-w-[1320px] mx-auto px-4 sm:px-6 lg:px-8">
          {/* Inline Playback Error Banner */}
          {error && (
            <div className="mb-4 flex items-center justify-between gap-3 px-4 py-3 rounded-[16px] bg-[var(--error)]/15 border border-[var(--error)]/40 text-sm">
              <div className="flex items-center gap-2.5">
                <AlertTriangle className="w-4 h-4 text-[var(--error)] shrink-0" />
                <span>{error}</span>
              </div>
              <button
                type="button"
                onClick={clearError}
                className="p-1 rounded-full hover:bg-white/10"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
          )}

          {children}
        </div>
      </main>

      {/* DESKTOP EXPANDABLE SIDE QUEUE / LYRICS DRAWER */}
      {sidePanel !== 'closed' && (
        <aside className="hidden xl:flex fixed top-3 right-3 bottom-[106px] w-[356px] z-30 flex-col rounded-[26px] glass-surface p-4">
          <div className="flex items-center justify-between mb-3">
            <div className="inline-flex p-1 rounded-full bg-[var(--bg-surface-2)]">
              <button
                type="button"
                onClick={() => setSidePanel('queue')}
                className={`px-3 py-1 rounded-full text-xs font-bold ${
                  sidePanel === 'queue'
                    ? 'bg-[var(--accent)] text-[var(--on-accent)]'
                    : 'text-[var(--text-secondary)]'
                }`}
              >
                {t('player.queue')}
              </button>
              <button
                type="button"
                onClick={() => setSidePanel('lyrics')}
                className={`px-3 py-1 rounded-full text-xs font-bold ${
                  sidePanel === 'lyrics'
                    ? 'bg-[var(--accent)] text-[var(--on-accent)]'
                    : 'text-[var(--text-secondary)]'
                }`}
              >
                {t('player.lyrics')}
              </button>
            </div>
            <button
              type="button"
              onClick={() => setSidePanel('closed')}
              className="p-1.5 rounded-full hover:bg-[var(--glass-pill-active)]"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
          <div className="flex-1 min-h-0">
            {sidePanel === 'queue' ? <QueuePanel /> : <LyricsPanel />}
          </div>
        </aside>
      )}

      {/* MOBILE / ANDROID FLOATING LIQUID GLASS BOTTOM PILL TAB BAR */}
      <nav
        aria-label="Primary navigation"
        className="lg:hidden fixed bottom-3 left-3 right-3 z-40 h-[62px] rounded-full glass-elevated px-2 flex items-center justify-around"
      >
        {mainNav.map(({ to, label, icon: Icon }) => (
          <NavLink
            key={to}
            to={to}
            end={to === '/'}
            className={({ isActive }) =>
              `flex-1 flex flex-col items-center justify-center gap-0.5 py-1.5 rounded-full transition-all press-glyph ${
                isActive
                  ? 'bg-[var(--glass-pill-active)] text-[var(--accent)]'
                  : 'text-[var(--text-secondary)]'
              }`
            }
          >
            <Icon className="w-5 h-5" />
            <span className="text-[10px] font-bold tracking-[0.02em] leading-none">{label}</span>
          </NavLink>
        ))}
      </nav>

      {/* PERSISTENT PLAYER BAR & FULL-SCREEN NOW PLAYING */}
      <PlayerBar />
      <NowPlayingOverlay />

      {/* GLOBAL DSP / EQ MODAL (when triggered from PlayerBar outside NowPlaying) */}
      {eqModalOpen && !nowPlayingOpen && (
        <div
          className="fixed inset-0 z-[80] flex items-center justify-center p-4 bg-black/65 backdrop-blur-md"
          onClick={() => setEqModalOpen(false)}
        >
          <div
            className="w-full max-w-4xl max-h-[88vh] overflow-y-auto rounded-[28px] glass-elevated p-5 sm:p-6"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between pb-4 mb-4 border-b border-[var(--border-subtle)]">
              <h2 className="text-xl font-extrabold flex items-center gap-2">
                <Sliders className="w-5 h-5 text-[var(--accent)]" />
                {t('eq.title')} & Audio DSP
              </h2>
              <button
                type="button"
                onClick={() => setEqModalOpen(false)}
                className="p-2 rounded-full hover:bg-[var(--glass-pill-active)]"
              >
                <X className="w-5 h-5" />
              </button>
            </div>
            <EqualizerPanel />
          </div>
        </div>
      )}

      {/* GLOBAL DOWNLOAD APK MODAL */}
      {downloadModalOpen && (
        <div
          className="fixed inset-0 z-[82] flex items-center justify-center p-4 bg-black/70 backdrop-blur-md"
          onClick={() => setDownloadModalOpen(false)}
        >
          <div
            className="w-full max-w-5xl max-h-[90vh] overflow-y-auto rounded-[28px] glass-elevated p-5 sm:p-6"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between pb-4 mb-4 border-b border-[var(--border-subtle)]">
              <h2 className="text-lg font-bold flex items-center gap-2">
                <Smartphone className="w-5 h-5 text-[var(--accent)]" />
                {t('nav.download')}
              </h2>
              <button
                type="button"
                onClick={() => setDownloadModalOpen(false)}
                className="p-2 rounded-full hover:bg-[var(--glass-pill-active)]"
              >
                <X className="w-5 h-5" />
              </button>
            </div>
            <DownloadHubContent />
          </div>
        </div>
      )}

      <AddToPlaylistModal />
      <ToastContainer />
    </div>
  );
};
