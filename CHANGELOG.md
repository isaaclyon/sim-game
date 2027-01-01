# Changelog

Notable changes to the game. See the [release policy](docs/RELEASING.md).

## Unreleased

### Added

- **Land with a past:** New maps start with faint farm lanes, fields and the posts of an old river crossing. Roads along them cost up to half as much, homes fill in there first, and a grid bends to meet them. Hold Shift for a straight one. Towns you already have stay as they are.
- **Town music** changes with the hour and the size and bustle of your town. Set Music separately under Volume and weather.

- **Spatial audio** follows passing vehicles and footsteps. Volume and weather in the menu lets you choose the sounds of wind, rain or thunder.
- **Town sounds** follow the camera from the riverbank to the shops. Adjust interactions, ambience and vehicles separately under Volume in the menu.

- **Always daytime:** A setting in the menu keeps it light outside while the clock runs on.
- **Six kinds of map:** Start a town on a river, a wide river, a delta, the point where two rivers meet, a river bend with islands, or flat land. Each card shows the map you will get, and Another map draws a new one.
- **Road signs:** The whole interface is redrawn as road signs. Boards group what you can build and fold to a strip while you build, roads show their lanes, and `/` finds anything by name.
- **What to do next:** A new town's welcome sign walks through the first street, homes, work, and power. Later, arrow signs say what the town lacks and point the way there.
- **Families:** Houses are named after the family that lives there. Pick a person from the card to see their trip, job, and mood, and jump back to their home.
- **Town names:** Every town has a name you can change. It is saved and shared with the town.

### Changed

- **Council board:** What is left to decide stands at the top, each card reads from today's figures to choices to effects, and the board always fits the screen.
- **Trees:** Only tree-lined streets and planted beds have rows of trees now. Ordinary streets have a stray one here and there, and gardens grow their own.
- **Opening a town:** Towns by the sea open about five times as fast, and a sign covers the page until the town is drawn.
- **Views:** Twelve views replace the two lists. One shows at a time, each with a key that explains its colours.

- **Taxes follow quality:** Adults pay for where they live by its land value, and jobs pay by how educated their workers are. Children no longer pay. The money panel splits home and job taxes, buildings show what they pay and why, and a new Taxes view colours the city.
- **Land value:** Close shops, fire cover, and schools now raise it. Clean land with nothing nearby sits halfway.
- **Problem badges:** Buildings without power or water show a red badge with a bolt or a drop, grouped with a count when zoomed out. The power and water views tint lots by network instead of floating squares over buildings.
- Fire stations and schools cost three times as much to run.

## [0.0.1] - 2026-12-06

The first source preview covers the game from its first traffic sandbox to a village
that can grow into a town.

### Added

- **Road building:** Draw straight roads, curves, continuous curves, and whole grids. Roads snap to junctions and split at crossings. Drawing guides show length, angle, and cost before you build. Upgrade roads in place by clicking or drawing over them, or remove them with the bulldozer.
- **Zoning and growth:** Paint whole blocks or specific areas for homes, shops, and industry. The city cuts road-facing lots and adds alleys where needed. Demand controls what grows, and buildings on rezoned land close gradually instead of disappearing at once.
- **Citizens:** Households have homes, jobs, and daily trips. People walk short distances or drive, and drivers account for congestion. Inspect a citizen or follow their trip with the camera. Select a building to see how many people live or work there.
- **Families and schools:** Children are born, grow up, and look for homes of their own. Build primary and high schools; enrolled children walk or get a lift. Education affects access to jobs in dense buildings. The Schools view and inspector show enrollment and staffing.
- **Village and town:** New cities start as villages. At 1,500 residents, the town era unlocks main roads and high-density zoning. Existing buildings keep their original style.
- **Budget and utilities:** Collect taxes and a grant, pay for construction and upkeep, and see costs before building. Road-connected power grids supply buildings, and water pumps and towers serve high-density development. Fire stations send trucks through traffic to put out fires.
- **City data:** Map views show pollution, land value, traffic, happiness, and gaps in city services. Pollution and land value affect growth, while citizen happiness affects housing demand and whether people move out.
- **Saving and sharing:** Save a city locally or export a `.city` file to share between installations. If others can open the game at the same web address, you can also share a city by link. Opening a shared city makes an independent copy.
- **Edit history:** Undo or redo supported road and service construction edits with a map preview. The history stays with the save.
- **Presentation:** Added a low-poly city with varied buildings, yards, vehicles, and pedestrians. The day clock drives shadows and nighttime lights. Ambient traffic and birdsong follow the camera.

### Changed

- Reorganized the build menu around tool categories, with on-map previews, prices, and hints when the city cannot afford a build.
- Raised starting funds to $150,000 and the grant to $2,000 per game hour. Increased the output of coal, solar, and wind plants.
- Sped up the day clock to 18 game seconds per simulation second.
- Reduced rendering work and memory use in large cities by reusing traffic buffers and reducing the geometry sent to the graphics card. Saving now writes city data in one pass.

### Fixed

- Improved intersection rules to reduce cases where cars block each other in a loop. Fixed the road view so right-hand traffic appears on the correct side.
- Kept corner houses clear of main roads and preserved small pieces of land when dividing blocks into lots.
- Allowed free road edits while the city is in debt and stopped counting power supply from grids that serve no buildings.
- Fixed a case where redo history made a city save unloadable. Improved the top bar and toolbar layout in narrow windows.

### Save compatibility

- The current build reads save format 12 only. Local saves, `.city` files, and share links using formats before 12 do not open in this build.
