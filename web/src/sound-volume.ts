// Levels are remembered per browser, independently of the main mute switch.
const groups = ['interactions', 'ambience', 'vehicles', 'music'] as const;
export type Group = (typeof groups)[number];
export type Channels = Record<Group, GainNode>;

export class Volume {
  private values = { interactions: 80, ambience: 80, vehicles: 80, music: 45 };
  private channels?: Channels;

  constructor() {
    for (const group of groups) {
      const key = `volume-${group}`;
      const saved = localStorage.getItem(key);
      if (saved !== null && Number(saved) >= 0 && Number(saved) <= 100)
        this.values[group] = Number(saved);
      const input = document.getElementById(key) as HTMLInputElement | null;
      if (!input) continue;
      input.value = String(this.values[group]);
      const words = document.getElementById(`${key}-value`);
      const show = () => {
        if (words) words.textContent = this.values[group] ? `${this.values[group]}%` : 'Off';
      };
      show();
      input.oninput = () => {
        this.values[group] = input.valueAsNumber;
        show();
        localStorage.setItem(key, input.value);
        const node = this.channels?.[group];
        if (node) node.gain.setTargetAtTime(this.gain(group), node.context.currentTime, 0.018);
      };
    }
  }

  // The default setting keeps the original click level. Leave a little room above it.
  private gain(group: Group) {
    return (this.values[group] / 80) ** 2;
  }

  get musicEnabled() {
    return this.values.music > 0;
  }

  connect(ctx: AudioContext, master: GainNode): Channels {
    const channel = (group: Group) => {
      const node = ctx.createGain();
      node.gain.value = this.gain(group);
      node.connect(master);
      return node;
    };
    this.channels = {
      interactions: channel('interactions'),
      ambience: channel('ambience'),
      vehicles: channel('vehicles'),
      music: channel('music'),
    };
    return this.channels;
  }
}
