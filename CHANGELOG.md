# Changelog

What changed in each release. Changes waiting for the next one are in [`changes/`](changes/README.md);
the [release policy](docs/RELEASING.md) says how they get here.

<!-- releases -->

## [0.1.0] - 2027-01-01

- Breaking: Towns saved by 0.0.1 do not open in this version. Start a new one.
- **A name:** The game is called Greenfield for now.
- **The highway:** People, workers and goods arrive by a road from outside, so your first street starts there.
- **Trains:** A railway crosses the map with a station of its own. Once you are a town, add stations and pay for trains.
- **Buses and bikes:** Draw bus lines stop by stop. People walk, cycle, drive or ride, whichever is quickest.
- **Parking:** Cars stand at the kerb, in driveways, and in the lots and garages you build.
- **Quarters:** Outline some land and lay out a whole neighborhood at once, from an old town to an office park. Ask for another version until you like it.
- **Growth areas:** Or let developers build a quarter a block at a time. They ask you first, or go on by themselves while the town can serve and pay for it.
- **Homes and work grow by themselves:** Houses give way to townhouses and apartments as land gains value, and shops, offices and industry grow with the town. Shops gather where people pass.
- **Offices and mixed use:** Zone offices, and let land hold flats over shops.
- **Zoning by lot:** Paint whole blocks, one side of a street, single lots or an open area, and see what will change before you do it.
- **Construction:** Buildings take time to go up, with sites to watch.
- **Road signs:** The whole interface is redrawn as road signs, and `/` finds anything by name.
- **What to do next:** A welcome sign walks you through the first street, homes, work and power. Later, arrow signs say what the town lacks and point the way.
- **Families and town names:** Houses are named after the family that lives there. Pick a person from the card to see their trip, job and mood. Every town has a name you can change.
- **Views:** Twelve map views, each with a key that explains its colors.
- **Sound and music:** Streets, shops, weather and the riverbank sound as they look, and music follows the hour and the size of your town. Set each volume in the menu.
- **Land to choose:** Start a town on one of twelve kinds of map, among them rivers, lakes, hills, coasts and a delta. Sliders shape the water, height, cliffs, forest and farmland, and a picture shows what you will get.
- **Hills and sea:** Land rises and falls, roads bridge rivers, and beaches lie on sandy shores.
- **Land with a past:** New maps start with faint farm lanes, fields and the posts of an old river crossing. Roads along them cost up to half as much, homes fill in there first, and a grid bends to meet them. Hold Shift for a straight one.
- **Farms:** Fields around the town are worked through the year. Zone farms to prepare land, or protect fields from building.
- **Seasons and weather:** Eight days make a year, with blossom, harvest, falling leaves, fog and snow.
- **Always daytime:** A setting in the menu keeps it light outside while the clock runs on.
- **Design your own roads:** Put lanes, trees, medians, bus and bike lanes and sidewalks side by side, and change every road of a design at once.
- **More kinds of street:** Tree-lined, one-way, pedestrian, bike-lane and bus-lane roads, avenues of up to four lanes each way, turn lanes, and push-button crosswalks.
- **Wider roads take land:** Widening a road shows which buildings it would demolish before you agree.
- **Cars drive better:** They brake, steer round corners and choose routes by how long trips really take.
- **Parks:** Build pocket parks, parks, plazas, playgrounds and beaches, and watch people use them.
- **Requests:** Residents ask for parks and schools at a spot that would help them.
- **Council and districts:** Decide on fares, parking and calm streets, for the whole town or a district you draw.
- **More ways to make power:** Gas, geothermal and nuclear plants, and batteries that keep power for the night.
- **Taxes follow quality:** Adults pay by the land value of their home, and jobs by how educated their workers are. Buildings show what they pay and why.
- **Land value:** Shops, fire cover and schools nearby raise it. Homes show whether they are well kept or run-down.
- Fire stations and schools cost three times as much to run.
- **Set taxes:** The council decides on low, normal or high taxes for homes, for shops and offices, and for industry. High home taxes make adults less happy, and high business taxes keep new shops, offices and factories away.
- **Running a town costs money:** Each resident after the first 500 costs $2.50 an hour. Saved towns will earn much less than before, so check your hourly figure.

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
