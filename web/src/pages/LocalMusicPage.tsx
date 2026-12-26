import React, { useRef, useState } from 'react';
import { Upload, HardDrive, Play, Shuffle, Loader2, Disc3 } from 'lucide-react';
import { useLibrary } from '../store/LibraryContext';
import { usePlayer } from '../store/PlayerContext';
import { useSettings } from '../store/SettingsContext';
import { TrackRow } from '../components/TrackRow';
import { formatBytes } from '../lib/format';

export const LocalMusicPage: React.FC = () => {
  const { localTracks, uploadLocalFiles, deleteLocalTrack, showToast } = useLibrary();
  const { playTrack } = usePlayer();
  const { t } = useSettings();

  const [dragOver, setDragOver] = useState(false);
  const [uploading, setUploading] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const handleFiles = async (fileList: FileList | File[]) => {
    const files = Array.from(fileList);
    if (files.length === 0) return;
    setUploading(true);
    try {
      const added = await uploadLocalFiles(files);
      showToast(`Imported ${added.length} local track(s)`, 'success');
    } catch (err) {
      showToast(err instanceof Error ? err.message : 'Upload failed', 'error');
    } finally {
      setUploading(false);
    }
  };

  const tracks = localTracks.map((r) => r.track);

  return (
    <div className="space-y-7 pb-8">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-xs font-bold uppercase tracking-[0.1em] text-[var(--accent)] mb-1">
            Lofty Metadata & Lossless Engine
          </p>
          <h1 className="text-3xl sm:text-[34px] font-extrabold tracking-[-0.025em] flex items-center gap-3">
            <HardDrive className="w-8 h-8 text-[var(--accent)]" />
            {t('local.title')}
          </h1>
        </div>

        {tracks.length > 0 && (
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void playTrack(tracks[0], tracks, 0)}
              className="inline-flex items-center gap-2 px-5 py-2.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-sm font-bold shadow press-card"
            >
              <Play className="w-4 h-4 fill-current" />
              <span>{t('player.playAll')}</span>
            </button>
            <button
              type="button"
              onClick={() => {
                const sh = [...tracks].sort(() => Math.random() - 0.5);
                void playTrack(sh[0], sh, 0);
              }}
              className="inline-flex items-center gap-2 px-4 py-2.5 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-sm font-semibold press-card"
            >
              <Shuffle className="w-4 h-4" />
              <span>{t('player.shuffle')}</span>
            </button>
          </div>
        )}
      </div>

      {/* Liquid Glass Drag-and-Drop Uploader */}
      <div
        onDragOver={(e) => {
          e.preventDefault();
          setDragOver(true);
        }}
        onDragLeave={() => setDragOver(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDragOver(false);
          if (e.dataTransfer.files?.length) {
            void handleFiles(e.dataTransfer.files);
          }
        }}
        onClick={() => !uploading && fileInputRef.current?.click()}
        className={`relative rounded-[26px] border-2 border-dashed p-8 sm:p-12 text-center cursor-pointer transition-all ${
          dragOver
            ? 'border-[var(--accent)] bg-[var(--accent-soft)] scale-[1.01]'
            : 'border-[var(--border-subtle)] glass-surface hover:border-[var(--accent)]/60'
        }`}
      >
        <input
          ref={fileInputRef}
          type="file"
          multiple
          accept=".mp3,.flac,.wav,.ogg,.opus,.m4a,audio/*"
          onChange={(e) => {
            if (e.target.files) void handleFiles(e.target.files);
            e.target.value = '';
          }}
          className="hidden"
        />

        <div className="flex flex-col items-center gap-3">
          <div className="w-16 h-16 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center">
            {uploading ? (
              <Loader2 className="w-8 h-8 animate-spin" />
            ) : (
              <Upload className="w-8 h-8" />
            )}
          </div>
          <p className="text-lg font-bold">
            {uploading ? t('local.uploading') : t('local.uploadPrompt')}
          </p>
          <p className="text-xs sm:text-sm text-[var(--text-secondary)]">
            {t('local.supported')}
          </p>
          {!uploading && (
            <span className="mt-2 inline-flex items-center gap-2 px-5 py-2.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-xs font-bold shadow-lg">
              {t('local.selectFiles')}
            </span>
          )}
        </div>
      </div>

      {/* Uploaded Local Tracks List */}
      {localTracks.length === 0 ? (
        <div className="py-12 flex flex-col items-center text-center text-[var(--text-muted)] gap-2">
          <Disc3 className="w-10 h-10 opacity-50" />
          <p className="text-sm">{t('local.empty')}</p>
        </div>
      ) : (
        <div className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-2 sm:p-3 space-y-0.5">
          {localTracks.map((rec, i) => (
            <TrackRow
              key={rec.id}
              track={rec.track}
              index={i}
              showIndex
              extraMeta={[
                rec.sampleRate ? `${(rec.sampleRate / 1000).toFixed(1)} kHz` : null,
                rec.channels ? `${rec.channels}ch` : null,
                rec.bitrateKbps ? `${rec.bitrateKbps} kbps` : null,
                formatBytes(rec.fileSizeBytes),
              ]
                .filter(Boolean)
                .join(' · ')}
              onPlay={() => void playTrack(rec.track, tracks, i)}
              onRemove={() => void deleteLocalTrack(rec.id)}
            />
          ))}
        </div>
      )}
    </div>
  );
};
