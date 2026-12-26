import React, { useState } from 'react';
import { Music } from 'lucide-react';
import { displayArtworkUrl } from '../api/client';

interface ArtworkImageProps {
  src: string | null | undefined;
  alt: string;
  sizeHint?: 160 | 480 | 720 | 1200;
  className?: string;
  rounded?: 'xs' | 'sm' | 'md' | 'lg' | 'full';
  priority?: boolean;
}

const RADIUS_CLASS = {
  xs: 'rounded-[8px]',
  sm: 'rounded-[12px]',
  md: 'rounded-[16px]',
  lg: 'rounded-[20px]',
  full: 'rounded-full',
};

export const ArtworkImage: React.FC<ArtworkImageProps> = ({
  src,
  alt,
  sizeHint = 480,
  className = '',
  rounded = 'sm',
  priority = false,
}) => {
  const proxied = displayArtworkUrl(src, sizeHint);

  return (
    <div
      className={`relative overflow-hidden bg-[var(--bg-surface-2)] shrink-0 select-none ${RADIUS_CLASS[rounded]} ${className}`}
      style={{
        boxShadow: 'inset 0 0 0 0.5px rgba(255,255,255,0.12)',
      }}
    >
      {/* The key gives each URL its own failed/loaded state. */}
      <Cover key={proxied} url={proxied} alt={alt} priority={priority} />
    </div>
  );
};

const Cover: React.FC<{ url: string | null; alt: string; priority: boolean }> = ({
  url,
  alt,
  priority,
}) => {
  const [failed, setFailed] = useState(false);
  const [loaded, setLoaded] = useState(false);

  if (!url || failed) {
    return (
      <div className="w-full h-full flex items-center justify-center bg-gradient-to-br from-[var(--accent-soft)] via-[var(--bg-surface-2)] to-[var(--bg-surface)]">
        <Music className="w-2/5 h-2/5 text-[var(--text-muted)] opacity-70" />
      </div>
    );
  }
  return (
    <img
      src={url}
      alt={alt}
      loading={priority ? 'eager' : 'lazy'}
      decoding="async"
      onLoad={() => setLoaded(true)}
      onError={() => setFailed(true)}
      className={`w-full h-full object-cover transition-opacity duration-300 ${
        loaded ? 'opacity-100' : 'opacity-0'
      }`}
    />
  );
};
