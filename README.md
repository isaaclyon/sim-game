# sim-game

**Grow a village into a city, in your browser.** Lay the roads, zone the land and watch people move in.
Everyone in town has a name, a home and a place to be, and you can follow any of them through their day.

![A town of brick townhouses and apartments, with cars on its streets and a river behind it](docs/images/town.jpg)

> [!NOTE]
> This is an early preview. There is no hosted version or installer yet: you build it from source, which
> takes a few commands. It is made for a desktop or laptop with a mouse and keyboard.

[Get started](#get-started) · [Your first town](#your-first-town) · [Controls](#controls) ·
[Saving and sharing](#saving-and-sharing) · [Troubleshooting](#troubleshooting) · [Development](#development)

## What you can do

- **Draw any road.** Straight, curved or a whole grid, with snapping and the price shown before you build.
  Later, design your own, lane by lane.
- **Zone land and let it grow.** Homes, shops, industry, offices and farms go up as the town needs them,
  and get denser as land gains value.
- **Lay out whole neighborhoods.** Outline a quarter and build it at once, or let developers propose it a
  block at a time.
- **Keep it running.** Power, water, fire stations, schools, parks, buses, trains and parking, all on a budget.
- **Meet the residents.** Click a person, car or building to see who lives there, where they work and
  what bothers them.
- **Choose your land.** Twelve kinds of map, from river deltas to alpine valleys, with sliders to shape them.
  Seasons change as you play.

| Who lives here | A winter evening | Starting a new town |
| --- | --- | --- |
| ![The card of an apartment building, listing its residents](docs/images/residents.jpg) | ![A snowy town at dusk with lit windows](docs/images/winter-evening.jpg) | ![The New town page, with kinds of map and sliders](docs/images/new-town.jpg) |

## Get started

### 1. Install the tools

| Tool | Get it | Check it |
| --- | --- | --- |
| Git | [git-scm.com](https://git-scm.com/downloads) | `git --version` |
| Rust, latest stable | [rustup.rs](https://rustup.rs) | `rustc --version` |
| Node.js 24 or newer | [nodejs.org](https://nodejs.org) | `node --version` |

Then add what Rust needs to build for the browser:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

The game is developed on macOS. Linux should work too. On Windows, use
[WSL](https://learn.microsoft.com/windows/wsl/install), because the build runs shell scripts. Neither
Linux nor WSL has been tested.

### 2. Download and run

```bash
git clone https://github.com/isaaclyon/sim-game.git
cd sim-game/web
npm install
npm run dev
```

The first run compiles the simulation, which takes about a minute on a recent Mac. When you see
`Local: http://localhost:5173/`, open that address. Press `Ctrl+C` in the terminal to stop the game.

### 3. Update later

From the `sim-game/web` folder:

```bash
git pull
npm install
npm run dev
```

Your town stays in the browser. A new version can occasionally stop opening old towns, so check the
[changelog](CHANGELOG.md) first.

## Your first town

A welcome sign walks you through the first steps:

1. **Draw a street.** Open **Roads**, pick Street and start it on the highway. That is how people move in.
2. **Zone homes.** Enclose a block with streets, then open **Zones**, pick Houses and click the block.
3. **Add work.** Zone small shops, and farms or light industry. Keep industry away from homes.
4. **Build a power plant** beside a road. The first few homes have power; growing needs more.

Press `3` to speed up time. Signs on the left say what the town needs next. Roads and services cost money
to build and to keep, so watch the hourly figure beside your balance. At 1,500 residents the village
becomes a town, which unlocks main roads, buses, offices and denser zones.

**Just want to build?** Open <http://localhost:5173/?test> for everything unlocked and $100 million. It is
saved apart from your own town.

## Controls

| | |
| --- | --- |
| Move | `W` `A` `S` `D`, or drag |
| Turn | `Q` `E`, or right-drag |
| Zoom | Mouse wheel |
| Inspect, then follow | Click anything, then `F` |
| Pause, change speed | `Space`, then `1` `2` `3` |
| Find anything to build | `/` |
| Straight road, curved road | `R`, `V` |
| Zone homes, shops, industry | `Z`, `X`, `C` |
| Bulldoze | `B` |
| Undo, redo | `Ctrl+Z`, `Ctrl+Shift+Z` (`⌘` on a Mac) |
| Cancel, or open the menu | `Esc` |

The full list is under **Controls** in the ☰ menu.

## Saving and sharing

The game saves one town every minute, in your browser only. Clearing the browser's data deletes it, and
another browser or address has its own. In the ☰ menu:

- **Download a file** keeps a copy, and **Open a file…** brings it back. Do this before starting a new
  town, which replaces the one you have.
- **Copy a link** puts the whole town in a link. Whoever opens it gets a copy of their own, but the link
  starts with your `localhost` address, so it opens only on a computer already running the game there.
  Sending friends the file is easier. They need the game too, in a version that reads the same saves.

## Troubleshooting

- **`wasm-pack: not found`:** Run `cargo install wasm-pack`, then open a new terminal so it finds
  `~/.cargo/bin`.
- **The `wasm32-unknown-unknown` target is missing:** Run `rustup target add wasm32-unknown-unknown`. If
  Rust came from Homebrew or your Linux distribution, install it from [rustup.rs](https://rustup.rs) instead.
- **Your town is gone:** Check the address. If port 5173 is taken, the game starts on another one, and each
  has its own save. Stop the other copy, or open the address you used before.
- **It runs slowly or the page stays blank:** Turn on hardware acceleration in your browser's settings. The
  game draws with WebGL.

Still stuck? [Open an issue](https://github.com/isaaclyon/sim-game/issues) with your system, browser and
the error you see.

## Development

The simulation is a deterministic Rust crate, compiled to WebAssembly and run in a Web Worker. The page is
TypeScript and [Three.js](https://threejs.org); it sends commands and draws what the simulation reports.

| Path | What is there |
| --- | --- |
| `crates/sim` | The simulation: no I/O, no clock, seeded randomness |
| `crates/sim-wasm` | Its WebAssembly wrapper |
| `web` | The page: `sim.worker.ts` owns the simulation, `main.ts` draws it |
| `scripts` | `check.sh` runs every check; there is no CI |

Before pushing, run `scripts/check.sh`, which also needs [Gitleaks](https://github.com/gitleaks/gitleaks).
For a quicker loop, use `cargo test -p sim`, or `npm test` in `web`. To measure traffic performance:

```bash
cargo run --release -p sim --example traffic_bench -- --agents 50000 --grid 60
cargo run --release -p sim --example traffic_bench -- --scale la   # ADR 0012 scale target
```

To play from another machine on your tailnet, run `npm run play` in `web`, which always uses port 5180, and
share the port once with `tailscale serve --bg --https=5180 http://127.0.0.1:5180`.

Read more: [roadmap](docs/ROADMAP.md) · [game notes](docs/GAME-NOTES.md) ·
[architecture decisions](docs/adrs/README.md) · [interface design](docs/DESIGN.md) ·
[project rules](AGENTS.md) · [releases](docs/RELEASING.md)

## License

No license has been chosen yet, so the code is public to read but not licensed for reuse. The game's font
is under the [SIL Open Font License](web/src/ui/fonts/OFL.txt).
