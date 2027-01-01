// Undo and redo (ADR 0051): two buttons at the end of the build bar, Ctrl+Z (Cmd+Z) and
// Ctrl+Shift+Z (Cmd+Shift+Z) in any tool. The sim keeps the history and says what each step
// would do; hovering a button draws what it would take away and put back.
import type { FromWorker, HistoryStatus, StepKind, ToWorker } from '../protocol';
import { h, setTip, tooltip } from './dom';
import { dollars } from './figures';
import { blocked, losses, roadWarning } from './hints';
import { iconSvg } from './icons';
import { countBuildings, emptying } from './zone-words';

function lossText(list: Float32Array | null) {
  return roadWarning({ cost: null, affordable: true, ...losses(list) });
}
/** What each step did, for "Undo: build road". */
const ACTIONS: Record<StepKind, string> = {
  road: 'build road',
  curve: 'build curve',
  grid: 'build grid',
  quarter: 'lay out quarter',
  class: 'change road type',
  bulldoze: 'bulldoze',
  coal: 'place coal plant',
  solar: 'place solar farm',
  wind: 'place wind turbine',
  gas: 'place gas plant',
  geothermal: 'place geothermal plant',
  nuclear: 'place nuclear plant',
  battery: 'place battery',
  line: 'build power line',
  pump: 'place pump',
  tower: 'place water tower',
  crosswalk: 'place crosswalk',
  park: 'place public space',
  parkingLot: 'place parking lot',
  parkingGarage: 'place parking garage',
  station: 'place fire station',
  railStation: 'build railway station',
  primary: 'place primary school',
  high: 'place high school',
  stop: 'place bus stop',
  via: 'add bus route point',
  zone: 'zone land',
  unzone: 'unzone land',
};

type HistoryReply = Extract<FromWorker, { type: 'historyResult' | 'historyPreview' }>;

export interface HistoryDrawing {
  setHistoryPreview(
    remove: Float32Array,
    restore: Float32Array,
    ok: boolean,
    clearance?: Float32Array,
    zones?: Float32Array,
    closing?: Float32Array,
  ): void;
}

export class HistoryButtons {
  private readonly undoButton: HTMLButtonElement;
  private readonly redoButton: HTMLButtonElement;
  private status: HistoryStatus | null = null;
  /** The button last pressed, for marking a refusal. */
  private pressed: HTMLButtonElement | null = null;
  /** The button under the pointer (true = redo) and the one with the keyboard's focus. A click
   * takes the focus away again, but the pointer is still there. */
  private pointer: boolean | null = null;
  private focus: boolean | null = null;
  private revision = 0;
  private nextId = 0;
  private keyId: number | null = null;
  /** The losses the notice names, until the pointer or the city moves on: a press's answer, or
   * the next step's when the button was just used and so its tip is away. */
  private confirm: { redo: boolean; list: Float32Array; next?: boolean } | null = null;
  private used = false;
  /** What could be read when the pointer or a key went down, before that puts the tip away. */
  private read: Float32Array | null = null;
  /** The losses on show for the hovered button; null until the answer for this step is here. */
  private shown: Float32Array | null = null;
  private closing = 0;
  private readonly prompt = h('div', { class: 'tip history-confirm', role: 'alert', hidden: true });
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: HistoryDrawing;
  private readonly done: () => void;

  /** `done` runs after an undo or redo changed the city. */
  constructor(
    bar: HTMLElement,
    send: (msg: ToWorker) => void,
    draw: HistoryDrawing,
    done: () => void,
  ) {
    this.send = send;
    this.draw = draw;
    this.done = done;
    this.undoButton = this.button(false);
    this.redoButton = this.button(true);
    bar.append(
      h('span', { class: 'divider', 'aria-hidden': 'true' }),
      this.undoButton,
      this.redoButton,
    );
    document.body.append(this.prompt);
    for (const event of ['pointerdown', 'keydown'])
      addEventListener(event, () => (this.read = this.legible()), true);
    for (const event of ['pointermove', 'pointerdown', 'wheel', 'blur'])
      addEventListener(event, (e) => this.movedOn(e), true);
    this.set(null);
  }

  /** The frame's history; null for a city not started yet. */
  set(status: HistoryStatus | null) {
    const was = this.status;
    this.status = status;
    const same = (a: HistoryStatus | null, b: HistoryStatus | null) =>
      JSON.stringify(a) === JSON.stringify(b);
    this.labels();
    if (!same(was, status)) {
      this.cancelKey();
      this.buildingsChanged();
    }
  }

  private labels() {
    const status = this.status;
    this.label(false, status?.undo ?? null, status?.undoRefund ?? null, true);
    this.label(true, status?.redo ?? null, status?.redoCost ?? null, !!status?.redoAffordable);
  }

  /** The button whose preview is shown, so a new status can ask again. */
  private get hovered() {
    return this.pointer ?? this.focus;
  }

  /** Asks again for the button on show: what it would do may have changed. */
  buildingsChanged() {
    if (this.hovered !== null) this.preview();
  }

  /** The losses whose number is on the page as text. */
  private legible() {
    if (this.confirm) return this.confirm.list;
    const tip = document.getElementById('tip');
    const says = lossText(this.shown);
    return says && tip && !tip.hidden && tip.textContent?.includes(says) ? this.shown : null;
  }

  /** Moving over or pressing the button that asked is how to confirm it, not a way out. */
  private movedOn(e: Event) {
    const asked = this.confirm && (this.confirm.redo ? this.redoButton : this.undoButton);
    if (e.type === 'blur' ? e.target === window : !asked?.contains?.(e.target as Node))
      this.cancelKey();
  }

  cancelKey() {
    this.keyId = null;
    if (!this.confirm) return;
    this.prompt.hidden = true;
    this.confirm = null;
    this.preview();
  }

  receive(msg: HistoryReply) {
    if (msg.type === 'historyResult') {
      const button = this.nextId === msg.id ? this.pressed : null;
      if (msg.ok) {
        this.done();
        // The next step may have the same name and price, so the status need not change.
        this.cancelKey();
      } else button?.classList.add('refused');
      this.buildingsChanged();
      return;
    }
    const list = msg.clearance ?? new Float32Array();
    const count = list[0] ?? 0;
    if (msg.keyId !== undefined) {
      if (msg.keyId !== this.keyId) return;
      // Pressing again asks again.
      this.ask({ redo: msg.redo, list });
    } else {
      const waits = this.confirm && !this.confirm.next;
      if (waits || msg.revision !== this.revision || msg.redo !== this.hovered) return;
      this.shown = list;
      this.closing = countBuildings(msg.closing);
      this.labels();
      this.ask(this.used && count > 0 ? { redo: msg.redo, list, next: true } : null);
    }
    this.draw.setHistoryPreview(
      msg.remove,
      msg.restore,
      msg.ok,
      msg.clearance,
      msg.zones,
      msg.closing,
    );
  }

  private ask(confirm: HistoryButtons['confirm']) {
    this.confirm = confirm;
    this.prompt.hidden = !confirm;
    if (!confirm) return;
    const { clearance: count, crosswalksLost: n } = losses(confirm.list);
    const actions = [
      count ? `demolish ${count} building${count === 1 ? '' : 's'}` : '',
      n ? `remove ${n} crosswalk${n === 1 ? '' : 's'}` : '',
    ]
      .filter(Boolean)
      .join(' and ');
    const reason = blocked({ clearance: count });
    this.prompt.textContent = reason
      ? `Cannot ${confirm.redo ? 'redo' : 'undo'}. ${reason}.`
      : `Press again to ${actions}.`;
  }

  /** Ctrl+Z (Cmd+Z) undoes, with Shift it redoes; true if the key was one of those. */
  key(e: KeyboardEvent): boolean {
    if (!(e.ctrlKey || e.metaKey) || e.altKey || e.key.toLowerCase() !== 'z') return false;
    e.preventDefault?.();
    if (!e.repeat) {
      this.press(!!e.shiftKey);
    }
    return true;
  }

  private press(redo: boolean) {
    const about = this.confirm ? this.confirm.redo : this.hovered;
    const shown = (about === redo && this.read) || new Float32Array();
    this.read = null;
    this.used = this.hovered === redo;
    this.cancelKey();
    const kind = redo ? this.status?.redo : this.status?.undo;
    if (!kind) return;
    const button = redo ? this.redoButton : this.undoButton;
    button.classList.remove('refused');
    this.pressed = button;
    const id = ++this.nextId;
    this.keyId = id;
    this.send({ type: redo ? 'redo' : 'undo', id, shown });
  }

  /** Asks for the hovered button's preview, or hides it with none hovered. */
  private preview() {
    this.shown = null;
    this.closing = 0;
    this.revision++;
    if (this.hovered === null)
      this.draw.setHistoryPreview(new Float32Array(), new Float32Array(), true);
    else this.send({ type: 'previewHistory', redo: this.hovered, revision: this.revision });
  }

  private button(redo: boolean): HTMLButtonElement {
    const name = redo ? 'Redo' : 'Undo';
    const b = h('button', {
      type: 'button',
      id: name.toLowerCase(),
      class: 'bar-button history-button',
      'aria-keyshortcuts': redo ? 'Control+Shift+Z Meta+Shift+Z' : 'Control+Z Meta+Z',
    });
    b.innerHTML = iconSvg(redo ? 'redo' : 'undo');
    b.onclick = () => this.press(redo);
    const over = (by: 'pointer' | 'focus', on: boolean) => () => {
      const was = this.hovered;
      if (on) this[by] = redo;
      else if (this[by] === redo) this[by] = null;
      if (this.hovered === was) return;
      this.used = false;
      this.cancelKey();
      this.preview();
    };
    b.addEventListener('pointerenter', over('pointer', true));
    b.addEventListener('focus', over('focus', true));
    b.addEventListener('pointerleave', over('pointer', false));
    b.addEventListener('blur', over('focus', false));
    return b;
  }

  /** Names the step and its money; an unaffordable redo is marked short of money. */
  private label(redo: boolean, kind: StepKind | null, money: number | null, affordable: boolean) {
    const b = redo ? this.redoButton : this.undoButton;
    const name = redo ? 'Redo' : 'Undo';
    const key = redo ? 'Ctrl+Shift+Z' : 'Ctrl+Z';
    let label = `Nothing to ${name.toLowerCase()}`;
    let tip = redo ? 'Edits you undo can be made again.' : 'Roads, zones and pieces you place.';
    if (kind) {
      label = `${name}: ${ACTIONS[kind]}`;
      // Zoning never costs anything, so it goes without saying.
      const free = kind === 'zone' || kind === 'unzone' ? '' : 'Costs nothing.';
      tip = !money
        ? free
        : redo
          ? `Costs ${dollars(money)}${affordable ? '.' : ', more than the city has.'}`
          : `Gives back ${dollars(money)}.`;
    }
    b.disabled = kind === null;
    // A disabled button may never hear the pointer leave, so its preview goes now.
    if (b.disabled && this.hovered === redo) {
      this.pointer = this.focus = null;
      this.preview();
    }
    b.classList.toggle('short', redo && kind !== null && !affordable);
    if (b.getAttribute('aria-label') !== label) b.setAttribute('aria-label', label);
    const losses = (this.hovered === redo && this.shown?.[0]) || 0;
    if (losses) tip += ` ${blocked({ clearance: losses }) || lossText(this.shown)}.`;
    if (this.hovered === redo && this.closing) tip += ` ${emptying(this.closing)}`;
    setTip(b, tooltip(label, tip.trim(), key));
  }
}
