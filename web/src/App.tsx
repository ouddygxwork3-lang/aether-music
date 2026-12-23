import React from 'react';
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { SettingsProvider } from './store/SettingsContext';
import { LibraryProvider } from './store/LibraryContext';
import { PlayerProvider } from './store/PlayerContext';
import { AppShell } from './components/AppShell';
import { HomePage } from './pages/HomePage';
import { ExplorePage } from './pages/ExplorePage';
import { SearchPage } from './pages/SearchPage';
import { LibraryPage } from './pages/LibraryPage';
import { BrowsePage } from './pages/BrowsePage';
import { PlaylistDetailPage } from './pages/PlaylistDetailPage';
import { LocalMusicPage } from './pages/LocalMusicPage';
import { EqualizerPage } from './pages/EqualizerPage';
import { ReplayPage } from './pages/ReplayPage';
import { SettingsPage } from './pages/SettingsPage';
import { DownloadPage } from './pages/DownloadPage';
import { LoginPage } from './pages/LoginPage';

const MainApp: React.FC = () => {
  return (
    <LibraryProvider>
      <PlayerProvider>
        <AppShell>
          <Routes>
            <Route path="/" element={<HomePage />} />
            <Route path="/explore" element={<ExplorePage />} />
            <Route path="/search" element={<SearchPage />} />
            <Route path="/library" element={<LibraryPage />} />
            <Route path="/browse/:browseId" element={<BrowsePage />} />
            <Route path="/playlist/:id" element={<PlaylistDetailPage />} />
            <Route path="/local" element={<LocalMusicPage />} />
            <Route path="/equalizer" element={<EqualizerPage />} />
            <Route path="/replay" element={<ReplayPage />} />
            <Route path="/settings" element={<SettingsPage />} />
            <Route path="/download" element={<DownloadPage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Routes>
        </AppShell>
      </PlayerProvider>
    </LibraryProvider>
  );
};

export const App: React.FC = () => {
  return (
    <BrowserRouter>
      <SettingsProvider>
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route path="*" element={<MainApp />} />
        </Routes>
      </SettingsProvider>
    </BrowserRouter>
  );
};

export default App;
