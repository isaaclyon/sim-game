# Interface design

The interface is made of road signs, because the game is about laying out roads and signs are
made to be read at a glance. These rules keep it readable as the game grows. Layout and style
need no ADR ([adrs/AGENTS.md](adrs/AGENTS.md)); a change to these rules belongs in this file.

## Signs and what they mean

| Sign | Use |
|---|---|
| Green, white line inside the edge | Where you are and what you build: the clock and money, the build bar, cards |
| Blue, white line inside the edge | Information and choices: boards, views and their keys, the menu |
| White arrow | The way to something the town lacks or residents ask for; it can always be clicked |
| Blue disc | On an arrow: something residents would like, which nobody has to answer |
| Yellow diamond | A warning, or what answers one |
| Red | Stop or trouble only: a fire, debt, a failed save, something refused |
| White with a black line | The sign at the edge of town: its name and first jobs |

Tokens are in `web/src/ui/theme.css`. The typeface is Overpass, drawn after the American highway
alphabet, self-hosted under the SIL Open Font License (`web/src/ui/fonts/OFL.txt`).

## Building

- **The bar grows slowly.** New things join a group on a board. A new button on the bar is for a
  new way of building, such as transit lines.
- **A board is one low row** in a window 1,280 pixels wide, no wider than what is on it. It holds about ten
  items, told apart by their own names and pictures: a thin line parts the groups, and only screen readers hear
  what a group is called. Past that, a group moves out to its own button. Quarters are the exception: fifteen kinds of
  one thing, in three groups side by side, each in two rows under its name. The player's own road designs come
  last, so that many of them get a row of their own.
- **What waits for a later era keeps its place**, so nothing moves when the era comes: small and dim under a
  padlock, without a price. What the padlocks wait for, with the residents still needed, is said once, on a sign
  over the board, and in each one's tip.
- **A board holds only things to build.** Finding things, and a figure such as the power used, are
  small signs on the row over it, so the board stays low and the town stays in view.
- **A tool starts where its result is used.** Districts are for the council's rules, so they are drawn, and blocks
  taken out of them, from the Districts page of the council board. While one is drawn the menu shows its strip as for any
  tool, and Tab goes back to the council. The plain eraser is Unzone's; taking blocks out shows a district being erased.
- **A board folds to a strip** once something is picked, so the town stays in view. Tab opens it
  again. The strip shows the picked item and its near neighbours as pictures, the
  picked one's name and price, and only the options that apply, as icons.
- **Words are for news.** A tool explains itself until it has been used three times
  (`hint-line.ts`); after that the strip speaks only to say what is refused, short or about to
  change. Every picture and icon keeps its name in its tooltip and for screen readers. What a road
  costs, or would cut off, is on the sign by the cursor and nowhere else.
- **Everything explains itself on hover.** Tips are ours, not the browser's: a white tag with the
  name, one line and the key (`data-tip`, `tips.ts`). Never use `title`. A new button, picture
  or figure whose meaning is not plain gets one. Where the
  player chooses between things, a `+ ` line says what this one is good for and a `− ` line what
  it costs, true to the sim.
- **Roads are drawn as their lanes** seen from above (`road-lanes.ts`), so types can be told
  apart without reading. Everything else shows a picture of its own model.
- **What the land offers is drawn on the land.** Old lanes, field edges and crossings (ADR 0113) are faint, have no sign of
  their own and give way to what is built. The sign by the cursor says what a road saves along them.
- **Everything can be found by name** with /.
- One entry in `web/src/ui/catalog.ts` adds a working item.

### Designing a road

“Design a road” opens a green panel over the map, as it changes nothing in town until it is saved. The road is
shown from above and to scale, with ↑ for the way it will be drawn. Lanes keep the colours they have on the map:
red-brown for buses, green for bikes. The strip in hand has a yellow edge, the one at fault a red one. One line
says why a design is no road; `+` and `−` lines say what a good one brings and costs, including that medians
and barriers are only for looks. The pavements at either end are strips to widen like the rest and cannot be taken out. Nothing says
that a wider one is quicker to walk until it is. A draft of an uneven road shows its lanes, with an arrow on each.

## The menu

☰, or Esc with nothing left to put away, opens one sign in the middle of the window with a page each for the
town, a new town, settings and controls. It keeps its size from page to page, and a click beside it closes it
without touching the town. The town runs on behind it, so sound can be heard while it is set. A choice gets a row
with its name and one line, a setting a switch, and a key its cap. Whatever cannot be undone asks first
on a sign of our own (`ask.ts`), never the browser's: red is on the answer that loses something, and Enter and
Esc keep what is there.

## Seasons and weather

The year shows on things, never on signs: only the clock names the season. Colours stay flat, as snow, turned leaves and wet
asphalt are new paint on the same shapes. Snow keeps off walls, and roads stay mostly clear, so that lanes, zones
and previews can be read in any season; overlays and signs take no weather at all. Fog stays below the roofs and thins for
whoever looks down on it. With reduced motion nothing falls or drifts, but streets are still wet and roofs white.

## Saying things

- A sign states what is wrong and where, in the sim's numbers. It never promises a result.
- A view always has a key: its colours in words, one line on how to read it, and the sign for
  what the town lacks there.
- A panel never runs past the screen. The council board keeps its title and tabs in place while its cards
  scroll. A card gives today's figures, then the choices, then what the one in hand brings and costs. A policy
  whose era has not come is one line, after those that can be decided.
- People have names, houses are named after their family, and places are named by what they are,
  never by an ID.
- Red and yellow are never the only signal: each comes with words or a symbol.
