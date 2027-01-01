// The town's name, shown in a heading with a Rename button that swaps it for a text field.
import type { ToWorker } from '../protocol';
import { h } from './dom';

const LONGEST = 28;

/** Wires `button` to edit the name in `heading`; `rename` gets what was typed. */
export function renameable(
  heading: HTMLElement,
  button: HTMLElement,
  rename: (name: string) => void,
) {
  button.onclick = () => {
    const input = h('input', {
      type: 'text',
      class: 'name-input',
      'aria-label': 'Town name',
      maxlength: String(LONGEST),
      autocomplete: 'off',
      spellcheck: 'false',
    });
    input.value = heading.textContent ?? '';
    const before = input.value;
    let open = true;
    const close = (keep: boolean) => {
      if (!open) return;
      open = false;
      const name = input.value.trim();
      input.remove();
      heading.hidden = button.hidden = false;
      if (keep && name && name !== before) rename(name);
    };
    input.onkeydown = (e) => {
      if (e.key === 'Enter') close(true);
      else if (e.key === 'Escape') close(false);
      else return;
      e.stopPropagation();
      // Or this same Enter would press the button that gets the focus, and start over.
      e.preventDefault?.();
      button.focus();
    };
    input.onblur = () => close(true);
    heading.hidden = button.hidden = true;
    heading.parentElement?.append(input);
    input.focus();
    input.select();
  };
}

/** Every place that shows the town's name and can change it. */
export function nameSigns(byId: (id: string) => HTMLElement, send: (msg: ToWorker) => void) {
  for (const [heading, button] of [
    ['guide-name', 'guide-rename'],
    ['town-name', 'town-rename'],
    ['menu-town-name', 'menu-rename'],
  ])
    renameable(byId(heading), byId(button), (name) => send({ type: 'renameTown', name }));
}
