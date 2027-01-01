// The worker's side of what residents ask for (ADR 0116): it asks the sim.
import { readCitizen } from './inspect-worker';
import type { Sim } from './pkg/sim_wasm';
import { Ask, type FromWorker, type RequestCommand } from './protocol';

const STRIDE = 8;
const NEWS_STRIDE = 4;
const PEOPLE = 3;
/** `parkPreview` reasons for a school, which only says whether it fits. */
const [FITS, NO_ROAD, TAKEN] = [0, 1, 6];

/** The open requests and the news, and a key that changes with them. */
export function readRequests(s: Sim): {
  key: string;
  message: Extract<FromWorker, { type: 'requests' }>;
} {
  const [data, news] = [s.requests(), s.request_news()];
  const message: Extract<FromWorker, { type: 'requests' }> = {
    type: 'requests',
    open: [],
    news: [],
  };
  for (let i = 0; i < data.length; i += STRIDE) {
    const [id, ask, park, count, helped, x, y, full] = data.subarray(i, i + STRIDE);
    message.open.push({
      id,
      ask: ask as Ask,
      park: park as (typeof message.open)[number]['park'],
      count,
      helped,
      at: Number.isNaN(x) ? null : [x, y],
      full: full < 0 ? null : full,
    });
  }
  for (let i = 0; i < news.length; i += NEWS_STRIDE) {
    const [building, ask, asked, been] = news.subarray(i, i + NEWS_STRIDE);
    message.news.push({ building, ask: ask as Ask, asked, been });
  }
  return { key: `${data.join()};${news.join()}`, message };
}

/** Answers `msg`; true when it changed the city. */
export function requestCommand(
  s: Sim | undefined,
  msg: RequestCommand,
  post: (msg: FromWorker, transfer?: Transferable[]) => void,
): boolean {
  if (msg.type === 'notNow') return !!s?.not_now(msg.id);
  if (msg.type === 'previewRequestPeople') {
    const ids = Array.from(s?.request_people(msg.id, PEOPLE) ?? []);
    const people = s ? ids.flatMap((c) => readCitizen(s, c) ?? []) : [];
    post({ type: 'requestPeople', id: msg.id, people });
    return false;
  }
  const { ask, park, x, y, revision } = msg;
  const school = ask !== Ask.Park;
  const site =
    (school ? s?.school_preview(ask - 1, x, y) : s?.park_preview(park, x, y)) ?? new Float32Array();
  // A school says whether it fits and can be paid for, a park why it does not fit.
  const outline = site.slice(school ? 2 : 1);
  const unfit = outline.length ? TAKEN : NO_ROAD;
  const reason = school ? (site[0] ? FITS : unfit) : (site[0] ?? NO_ROAD);
  const data = s?.request_help(ask, park, x, y) ?? new Float32Array();
  const homes = data.slice(2);
  const [helped = 0, takes = 0] = data;
  post({ type: 'requestHelp', helped, takes, homes, outline, reason, revision }, [
    homes.buffer,
    outline.buffer,
  ]);
  return false;
}
