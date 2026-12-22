// The build strip's line of words: what is wrong or what a thing costs, and, the first few times
// a tool is picked, how to use it.

const SETTING = 'sim-game-taught';
/** A tool explains itself this many times. */
const LESSONS = 3;

export class HintLine {
  /** Not a live region: it can change with every cursor move. */
  readonly el: HTMLElement;
  private readonly picks: Record<string, number>;
  private teaching = true;

  constructor(el: HTMLElement) {
    this.el = el;
    this.picks = readPicks();
  }

  /** A tool was picked: `name` is what its lessons are counted by. */
  picked(name: string) {
    const n = this.picks[name] ?? 0;
    this.teaching = n < LESSONS;
    if (!this.teaching) return;
    this.picks[name] = n + 1;
    try {
      localStorage.setItem(SETTING, JSON.stringify(this.picks));
    } catch {
      // Without storage it is counted until the page closes.
    }
  }

  /** Says `news`, then `how` while the tool in use is still being learnt. */
  say(news: string, how = '') {
    const text = [news, this.teaching ? how : ''].filter(Boolean).join(' ');
    if (this.el.textContent !== text) this.el.textContent = text;
  }

  clear() {
    this.say('');
  }

  get empty() {
    return !this.el.textContent;
  }
}

function readPicks(): Record<string, number> {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(SETTING) ?? '{}');
    return saved && typeof saved === 'object' ? (saved as Record<string, number>) : {};
  } catch {
    return {};
  }
}
