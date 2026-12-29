// The menu's "Always daytime": the light stays at mid-morning while the city's clock runs on.
// Display only, and remembered in this browser.
const STORAGE_KEY = 'always-day';

export class DaylightSetting {
  constructor(button: HTMLElement, lighting: { holdDay(on: boolean): void }) {
    let on = readSetting();
    const show = () => {
      button.setAttribute('aria-pressed', String(on));
      lighting.holdDay(on);
    };
    button.onclick = () => {
      on = !on;
      try {
        localStorage.setItem(STORAGE_KEY, on ? 'on' : 'off');
      } catch {
        // Without storage the choice lasts until the page closes.
      }
      show();
    };
    show();
  }
}

function readSetting(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === 'on';
  } catch {
    return false;
  }
}
