// A question over everything else, for what cannot be undone: a sign of our own, not the browser's.
type Lookup = (id: string) => HTMLElement;

export interface Question {
  title: string;
  about: string;
  /** What the red button does, and what the other one keeps. */
  yes: string;
  no: string;
}
export type Ask = (question: Question) => Promise<boolean>;

/** Asks on the page's `#ask` sign. Esc and a click beside it mean no, as does another question. */
export function asker(byId: Lookup): Ask {
  const sign = byId('ask') as HTMLDialogElement;
  let settle: ((yes: boolean) => void) | null = null;
  const answer = (yes: boolean) => {
    const done = settle;
    settle = null;
    if (sign.open) sign.close();
    done?.(yes);
  };
  byId('ask-yes').onclick = () => answer(true);
  byId('ask-no').onclick = () => answer(false);
  sign.onclick = (e) => {
    if (e.target === sign) answer(false);
  };
  sign.onclose = () => answer(false);
  return (question) => {
    answer(false);
    byId('ask-title').textContent = question.title;
    byId('ask-about').textContent = question.about;
    byId('ask-yes').textContent = question.yes;
    byId('ask-no').textContent = question.no;
    sign.showModal();
    // The safe answer, whatever Enter was meant for.
    byId('ask-no').focus();
    return new Promise((resolve) => {
      settle = resolve;
    });
  };
}
