// The ☰ menu: a sign in the middle of the window with a page each for the town, a new one, the
// settings and the controls. The town runs on behind it, so sound can be heard while it is set.
import { CityControls } from '../city-controls';
import type { CityStatus, FromWorker, Stats, ToWorker } from '../protocol';
import { asker } from './ask';
import { DaylightSetting } from './daylight-setting';
import { clockText, fmt } from './figures';
import { keyList } from './key-list';
import { NewTown } from './new-town';
import type { Popovers } from './popover';
import { put } from './signs';

type ForMenu = Extract<FromWorker, { type: 'cityFile' | 'commandLog' }>;
type Lookup = (id: string) => HTMLElement;

const PAGES = ['town', 'new', 'settings', 'controls'] as const;
type Page = (typeof PAGES)[number];

/** Keys that still reach the game: pause, speeds, sound and frame timings. */
const PASSED_ON = [' ', '1', '2', '3', 'n', 'N', '`'];
const STEPS: Record<string, number> = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };

export class GameMenu {
  private readonly city: CityControls;
  private readonly newTown: NewTown;
  private readonly byId: Lookup;
  private readonly popovers: Popovers;
  private readonly panel: HTMLElement;
  private name = 'your town';
  private people = 0;
  private page: Page = 'town';
  /** The town in play could be opened, so a new one would replace something. */
  private ready = false;

  constructor(
    byId: Lookup,
    popovers: Popovers,
    send: (msg: ToWorker) => void,
    lighting: { holdDay(on: boolean): void },
    dev: boolean,
  ) {
    this.byId = byId;
    this.popovers = popovers;
    this.panel = byId('menu');
    const ask = asker(byId);
    this.city = new CityControls(send, byId, ask, dev);
    this.newTown = new NewTown(
      byId,
      send,
      async () =>
        !this.ready ||
        this.people === 0 ||
        ask({
          title: `Leave ${this.name}?`,
          about: `The new town replaces ${this.name} and its save, with ${this.crowd()} in it. Download a file first if you want to come back.`,
          yes: 'Start the new town',
          no: `Keep ${this.name}`,
        }),
      () => popovers.close(),
    );
    new DaylightSetting(byId('daylight-setting'), lighting);
    byId('menu-keys').append(...keyList());
    for (const page of PAGES) this.tab(page).onclick = () => this.show(page);
    byId('menu-close').onclick = () => popovers.close();
    const scrim = byId('menu-scrim');
    scrim.onclick = () => popovers.close();
    popovers.watch(this.panel, (open) => {
      scrim.hidden = !open;
      if (open) this.show('town');
      else this.newTown.close();
    });
    this.show('town');
  }

  /** Opens the menu from the keyboard. */
  open() {
    this.popovers.show(this.byId('menu-button'), this.panel, false, true);
  }

  private tab(page: Page) {
    return this.byId(`menu-tab-${page}`);
  }

  private show(page: Page) {
    this.page = page;
    for (const p of PAGES) {
      const on = p === page;
      this.byId(`menu-${p}`).hidden = !on;
      this.tab(p).setAttribute('aria-selected', String(on));
    }
    if (page === 'new') this.newTown.open();
    else this.newTown.close();
  }

  /** True if the open menu, or a question, keeps `e` from the game's own keys. */
  key(e: KeyboardEvent): boolean {
    // Every key waits for the answer to a question; the browser closes it on Esc.
    if ((this.byId('ask') as HTMLDialogElement).open) return true;
    if (!this.popovers.isOpen(this.panel)) return false;
    const target = e.target as HTMLElement | null;
    if (e.key === 'Escape') {
      this.popovers.close();
      return true;
    }
    if (e.key === 'Tab') {
      this.wrap(e, target);
      return true;
    }
    const step = STEPS[e.key];
    if (step && target?.closest?.('[role="tab"]')) {
      e.preventDefault?.();
      const next = PAGES[(PAGES.indexOf(this.page) + step + PAGES.length) % PAGES.length];
      this.show(next);
      this.tab(next).focus();
      return true;
    }
    return e.ctrlKey || e.metaKey || e.altKey || !PASSED_ON.includes(e.key);
  }

  /** Keeps Tab going round inside the menu, and brings it in from outside. */
  private wrap(e: KeyboardEvent, target: HTMLElement | null) {
    const stops = [...this.panel.querySelectorAll<HTMLElement>('button, input, select')].filter(
      (el) => !(el as HTMLButtonElement).disabled && !el.closest('[hidden]'),
    );
    const inside = !!target && this.panel.contains(target);
    const [from, to] = e.shiftKey ? [stops[0], stops.at(-1)] : [stops.at(-1), stops[0]];
    if (inside && target !== from) return;
    e.preventDefault?.();
    to?.focus();
  }

  /** True if `msg` was for the menu alone. */
  receive(msg: FromWorker): msg is ForMenu {
    if (msg.type === 'cityFile' || msg.type === 'commandLog') void this.city.receiveFile(msg);
    else return false;
    return true;
  }

  setCity(status: CityStatus) {
    this.ready = status.ready;
    const refused = this.city.receive(status);
    const lost = !status.ready && !status.busy && status.error;
    const trouble = this.byId('new-town-trouble');
    trouble.hidden = !lost;
    if (lost) put(this.byId('new-town-reason'), `${status.error} Starting a new town replaces it.`);
    this.byId('download-old').hidden = !status.refusedFile;
    if (!lost && !refused) return;
    // The top bar has no room for the reason, and without a town there is nothing else to see.
    this.open();
    if (lost) this.show('new');
  }

  setName(name: string) {
    this.name = name;
    this.byId('menu-town-name').textContent = name;
  }

  private crowd() {
    return this.people === 1 ? '1 person' : `${fmt(this.people)} people`;
  }

  draw(stats: Stats | undefined, now: number) {
    this.people = stats?.population ?? 0;
    if (!stats || !this.popovers.isOpen(this.panel)) return;
    this.city.draw(now);
    const people = this.people ? this.crowd() : 'Nobody lives here yet';
    put(this.byId('menu-town-facts'), `${people}. ${clockText(stats)}`);
  }
}
