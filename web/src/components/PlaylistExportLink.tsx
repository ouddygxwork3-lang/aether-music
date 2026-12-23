import React from 'react';
import { api } from '../api/client';
import { isAndroidNative } from '../bridge/android';
import { saveInApp } from '../lib/saveFile';
import { useLibrary } from '../store/LibraryContext';
import { useSettings } from '../store/SettingsContext';
import type { PlaylistSummary } from '../types/api';

const EXTENSIONS = { json: 'aether.json', m3u8: 'm3u8' } as const;

interface PlaylistExportLinkProps {
  playlist: Pick<PlaylistSummary, 'id' | 'name'>;
  format: keyof typeof EXTENSIONS;
  className?: string;
  children: React.ReactNode;
}

/** A plain download link in a browser. The Android WebView ignores those, so the app saves the file itself. */
export const PlaylistExportLink: React.FC<PlaylistExportLinkProps> = ({
  playlist,
  format,
  className,
  children,
}) => {
  const { t } = useSettings();
  const { showToast } = useLibrary();

  const handleClick = async (e: React.MouseEvent) => {
    if (!isAndroidNative()) return;
    e.preventDefault();
    try {
      const blob = await api.exportPlaylist(playlist.id, format);
      // The server's own file name replaces every Thai letter with "_".
      const name = Array.from(playlist.name).slice(0, 80).join('');
      await saveInApp(blob, `${name}.${EXTENSIONS[format]}`, (key, tone) => showToast(t(key), tone));
    } catch {
      showToast(t('file.failed'), 'error');
    }
  };

  return (
    <a
      href={api.getPlaylistExportUrl(playlist.id, format)}
      download
      onClick={(e) => void handleClick(e)}
      className={className}
    >
      {children}
    </a>
  );
};
