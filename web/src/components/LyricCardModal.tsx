import React, { useEffect, useRef, useState } from 'react';
import { X, Download, Check, Sparkles } from 'lucide-react';
import type { LyricLine, SwirlPalette, Track } from '../types/api';
import { artworkProxyUrl } from '../api/client';
import { useSettings } from '../store/SettingsContext';
import { useLibrary } from '../store/LibraryContext';

interface LyricCardModalProps {
  open: boolean;
  onClose: () => void;
  track: Track;
  lines: LyricLine[];
  translatedLines?: string[] | null;
  palette: SwirlPalette;
  initialLineIndex: number;
}

function wrapText(
  ctx: CanvasRenderingContext2D,
  text: string,
  maxWidth: number
): string[] {
  const words = text.split(/\s+/);
  const result: string[] = [];
  let current = '';

  for (const word of words) {
    const candidate = current ? `${current} ${word}` : word;
    if (ctx.measureText(candidate).width <= maxWidth) {
      current = candidate;
    } else {
      if (current) result.push(current);
      // Handle Thai / CJK long strings without spaces by slicing characters
      if (ctx.measureText(word).width > maxWidth) {
        let chunk = '';
        for (const ch of Array.from(word)) {
          if (ctx.measureText(chunk + ch).width > maxWidth && chunk) {
            result.push(chunk);
            chunk = ch;
          } else {
            chunk += ch;
          }
        }
        current = chunk;
      } else {
        current = word;
      }
    }
  }
  if (current) result.push(current);
  return result;
}

export const LyricCardModal: React.FC<LyricCardModalProps> = ({
  open,
  onClose,
  track,
  lines,
  translatedLines,
  palette,
  initialLineIndex,
}) => {
  const { t } = useSettings();
  const { showToast } = useLibrary();
  const [selected, setSelected] = useState<number[]>([]);
  const [rendering, setRendering] = useState(false);
  const previewCanvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const valid = lines
      .map((l, i) => ({ l, i }))
      .filter(({ l }) => l.text.trim().length > 0 && !l.isGap);
    const start = Math.max(0, initialLineIndex);
    const picked: number[] = [];
    for (const { i } of valid) {
      if (i >= start && picked.length < 3) picked.push(i);
    }
    if (picked.length === 0 && valid.length > 0) {
      picked.push(...valid.slice(0, 3).map((v) => v.i));
    }
    setSelected(picked);
  }, [open, initialLineIndex, lines]);

  const toggleIndex = (idx: number) => {
    setSelected((prev) => {
      if (prev.includes(idx)) {
        return prev.length > 1 ? prev.filter((i) => i !== idx) : prev;
      }
      if (prev.length >= 5) return prev;
      return [...prev, idx].sort((a, b) => a - b);
    });
  };

  const renderCardToCanvas = async (canvas: HTMLCanvasElement, scale = 1) => {
    const W = 1080 * scale;
    const H = 1350 * scale;
    canvas.width = W;
    canvas.height = H;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    ctx.save();
    ctx.scale(scale, scale);

    const [c0, c1, c2, c3] = palette.swirlColors;

    // Rich Liquid Glass OKLCH gradient backdrop
    const bgGrad = ctx.createLinearGradient(0, 0, 1080, 1350);
    bgGrad.addColorStop(0, c0);
    bgGrad.addColorStop(0.55, c3);
    bgGrad.addColorStop(1, '#07070A');
    ctx.fillStyle = bgGrad;
    ctx.fillRect(0, 0, 1080, 1350);

    // Organic glowing orbs
    const orb1 = ctx.createRadialGradient(220, 260, 20, 220, 260, 560);
    orb1.addColorStop(0, `${c1}B8`);
    orb1.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = orb1;
    ctx.fillRect(0, 0, 1080, 1350);

    const orb2 = ctx.createRadialGradient(860, 960, 20, 860, 960, 520);
    orb2.addColorStop(0, `${c2}99`);
    orb2.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = orb2;
    ctx.fillRect(0, 0, 1080, 1350);

    // Frosted Glass Container
    ctx.fillStyle = 'rgba(18, 18, 24, 0.44)';
    ctx.beginPath();
    ctx.roundRect(72, 72, 936, 1206, 56);
    ctx.fill();
    ctx.lineWidth = 2;
    ctx.strokeStyle = 'rgba(255,255,255,0.22)';
    ctx.stroke();

    // Cover Artwork
    const artX = 132;
    const artY = 132;
    const artSize = 148;
    const artUrl = artworkProxyUrl(track.thumbnailUrl, 480);
    if (artUrl) {
      await new Promise<void>((resolve) => {
        const img = new Image();
        img.crossOrigin = 'anonymous';
        img.onload = () => {
          ctx.save();
          ctx.beginPath();
          ctx.roundRect(artX, artY, artSize, artSize, 28);
          ctx.clip();
          ctx.drawImage(img, artX, artY, artSize, artSize);
          ctx.restore();
          ctx.lineWidth = 2;
          ctx.strokeStyle = 'rgba(255,255,255,0.25)';
          ctx.beginPath();
          ctx.roundRect(artX, artY, artSize, artSize, 28);
          ctx.stroke();
          resolve();
        };
        img.onerror = () => resolve();
        img.src = artUrl;
      });
    }

    // Track Title & Artist
    ctx.fillStyle = '#FFFFFF';
    ctx.font = '700 40px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
    const titleLines = wrapText(ctx, track.title, 620).slice(0, 2);
    titleLines.forEach((tl, idx) => {
      ctx.fillText(tl, 314, 195 + idx * 48);
    });
    ctx.fillStyle = 'rgba(255,255,255,0.72)';
    ctx.font = '500 30px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
    ctx.fillText(track.artist.slice(0, 44), 314, 195 + titleLines.length * 48 + 8);

    // Selected Lyric Lines
    let curY = 390;
    const maxLyricY = 1110;
    for (const idx of selected) {
      const line = lines[idx];
      if (!line) continue;
      ctx.fillStyle = '#FFFFFF';
      ctx.font = '800 54px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
      const wrapped = wrapText(ctx, line.text, 816);
      for (const wl of wrapped) {
        if (curY > maxLyricY) break;
        ctx.fillText(wl, 132, curY);
        curY += 70;
      }
      const tr = translatedLines?.[idx];
      if (tr && tr.trim().length > 0 && curY < maxLyricY) {
        ctx.fillStyle = palette.playerTextTint || 'rgba(255,255,255,0.78)';
        ctx.font = '500 32px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
        const wrappedTr = wrapText(ctx, tr, 816);
        for (const wtr of wrappedTr) {
          if (curY > maxLyricY) break;
          ctx.fillText(wtr, 132, curY);
          curY += 44;
        }
      }
      curY += 28;
    }

    // Footer Aether Watermark
    ctx.fillStyle = 'rgba(255,255,255,0.18)';
    ctx.fillRect(132, 1152, 816, 1.5);
    ctx.fillStyle = '#FFFFFF';
    ctx.font = '800 32px "Plus Jakarta Sans Variable", sans-serif';
    ctx.fillText('AETHER', 132, 1216);
    ctx.fillStyle = 'rgba(255,255,255,0.62)';
    ctx.font = '500 24px "Plus Jakarta Sans Variable", sans-serif';
    ctx.fillText('Liquid Glass Music Player', 282, 1214);

    ctx.restore();
  };

  useEffect(() => {
    if (!open || !previewCanvasRef.current) return;
    void renderCardToCanvas(previewCanvasRef.current, 0.4);
  }, [open, selected, track, palette, translatedLines]);

  if (!open) return null;

  const handleDownload = async () => {
    setRendering(true);
    try {
      const exportCanvas = document.createElement('canvas');
      await renderCardToCanvas(exportCanvas, 1);
      const blob = await new Promise<Blob | null>((resolve) =>
        exportCanvas.toBlob((b) => resolve(b), 'image/png', 1)
      );
      if (!blob) throw new Error('PNG render failed');
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      const safeName = `${track.artist}-${track.title}`.replace(/[^a-zA-Z0-9\u0E00-\u0E7F-_]+/g, '_');
      a.href = url;
      a.download = `Aether-Lyrics-${safeName.slice(0, 48)}.png`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1500);
      showToast(t('player.downloadCard'), 'success');
    } catch {
      showToast('Failed to export lyric card', 'error');
    } finally {
      setRendering(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-[90] flex items-center justify-center p-4 bg-black/75 backdrop-blur-md"
      onClick={onClose}
    >
      <div
        className="w-full max-w-4xl max-h-[90vh] rounded-[28px] glass-elevated overflow-hidden flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between px-6 py-4 border-b border-[var(--border-subtle)]">
          <div className="flex items-center gap-2.5">
            <Sparkles className="w-5 h-5 text-[var(--accent)]" />
            <div>
              <h3 className="font-bold text-base">{t('player.shareLyrics')}</h3>
              <p className="text-xs text-[var(--text-secondary)]">{t('player.shareLyricsHint')}</p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-2 rounded-full hover:bg-[var(--glass-pill-active)]"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto grid grid-cols-1 md:grid-cols-2 gap-6 p-6">
          {/* Line selector */}
          <div className="space-y-2 max-h-[420px] overflow-y-auto pr-1">
            {lines.map((line, idx) => {
              if (!line.text.trim() || line.isGap) return null;
              const isPicked = selected.includes(idx);
              return (
                <button
                  key={idx}
                  type="button"
                  onClick={() => toggleIndex(idx)}
                  className={`w-full flex items-start gap-3 p-3 rounded-[14px] text-left transition-all ${
                    isPicked
                      ? 'bg-[var(--accent-soft)] border border-[var(--accent)]/60'
                      : 'bg-[var(--bg-surface-2)]/60 border border-transparent hover:bg-[var(--bg-surface-2)]'
                  }`}
                >
                  <span
                    className={`mt-0.5 w-5 h-5 rounded-full flex items-center justify-center shrink-0 ${
                      isPicked
                        ? 'bg-[var(--accent)] text-white'
                        : 'border border-[var(--text-muted)]'
                    }`}
                  >
                    {isPicked && <Check className="w-3 h-3" />}
                  </span>
                  <div className="min-w-0">
                    <p className="text-sm font-semibold leading-snug">{line.text}</p>
                    {translatedLines?.[idx] && (
                      <p className="text-xs text-[var(--text-secondary)] mt-0.5">
                        {translatedLines[idx]}
                      </p>
                    )}
                  </div>
                </button>
              );
            })}
          </div>

          {/* Live PNG preview */}
          <div className="flex flex-col items-center justify-between gap-4">
            <canvas
              ref={previewCanvasRef}
              className="w-full max-w-[300px] aspect-[4/5] rounded-[22px] shadow-2xl border border-white/15"
            />
            <button
              type="button"
              disabled={rendering || selected.length === 0}
              onClick={() => void handleDownload()}
              className="w-full max-w-[300px] inline-flex items-center justify-center gap-2 py-3 px-5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] font-bold text-sm shadow-lg hover:brightness-110 disabled:opacity-50 press-card"
            >
              <Download className="w-4 h-4" />
              <span>{rendering ? t('common.loading') : t('player.downloadCard')}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
