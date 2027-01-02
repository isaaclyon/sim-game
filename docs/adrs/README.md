# Architecture Decision Records

Short records of decisions that shape the codebase. Each one says what we decided, why, and what
it costs us. When a decision changes, add a new ADR that supersedes the old one rather than
rewriting history; mark the old one `Superseded by NNNN`.

| # | Decision | Status |
|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-rust-sim-with-browser-frontend.md) | Rust sim compiled to WASM, browser frontend | Accepted |
| [0003](0003-sim-and-rendering-are-separate.md) | Sim and rendering are separate: commands in, snapshots out | Road snapshot cardinality superseded by 0015, its speed field by 0017; agent format by 0026; frame pacing and buffer reuse amended; otherwise accepted |
| [0004](0004-deterministic-fixed-timestep-sim.md) | Deterministic fixed-timestep sim | Accepted |
| [0005](0005-data-oriented-storage.md) | Data-oriented storage with append-only ids | Accepted; agent removal completed by 0021 |
| [0006](0006-agents-pathfinding-and-traffic-model.md) | Agents, pathfinding and traffic model | Accepted; pathfinding superseded by 0010; citizen lifecycle and recovery by 0021 |
| [0007](0007-three-js-rendering-approach.md) | Three.js rendering approach | Deprecated |
| [0008](0008-permissive-licenses-only.md) | Permissive-license dependencies only | Accepted |
| [0009](0009-intersection-rules.md) | Intersection rules | Accepted; ms/tick target superseded by 0011 |
| [0010](0010-congestion-aware-routing-and-detours.md) | Congestion-aware routing and detours | Accepted; long-trip search narrowed by 0017; cost superseded by 0024 and 0071; detours limited by 0071 |
| [0011](0011-absolute-tick-budget.md) | Absolute tick budget for traffic | Accepted |
| [0012](0012-la-scale-target.md) | Scale target: Los Angeles at rush hour, 10x speed | Accepted |
| [0013](0013-road-deletion-tombstones.md) | Road deletion uses tombstones | Bulldoze preview shape superseded by 0015; citizen recovery by 0021; otherwise accepted |
| [0014](0014-zone-grid.md) | Zones live on a fixed grid, independent of blocks | Accepted; painted density superseded by 0109 and 0110 |
| [0015](0015-curved-road-snapshots.md) | Curved roads use simulation-sampled segment snapshots | Accepted; road speed field superseded by 0017 |
| [0016](0016-blocks-lots-and-alleys.md) | Blocks are derived road faces; lots are zone-cell sets; the sim adds alleys | Accepted; lots superseded by 0018, retiring lots by 0086 |
| [0017](0017-road-classes-and-main-road-routing.md) | Road classes and main-road routing | Accepted; class kept by followed roads superseded by 0048; main-road reach by 0071 |
| [0018](0018-lots-cut-along-roads.md) | Lots are shapes cut along roads; buildings take their shape from lots | Industrial frontage and buildings superseded by 0019; low-density commercial footprints by 0031; residential frontage by 0043; even strips on two sides by 0090; otherwise accepted |
| [0019](0019-industrial-lot-variety.md) | Industrial lots combine neighbouring frontage strips | Industrial footprint fallback superseded by 0020; snapshot extended with `front` by 0027; otherwise accepted |
| [0020](0020-rectangular-industrial-halls.md) | Industrial halls stay rectangular | Accepted |
| [0021](0021-citizens-households-and-trips.md) | Citizens, households, homes, jobs and trips | Accepted; residents of repainted buildings superseded by 0023; walking and travel slots by 0026; industrial job-capacity tuning by 0028; low-density commercial capacity by 0030; first-activity timing by 0047 |
| [0022](0022-citizen-inspection-query.md) | Citizen inspection is a read-only query for one selected citizen | Accepted; pedestrian picking superseded by 0026 |
| [0023](0023-gradual-closure-of-rezoned-buildings.md) | Gradual closure of rezoned buildings | Accepted; replacement growth gated by demand in 0025; homes that may stay, 0109 |
| [0024](0024-per-driver-route-noise.md) | Per-driver route noise | Accepted; queue delay superseded by 0071 |
| [0025](0025-rci-demand-gates-growth.md) | R/C/I demand gates growth | Accepted |
| [0026](0026-walking-trips-and-household-cars.md) | Walking trips and household cars | Accepted |
| [0027](0027-display-only-scenery-and-building-kit.md) | Display-only scenery, building kit and agent looks | Accepted |
| [0028](0028-industrial-employment-density.md) | Industrial employment density | Accepted; industrial minimum job counts superseded by 0030 |
| [0029](0029-building-inspection-query.md) | Building inspection is a read-only query for one selected building | Accepted |
| [0030](0030-small-workplace-capacity.md) | Small-workplace employment capacity | Low-density commercial staffing rate superseded by 0032; otherwise accepted |
| [0031](0031-small-low-density-shops.md) | Low-density commerce grows small shops, not full-lot blocks | Accepted |
| [0032](0032-compact-shop-staffing.md) | Compact shops support small teams | Accepted |
| [0033](0033-single-city-state-saves.md) | Save one complete city locally and resume it on return | Accepted; implemented |
| [0034](0034-command-log-replay-tests.md) | Replay regression tests from saved command logs | Accepted; implemented |
| [0035](0035-share-cities-as-forked-copies.md) | Share cities as files and links that open as independent copies | Accepted; implemented |
| [0036](0036-money-build-costs-taxes-upkeep.md) | Money: build costs, taxes and upkeep on an empty starting map | Accepted; implemented; free followed legs superseded by 0048; starting funds and grant amended |
| [0037](0037-pollution-and-land-value-steer-growth.md) | Pollution lowers land value, and land value steers growth | Accepted |
| [0038](0038-sim-owned-drawing-guides.md) | Drawing guides are planned by the sim and travel as raw points with snap flags | Accepted; amended (snap reach follows zoom) |
| [0039](0039-road-edit-history.md) | Road edit history lives in the sim and is saved with the city | Superseded by 0051 |
| [0040](0040-straight-joins.md) | Straight roads that meet end to end in a line become one road | Join scope superseded by 0079; otherwise accepted |
| [0041](0041-power-grids-follow-roads.md) | Power grids follow roads and gate growth | Accepted; free plants superseded by 0052 |
| [0042](0042-roadside-pieces-snap-to-roads.md) | Roadside pieces snap to the road and face it | Accepted |
| [0043](0043-residential-lot-variety.md) | Residential lots mix standard and wider frontages | Accepted; widths revised by 0090 |
| [0044](0044-coal-plants-pollute.md) | Coal plants pollute | Accepted |
| [0045](0045-bulldozer-demolishes-buildings.md) | The bulldozer demolishes buildings | Accepted |
| [0046](0046-continuous-curves.md) | Continuous curves use sim-guided continuation drafts | Accepted |
| [0047](0047-move-ins-follow-daily-schedules.md) | Move-ins follow daily schedules | Accepted |
| [0048](0048-drawing-over-roads-changes-their-class.md) | Drawing a road over existing roads changes their class | Widening superseded by 0079; otherwise accepted |
| [0049](0049-grid-tool.md) | The grid tool is one sim command planned edge by edge | Accepted; implemented |
| [0050](0050-click-to-change-road-class.md) | Clicking a road changes its class | Widening superseded by 0079; otherwise accepted |
| [0051](0051-road-edit-history-revised.md) | Edit history records before-and-after shapes and replays them as new edits | Accepted; join pass superseded by 0079; supersedes 0039 |
| [0052](0052-water-follows-roads-and-supplies-dense-buildings.md) | Water follows roads and supplies dense buildings | Accepted; implemented |
| [0053](0053-fire-stations-send-trucks-through-traffic.md) | Fire stations send real trucks through traffic | Accepted; implemented |
| [0054](0054-children-births-and-growing-up.md) | Children are citizens who are born, grow up and move out | Accepted; implemented |
| [0055](0055-schools-and-education-levels.md) | Schools teach children, and education shapes who fills jobs | Accepted; amended; slices 1 to 5 implemented; extended by 0056 |
| [0056](0056-taxes-follow-city-quality-and-services-have-budgets.md) | Taxes follow city quality, and each service building has a budget | Accepted; slices 1 (by 0060) and 2 implemented |
| [0057](0057-data-overlays-for-traffic-and-services.md) | Data overlays show road congestion and service gaps | Accepted; implemented |
| [0058](0058-citizen-happiness-steers-demand-and-move-outs.md) | Citizen happiness steers housing demand and move-outs | Accepted; implemented |
| [0059](0059-eras-village-and-town.md) | The city has an era; buildings keep the era they were built in | Accepted; implemented |
| [0060](0060-land-value-starts-halfway-and-sets-taxes.md) | Land value starts halfway, amenities raise it, and it sets home taxes | Accepted; implemented |
| [0061](0061-town-names-and-problem-signs.md) | Towns have names saved beside the world, and the sim says what they lack | School signs, and never proposing a plan, superseded by 0116; otherwise accepted |
| [0062](0062-tree-lined-streets.md) | Tree-lined streets are a road class: quieter, and dearer land beside them | Accepted; implemented |
| [0063](0063-rebuild-lot-owners-on-load.md) | Save the lots and rebuild the cell owner index on load | Accepted; implemented |
| [0064](0064-four-lane-main-roads.md) | Main roads have two lanes each way, as two queues per direction | Accepted |
| [0065](0065-cars-brake-and-steer.md) | Cars brake, slow for turns and steer round them along curves | Accepted |
| [0066](0066-one-way-streets.md) | One-way streets are a road class with a direction | Accepted |
| [0067](0067-flats-over-shops.md) | Flats over shops are one zone, homes and a workplace at once | Accepted; the brush superseded by 0111 |
| [0068](0068-pedestrian-streets.md) | Pedestrian streets are roads that no car may use | Accepted |
| [0069](0069-bus-lines-of-roadside-stops.md) | Bus lines are roadside stops, and buses drive in the traffic | Route amended by 0078 |
| [0070](0070-bikes-and-bike-lanes.md) | People ride bikes, farther where the streets are calm | Accepted |
| [0071](0071-routes-cost-what-trips-take.md) | Routes cost what trips really take: turns, junctions and standing cars | Accepted; implemented |
| [0072](0072-people-go-the-quickest-way.md) | People go whichever way gets them there soonest | Accepted; implemented |
| [0073](0073-each-plant-has-its-moment.md) | Each power plant has its moment, and batteries keep power for the night | Accepted; implemented |
| [0074](0074-the-land-is-a-height-field-with-a-river.md) | The land is a saved height field, and the first thing in it is a river | Accepted; saved heights superseded by 0103 |
| [0075](0075-offices-and-stores.md) | Offices are a zone of their own, and stores are shops again | Accepted; implemented |
| [0076](0076-townhouses.md) | Townhouses are a zone of narrow lots, one house to each | Accepted; implemented; the brush superseded by 0109 |
| [0077](0077-bus-lanes-are-a-main-road.md) | A road with bus lanes is a main road whose kerb lanes cars keep out of | Accepted; implemented |
| [0078](0078-bus-route-points.md) | New bus lines loop and can pass through a road without stopping | Accepted; implemented |
| [0079](0079-wider-roads.md) | A wider road takes land up to the outside of its sidewalks | Test for placed pieces extended by 0085; otherwise accepted |
| [0080](0080-kinds-of-map.md) | A new town starts on one of six kinds of map, drawn from a seed and checked | Accepted; implemented; saving heights superseded by 0103 |
| [0081](0081-shifts-and-outings.md) | A shift belongs to the job, and outings go to venues | Accepted; implemented |
| [0082](0082-public-spaces.md) | Public spaces are roadside destinations and neighbourhood amenities | Accepted; implemented |
| [0083](0083-zoning-follows-lots.md) | Zoning picks blocks, street sides and lots, never free-hand shapes | Accepted; implemented |
| [0084](0084-roads-of-your-own-design.md) | A player's road is a list of lanes the city keeps, and the road names it by number | Accepted; implemented |
| [0085](0085-roads-keep-off-placed-pieces.md) | Roads keep off placed pieces | Accepted; implemented |
| [0086](0086-a-building-keeps-a-lot-that-still-fits.md) | A building keeps its lot while the lot still fits between the roads | Accepted; implemented |
| [0087](0087-homes-show-their-condition.md) | Homes show their condition | Accepted; implemented |
| [0088](0088-push-button-crosswalks.md) | Push-button crosswalks between junctions | Accepted; implemented |
| [0089](0089-a-road-is-a-cross-section.md) | A road is a cross-section whose strips are obeyed, with numbered tracks | Proposed; stages 1 to 4 built |
| [0090](0090-blocks-are-cut-in-many-ways.md) | Blocks are cut in many ways, each by its place | Accepted; implemented |
| [0091](0091-avenues-and-junctions-that-fit.md) | Avenues of up to four lanes each way, and junctions sized from the roads that meet | Accepted; implemented |
| [0092](0092-dividers-part-lanes-into-groups.md) | Dividers part a road's lanes into groups | Accepted; implemented |
| [0093](0093-side-lanes-and-doors.md) | Cars stop at the door on side lanes | Accepted; implemented |
| [0094](0094-crossings-in-stages-and-platforms.md) | Crossings in stages, and bus stops inside the road | Accepted; implemented |
| [0095](0095-turn-lanes-in-the-median.md) | Turn lanes take the median's place near junctions | Accepted; implemented |
| [0096](0096-crowds-slow-people-and-every-road-of-a-design-changes-at-once.md) | Crowds slow people, and every road of a design changes at once | Accepted; implemented |
| [0097](0097-parking-and-parking-requirements.md) | Parking and parking requirements | Accepted; implemented |
| [0098](0098-the-council-decides-policy-in-sessions.md) | The council decides policy in sessions | Accepted; implemented |
| [0099](0099-districts-are-ground-the-mayor-draws.md) | Districts are ground the mayor draws | Accepted; implemented |
| [0100](0100-hills-are-the-same-land-raised.md) | Hills are the same land, raised | Accepted; implemented; how hills are made and saved superseded by 0103 |
| [0101](0101-the-sea-is-deep-water-and-beaches-lie-on-it.md) | The sea is deep water, and beaches lie on its shore | Accepted; implemented; amends 0074, 0080, 0082 |
| [0102](0102-dynamic-maps-cliffs-lakes-and-biomes.md) | Dynamic maps with cliffs, lakes and biomes | Accepted; relief, cliffs, saves and land past the map superseded by 0103 |
| [0103](0103-rivers-wear-the-land-and-saves-remake-it.md) | Rivers wear the land, it goes on past the map, and a save makes it again | Accepted; implemented; supersedes parts of 0074, 0080, 0100, 0102; the river among hills and steep slopes superseded by 0105 |
| [0104](0104-everyone-moves-in-by-a-road-from-outside.md) | Everyone moves in by a road from outside | Accepted; implemented |
| [0105](0105-rivers-keep-to-valleys-tops-stand-out-and-streams-are-for-looks.md) | Rivers keep to valleys, tops stand out, and streams are for looks | Accepted; implemented; supersedes parts of 0103 |
| [0106](0106-the-highway-brings-workers-and-goods.md) | The highway brings workers and goods | Accepted; implemented |
| [0107](0107-rock-stands-on-steep-ground-and-points-of-the-coast.md) | Rock stands on steep ground and on points of the coast | Accepted; implemented |
| [0108](0108-a-quarter-is-laid-out-by-one-seeded-command.md) | A quarter is laid out by one seeded command | Accepted; all fifteen kinds implemented |
| [0109](0109-homes-grow-denser-by-themselves.md) | Homes grow denser by themselves | Accepted; implemented; work in 0110 |
| [0110](0110-work-grows-with-the-town-and-builders-take-time.md) | Work grows with the town, and builders take time | Accepted; implemented |
| [0111](0111-mixed-use-is-something-land-allows.md) | Mixed use is something land allows | Accepted; implemented |
| [0112](0112-shops-gather-where-people-pass.md) | Shops gather where people pass | Accepted; implemented |
| [0113](0113-a-map-has-a-past.md) | A map has a past | Accepted; field use superseded by 0114 |
| [0114](0114-agriculture.md) | Fields are resources, farmyards face roads | Accepted; implemented |
| [0115](0115-eight-days-make-a-year.md) | Eight days make a year, and weather is a picture of it | Accepted; implemented |
| [0116](0116-residents-ask-for-things.md) | Residents ask for things, at a spot of their own | Accepted; implemented for parks and schools |
| [0117](0117-buildings-take-time-to-build.md) | Buildings take time to build | Accepted; implemented |
| [0118](0118-trains-cross-the-map.md) | Trains cross the map, and their station is a second way in | Accepted; implemented |
| [0119](0119-developers-build-a-quarter-a-block-at-a-time.md) | Developers build a quarter a block at a time, and ask first | Accepted; first version implemented |
| [0120](0120-the-town-runs-trains-on-the-states-line.md) | The town adds stations to the state's line and pays for trains of its own | Accepted; implemented |
| [0121](0121-a-steady-area-builds-without-asking.md) | A steady area builds without asking while the town can serve and pay for it | Accepted; implemented |
| [0122](0122-the-council-sets-taxes-and-a-town-costs-money-to-run.md) | The council sets taxes, and a town costs money to run | Accepted; implemented; amends 0056 |
| [0123](0123-a-town-has-a-highway-a-railway-or-both.md) | A town has a highway, a railway or both | Accepted; implemented; amends 0104, 0118 |

ADRs are only for decisions that are hard to reverse. See [AGENTS.md](AGENTS.md) for when to
write one and how.
