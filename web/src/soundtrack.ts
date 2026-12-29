// The sim chooses the hour and era. The audio clock lets a piece play at its own pace,
// including when the player pauses, speeds up or keeps the sun up.
import type { Stats } from './protocol';
import type { Graph } from './sound-player';

type Scene = Pick<
  Stats,
  'era' | 'secondOfDay' | 'population' | 'townPopulation' | 'driving' | 'walking' | 'cycling'
>;
type Piece = 'orchard' | 'footbridge' | 'market' | 'tram' | 'lanterns' | 'windows' | 'charter';

function choose(scene: Scene, last?: Piece): Piece {
  const hour = scene.secondOfDay / 3600;
  const town = scene.era === 1;
  let pair: [Piece, Piece];
  if (hour < 5 || hour >= 19) pair = town ? ['windows', 'lanterns'] : ['lanterns', 'windows'];
  else if (!town)
    pair =
      hour < 11 || scene.population < scene.townPopulation / 2
        ? ['orchard', 'footbridge']
        : ['footbridge', 'orchard'];
  else {
    const travellers = scene.walking + scene.cycling + scene.driving;
    pair =
      hour >= 10 &&
      (travellers > scene.population * 0.08 || scene.population >= 2 * scene.townPopulation)
        ? ['tram', 'market']
        : ['market', 'tram'];
  }
  return pair[0] === last ? pair[1] : pair[0];
}

interface Voice {
  source: AudioBufferSourceNode;
  gain: GainNode;
  piece: Piece;
  night: boolean;
  start: number;
}

export class Soundtrack {
  private scene?: Scene;
  private active?: Voice;
  private previous?: Piece;
  private next = 0;
  private celebrate = false;
  private loading = false;
  private generation = 0;

  hear(stats: Scene, audible: boolean) {
    if (this.scene?.era === 0 && stats.era === 1 && audible) this.celebrate = true;
    this.scene = stats;
  }

  reset() {
    // The shared graph stops all voices on a city change.
    this.generation++;
    this.active = undefined;
    this.previous = undefined;
    this.scene = undefined;
    this.loading = false;
    this.celebrate = false;
    this.next = 0;
  }

  update(g: Graph, enabled: boolean) {
    const scene = this.scene;
    if (!scene) return;
    const now = g.ctx.currentTime;
    const night = scene.secondOfDay < 5 * 3600 || scene.secondOfDay >= 19 * 3600;
    const voice = this.active;
    if (!enabled) {
      if (this.loading) {
        this.generation++;
        this.loading = false;
      }
      this.celebrate = false;
      if (voice) this.fade(g, voice, 0.2);
      return;
    }
    if (voice) {
      if (this.celebrate) this.fade(g, voice, 0.7);
      else if (voice.piece !== 'charter' && night !== voice.night && now - voice.start > 12)
        this.fade(g, voice, 3);
      return;
    }
    if (this.loading || (!this.celebrate && now < this.next)) return;
    const piece = this.celebrate ? 'charter' : choose(scene, this.previous);
    this.celebrate = false;
    void this.load(g, piece, night);
  }

  private fade(g: Graph, voice: Voice, seconds: number) {
    const now = g.ctx.currentTime;
    voice.gain.gain.cancelScheduledValues(now);
    voice.gain.gain.setTargetAtTime(0, now, seconds / 5);
    voice.source.stop(now + seconds);
    this.active = undefined;
    this.next = now + seconds;
  }

  // Only keep the playing piece decoded. A late response cannot start music in a new town.
  private async load(g: Graph, piece: Piece, night: boolean) {
    const generation = this.generation;
    this.loading = true;
    try {
      const response = await fetch(`./music/${piece}.mp3`);
      if (!response.ok) throw new Error('Missing music');
      const { ctx } = g;
      const buffer = await ctx.decodeAudioData(await response.arrayBuffer());
      if (generation !== this.generation || this.celebrate || ctx.state !== 'running') return;
      const source = ctx.createBufferSource();
      source.buffer = buffer;
      const gain = ctx.createGain();
      const start = ctx.currentTime;
      const flourish = piece === 'charter';
      gain.gain.value = 0;
      gain.gain.setTargetAtTime(flourish ? 0.9 : 0.72, start, flourish ? 0.02 : 0.65);
      gain.gain.setTargetAtTime(
        0,
        start + Math.max(0, buffer.duration - (flourish ? 0.4 : 2.5)),
        flourish ? 0.1 : 0.55,
      );
      source.connect(gain).connect(g.channels.music);
      const voice = { piece, source, gain, start, night };
      this.active = voice;
      if (!flourish) this.previous = piece;
      g.playing.add(source);
      source.onended = () => {
        g.playing.delete(source);
        source.disconnect();
        gain.disconnect();
        if (this.active !== voice) return;
        this.active = undefined;
        this.next = ctx.currentTime + (flourish ? 1 : 12 + Math.random() * 22);
      };
      source.start(start);
    } catch {
      if (generation === this.generation) this.next = g.ctx.currentTime + 30;
      console.warn('Could not load soundtrack', piece);
    } finally {
      if (generation === this.generation) this.loading = false;
    }
  }
}
