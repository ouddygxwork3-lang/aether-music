import { api } from '../api/client';
import type { Track } from '../types/api';

const COUNTS_AFTER_SEC = 12;
/** Saved on the way too, because closing the tab or the app gives no chance to do it at the end. */
const SAVE_EVERY_SEC = 30;

/** One play of one song: adds up the time it really played and keeps its history entry right. */
export class Listen {
  private seconds = 0;
  private savedSeconds = 0;
  private position = 0;
  private at = performance.now();
  private entryId: Promise<number | null> | null = null;

  constructor(
    private track: Track,
    private record: (track: Track, playedMs: number) => Promise<number | null>
  ) {}

  tick(position: number, playing: boolean, rate: number) {
    const now = performance.now();
    const moved = (position - this.position) / rate;
    const elapsed = (now - this.at) / 1000;
    // Skipping ahead moves the position further than the clock.
    if (playing && moved > 0) this.seconds += Math.min(moved, elapsed + 0.5);
    this.position = position;
    this.at = now;
    if (!this.entryId || this.seconds - this.savedSeconds >= SAVE_EVERY_SEC) this.save();
  }

  save() {
    if (this.seconds < COUNTS_AFTER_SEC || this.seconds === this.savedSeconds) return;
    this.savedSeconds = this.seconds;
    const playedMs = Math.round(this.seconds * 1000);
    if (!this.entryId) {
      this.entryId = this.record(this.track, playedMs);
      return;
    }
    void this.entryId
      .then((id) => (id === null ? undefined : api.updateHistoryEntry(id, playedMs)))
      .catch(() => undefined);
  }
}
