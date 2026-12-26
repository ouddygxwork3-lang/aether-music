export function formatDuration(msOrSec: number, isSeconds = false): string {
  const totalSec = Math.max(0, Math.floor(isSeconds ? msOrSec : msOrSec / 1000));
  const hrs = Math.floor(totalSec / 3600);
  const mins = Math.floor((totalSec % 3600) / 60);
  const secs = totalSec % 60;
  if (hrs > 0) {
    return `${hrs}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  }
  return `${mins}:${String(secs).padStart(2, '0')}`;
}

export function formatBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB'];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}

export function formatMinutes(ms: number): string {
  const mins = Math.round(ms / 60000);
  return mins.toLocaleString();
}

/** An hour of the day in UTC, as the user's own clock shows it. */
export function formatUtcHour(hour: number, lang: 'th' | 'en'): string {
  const time = new Date();
  time.setUTCHours(hour, 0, 0, 0);
  return time.toLocaleTimeString(lang === 'th' ? 'th-TH' : 'en-US', {
    hour: 'numeric',
    minute: '2-digit',
  });
}

export function getTimeGreetingKey():
  | 'home.greeting.morning'
  | 'home.greeting.afternoon'
  | 'home.greeting.evening'
  | 'home.greeting.night' {
  const hr = new Date().getHours();
  if (hr >= 5 && hr < 12) return 'home.greeting.morning';
  if (hr >= 12 && hr < 17) return 'home.greeting.afternoon';
  if (hr >= 17 && hr < 22) return 'home.greeting.evening';
  return 'home.greeting.night';
}

export function formatRelativeDate(iso: string, lang: 'th' | 'en'): string {
  try {
    const d = new Date(iso);
    const diffSec = Math.floor((Date.now() - d.getTime()) / 1000);
    if (diffSec < 60) return lang === 'th' ? 'เมื่อสักครู่' : 'Just now';
    if (diffSec < 3600) {
      const m = Math.floor(diffSec / 60);
      return lang === 'th' ? `${m} นาทีที่แล้ว` : `${m}m ago`;
    }
    if (diffSec < 86400) {
      const h = Math.floor(diffSec / 3600);
      return lang === 'th' ? `${h} ชม. ที่แล้ว` : `${h}h ago`;
    }
    return d.toLocaleDateString(lang === 'th' ? 'th-TH' : 'en-US', {
      month: 'short',
      day: 'numeric',
    });
  } catch {
    return '';
  }
}
