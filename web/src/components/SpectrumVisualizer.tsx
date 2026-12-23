import React, { useEffect, useRef } from 'react';
import { audioEngine } from '../audio/engine';
import { isAppVisible, subscribeAppVisibility } from '../bridge/android';
import { useSettings } from '../store/SettingsContext';

interface SpectrumVisualizerProps {
  bars?: number;
  height?: number;
  accentColor?: string;
  className?: string;
}

export const SpectrumVisualizer: React.FC<SpectrumVisualizerProps> = ({
  bars = 44,
  height = 110,
  accentColor,
  className = '',
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const { settings } = useSettings();

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const smoothed = new Float32Array(bars);
    const peaks = new Float32Array(bars);
    let rafId = 0;
    let disposed = false;

    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const w = canvas.clientWidth || 320;
      const h = height;
      canvas.width = Math.floor(w * dpr);
      canvas.height = Math.floor(h * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(canvas);

    const draw = () => {
      if (disposed) return;
      rafId = 0;

      if (!isAppVisible()) {
        return;
      }

      const w = canvas.clientWidth || 320;
      const h = height;
      ctx.clearRect(0, 0, w, h);

      const raw = audioEngine.getSpectrumBars(bars);
      const cssAccent =
        accentColor ||
        getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() ||
        '#FA243C';

      const gap = 3;
      const barW = Math.max(2, (w - gap * (bars - 1)) / bars);

      const grad = ctx.createLinearGradient(0, h, 0, 0);
      grad.addColorStop(0, `${cssAccent}55`);
      grad.addColorStop(0.55, cssAccent);
      grad.addColorStop(1, '#FFFFFF');

      for (let i = 0; i < bars; i++) {
        const target = raw[i] ?? 0;
        const speed = target > smoothed[i] ? 0.36 : 0.14;
        smoothed[i] += (target - smoothed[i]) * speed;
        if (smoothed[i] > peaks[i]) {
          peaks[i] = smoothed[i];
        } else {
          peaks[i] = Math.max(smoothed[i], peaks[i] - 0.012);
        }

        const val = Math.max(0.03, smoothed[i]);
        const bh = val * (h - 10);
        const x = i * (barW + gap);
        const y = h - bh;

        ctx.fillStyle = grad;
        ctx.beginPath();
        const r = Math.min(barW / 2, 4);
        ctx.roundRect(x, y, barW, bh, [r, r, 1, 1]);
        ctx.fill();

        // Subtle floating peak cap
        if (peaks[i] > 0.06) {
          const py = h - peaks[i] * (h - 10) - 3;
          ctx.fillStyle = 'rgba(255,255,255,0.75)';
          ctx.fillRect(x, Math.max(1, py), barW, 2);
        }
      }

      if (!settings.reduceMotion && isAppVisible()) {
        rafId = requestAnimationFrame(draw);
      }
    };

    const unsubscribeVisibility = subscribeAppVisibility((visible) => {
      if (visible && !disposed && !settings.reduceMotion && rafId === 0) {
        rafId = requestAnimationFrame(draw);
      }
    });

    if (isAppVisible()) {
      rafId = requestAnimationFrame(draw);
    }

    return () => {
      disposed = true;
      unsubscribeVisibility();
      if (rafId) cancelAnimationFrame(rafId);
      ro.disconnect();
    };
  }, [bars, height, accentColor, settings.reduceMotion]);

  return (
    <canvas
      ref={canvasRef}
      style={{ height }}
      className={`w-full block ${className}`}
    />
  );
};
