// The build strip's line of words: what is wrong or what a thing costs, and, the first few times
// a tool is used, how to use it.

const SETTING = 'sim-game-taught';
/** A tool explains itself for this many uses; only looking at it does not count. */
const LESSONS = 3;

export class HintLine {
  /** Not a live region: it can change with every cursor move. */
  readonly el: HTMLElement;
  private readonly used: Record<string, number>;
  /** The lesson being given, until it counts. */
  private lesson: string | null = null;
  private teaching = true;

  constructor(el: HTMLElement) {
    this.el = el;
    this.used = readUsed();
  }

  /** A tool was picked: `name` is what its lessons are counted by. */
  picked(name: string) {
    this.lesson = name;
    this.teaching = (this.used[name] ?? 0) < LESSONS;
  }

  /** The tool in hand did something to the map, so this lesson counts: once per pick. */
  learnt() {
    const name = this.lesson;
    if (name === null) return;
    this.lesson = null;
    this.used[name] = (this.used[name] ?? 0) + 1;
    try {
      localStorage.setItem(SETTING, JSON.stringify(this.used));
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

function readUsed(): Record<string, number> {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(SETTING) ?? '{}');
    return saved && typeof saved === 'object' ? (saved as Record<string, number>) : {};
  } catch {
    return {};
  }
}
