// A listening preference only. The city does not simulate precipitation.
const modes = ['auto', 'clear', 'wind', 'rain', 'storm'] as const;
type Mode = (typeof modes)[number];
const key = 'weather-sound';

export class WeatherSound {
  private mode: Mode = 'auto';
  private clock?: number;

  constructor() {
    const saved = localStorage.getItem(key);
    this.mode = modes.find((value) => value === saved) ?? 'auto';
    const select = document.getElementById(key) as HTMLSelectElement | null;
    if (select) {
      select.value = this.mode;
      select.onchange = () => {
        this.mode = select.value as Mode;
        localStorage.setItem(key, this.mode);
      };
    }
  }

  time(day: number, seconds: number) {
    this.clock = day * 24 + seconds / 3600;
  }

  mix() {
    // Slow fronts drift through over several game hours. Pause holds the current conditions.
    const h = this.clock;
    const front =
      h === undefined ? 0 : 0.35 + 0.39 * Math.sin(h * 0.62) + 0.28 * Math.sin(h * 0.257 + 1);
    const intensity =
      this.mode === 'auto' ? front : { clear: 0, wind: 0.46, rain: 0.79, storm: 1 }[this.mode];
    const clamp = (n: number) => Math.max(0, Math.min(1, n));
    return {
      wind: clamp((intensity - 0.16) * 3),
      rain: clamp((intensity - 0.56) * 4),
      storm: intensity > 0.88,
    };
  }
}
