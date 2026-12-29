// Cuts flat geometry into triangles small enough to bend with the land (ADR 0100).
import * as THREE from 'three';

/** No edge is longer than this, metres; the hills curve by centimetres over it. */
const PIECE = 40;

type Attribute = THREE.BufferAttribute | THREE.InterleavedBufferAttribute;
type Numbers = Float32Array | Uint16Array | Uint8Array | Int8Array | Int16Array | Uint32Array;
interface Buffer {
  array: Numbers;
  size: number;
}

/** The zoning and pollution layers are a quad over the whole map, made again at every change. */
const quads = new Map<string, { index: Uint32Array; attributes: [string, Attribute][] }>();

const owner = (a: Attribute) => ('data' in a ? a.data : a);

function resized(old: Numbers, length: number): Numbers {
  const next = new (old.constructor as new (n: number) => Numbers)(length);
  next.set(length < old.length ? old.subarray(0, length) : old);
  return next;
}

/** Splits every edge that is too long at its middle, so neighbours split the same way. */
export function subdivide(g: THREE.BufferGeometry) {
  const position = g.getAttribute('position') as Attribute;
  const p = owner(position).array as Numbers | undefined;
  if (!p || g.groups.length) return;
  const stride = 'data' in position ? position.data.stride : position.itemSize;
  const from = 'data' in position ? position.offset : 0;
  let points = p;
  const long = (a: number, b: number) =>
    Math.hypot(
      points[a * stride + from] - points[b * stride + from],
      points[a * stride + from + 2] - points[b * stride + from + 2],
    );
  const index = g.index?.array ?? Uint32Array.from({ length: position.count }, (_, i) => i);
  let needed = false;
  for (let i = 0; i < index.length && !needed; i += 3)
    needed =
      long(index[i], index[i + 1]) > PIECE ||
      long(index[i + 1], index[i + 2]) > PIECE ||
      long(index[i + 2], index[i]) > PIECE;
  if (!needed) return;

  const whole = position.count === 4 ? `${[...p]}` : null;
  const known = whole && quads.get(whole);
  if (known) {
    for (const [name, a] of known.attributes) g.setAttribute(name, a);
    g.setIndex(new THREE.BufferAttribute(known.index, 1));
    return;
  }

  // Attributes may share one interleaved buffer, so split buffers rather than attributes.
  const buffers = new Map<object, Buffer>();
  let count = position.count;
  let room = count * 2;
  for (const a of Object.values(g.attributes) as Attribute[]) {
    const o = owner(a);
    const size = 'stride' in o ? o.stride : o.itemSize;
    if (!buffers.has(o)) buffers.set(o, { array: resized(o.array as Numbers, room * size), size });
  }
  points = (buffers.get(owner(position)) as Buffer).array;
  const middles = new Map<number, number>();
  const middle = (a: number, b: number) => {
    const key = Math.min(a, b) * 2 ** 26 + Math.max(a, b);
    const found = middles.get(key);
    if (found !== undefined) return found;
    if (count === room) {
      room *= 2;
      for (const f of buffers.values()) f.array = resized(f.array, room * f.size);
      points = (buffers.get(owner(position)) as Buffer).array;
    }
    for (const { array, size } of buffers.values())
      for (let c = 0; c < size; c++)
        array[count * size + c] = (array[a * size + c] + array[b * size + c]) / 2;
    middles.set(key, count);
    return count++;
  };
  const out: number[] = [];
  const stack: number[] = [];
  for (let i = 0; i < index.length; i += 3) {
    stack.push(index[i], index[i + 1], index[i + 2]);
    while (stack.length) {
      const c = stack.pop() as number;
      const b = stack.pop() as number;
      const a = stack.pop() as number;
      const [ab, bc, ca] = [long(a, b), long(b, c), long(c, a)];
      const most = Math.max(ab, bc, ca);
      if (most <= PIECE) out.push(a, b, c);
      else if (most === ab) {
        const m = middle(a, b);
        stack.push(m, b, c, a, m, c);
      } else if (most === bc) {
        const m = middle(b, c);
        stack.push(a, m, c, a, b, m);
      } else {
        const m = middle(c, a);
        stack.push(m, b, c, a, b, m);
      }
    }
  }
  const next = new Map<object, THREE.InterleavedBuffer | THREE.BufferAttribute>();
  for (const [o, f] of buffers) {
    const array = resized(f.array, count * f.size);
    const old = o as THREE.InterleavedBuffer | THREE.BufferAttribute;
    const made =
      old instanceof THREE.InterleavedBuffer
        ? new THREE.InterleavedBuffer(array, f.size)
        : new THREE.BufferAttribute(array, f.size, old.normalized);
    if (!whole) made.onUploadCallback = old.onUploadCallback;
    next.set(o, made);
  }
  for (const [name, a] of Object.entries(g.attributes) as [string, Attribute][]) {
    const made = next.get(owner(a));
    g.setAttribute(
      name,
      made instanceof THREE.InterleavedBuffer
        ? new THREE.InterleavedBufferAttribute(
            made,
            a.itemSize,
            (a as THREE.InterleavedBufferAttribute).offset,
            a.normalized,
          )
        : (made as THREE.BufferAttribute),
    );
  }
  const pieces = new Uint32Array(out);
  g.setIndex(new THREE.BufferAttribute(pieces, 1));
  if (whole)
    quads.set(whole, {
      index: pieces,
      attributes: Object.entries(g.attributes) as [string, Attribute][],
    });
}
