// The worker's side of the player's road designs (ADR 0084): it only asks the sim.
import { Sim } from './pkg/sim_wasm';
import type { DesignCommand, DesignQuote, FromWorker, Layout } from './protocol';
import { packStrip } from './protocol-designs';

const PRESETS = 9;
const flat = (l: Layout) =>
  new Uint8Array(l.strips.flatMap((s) => [s.kind, packStrip(s), s.width]));

export class DesignSender {
  private version = -1;
  private readonly post: (msg: FromWorker) => void;

  constructor(post: (msg: FromWorker) => void) {
    this.post = post;
  }

  /** A new city: its designs go out before its roads, which are drawn by them. */
  reset(s: Sim) {
    this.version = -1;
    const layouts = Array.from({ length: PRESETS }, (_, c) => Sim.preset_design(c));
    const [widths, sections] = [Sim.strip_widths(), Sim.preset_sections()];
    const ready = { layouts: Sim.ready_designs(), names: Sim.ready_names() };
    const dividersNew = s.dividers_new();
    this.post({ type: 'presetDesigns', layouts, widths, sections, ready, dividersNew });
    this.sendIfChanged(s);
  }

  sendIfChanged(s: Sim) {
    const version = s.designs_version();
    if (version === this.version) return;
    this.version = version;
    const [layouts, names, sections] = [s.designs(), s.design_names(), s.design_sections()];
    this.post({ type: 'designs', layouts, names, sections });
  }

  /** Answers the page; true when that changed the city. */
  receive(s: Sim, msg: DesignCommand): boolean {
    if (msg.type === 'hideDesign') return s.hide_design(msg.class) && this.changed(s);
    const strips = flat(msg.layout);
    if (msg.type === 'saveDesign') {
      const cls = s.save_design(msg.name, msg.layout.main, strips) ?? null;
      const changed = cls !== null && this.changed(s);
      this.post({ type: 'designSaved', class: cls });
      return changed;
    }
    const [fault, strip, width, room, price, upkeep, notes, pavement, reach, beyond, ...turns] =
      s.design_quote(msg.layout.main, strips);
    const quote = {
      fault,
      strip,
      width,
      room,
      price,
      upkeep,
      notes,
      pavement,
      reach,
      beyond,
      turns,
    } as DesignQuote;
    this.post({ type: 'designQuote', quote, revision: msg.revision });
    return false;
  }

  private changed(s: Sim) {
    this.sendIfChanged(s);
    return true;
  }
}
