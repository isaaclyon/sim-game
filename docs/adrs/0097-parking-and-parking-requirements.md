# 0097. Parking and parking requirements

- Status: Accepted; implemented; a dollar of parking now feels like 10 to 30 seconds by thrift, scaled by schooling, the same as a fare
  ([policy spec](../POLICY-SPEC.md))
- Date: 2026-12-27
- Extends: [0072](0072-people-go-the-quickest-way.md), [0089](0089-a-road-is-a-cross-section.md),
  [0093](0093-side-lanes-and-doors.md)

## Context

Cars currently vanish into their destination building at the nearest junction regardless of how
much space the lot or street has, and car owners never face a trade-off between driving and land
use. Real cities spend enormous amounts of street and lot area on storing cars; parking minimums
shape density, setbacks, walkability and tax base, while scarce or priced parking is one of the
strongest levers for shifting trips to walking, bikes and buses.

## Decision

Parking matters from the village era onwards, modelled as deterministic capacity pools with
zero per-tick cost while cars are parked:

- **Three supply types:**
  1. **On-street parking (`StripKind::Parking = 8`).** A kerb strip in road designs (2.0–3.0 m,
     default 2.4 m). Plain streets and tree-lined streets include kerb parking on both sides by
     default; main roads, alleys, pedestrian streets and custom designs without a parking strip
     have none. Capacity per side is the 6 m stalls that fit in each stretch of kerb between
     junction mouths, crosswalks and the bus stops on that side; parked cars are drawn in them.
  2. **Off-street lot parking.** Every building records its off-street `stalls` when built.
     City-wide parking requirements (`ParkingPolicy`: stalls per 10 homes for residential, per 10
     jobs for commercial, offices and industry) reserve surface parking area (~22 m²/stall) out of
     new lots in `building/footprint.rs`, shrinking buildable area and capacity when minimums are
     high. Dense buildings can put up to half their required stalls underground/structured at a
     higher land-value threshold. Existing buildings keep the stalls they were built with.
  3. **Public parking lots and garages (`GarageKind`: `SurfaceLot`, `Garage`).** Roadside placed
     pieces in `World::sites`, bulldozable and undoable like parks and schools. Surface lots are
     available from the village era; multi-storey garages unlock in the town era.
- **Park-and-walk and visible cruising:**
  - Citizens store `parked_at: Option<ParkingSpot>` (`Building`, `Road` side, or `Garage`) and a
    seeded walking tolerance (`100–350 m` with per-person jitter).
  - On arrival by car, a driver takes a free stall at the destination building first, then kerb
    parking on its road, then nearby curbs or garages within their walking tolerance. If parked
    away from the destination, the car parks and the citizen walks the last leg (and walks back to
    their car when leaving).
  - When no stall is free within walking tolerance, the car visibly cruises along up to 3 nearby
    road legs checking for a freed stall or expanded-reach spot before parking at the nearest
    available overflow or junction so nobody is stranded.
- **Mode choice, pricing and car ownership:**
  - `world/modes.rs` adds expected parking walk time, smoothed destination cruising delay, and
    parking fees (curb and garage fees set in `ParkingPolicy`, converted to time) to `car_s`.
  - Parking fees collect revenue in `world/money.rs`.
  - New residents moving into areas with scarce home parking and walkable/transit access are drawn
    with lower car ownership (down to 30% from 85%).
- **Commands, saves and snapshots:**
  - `PlaceGarage { kind, x, y }` (`garage x y lot|deck` in command logs) and
    `SetParkingPolicy { res, com, off, ind, curb_fee, garage_fee }`
    (`parking res com off ind curb garage` in command logs).
  - Save version 32 appends parking state after v31's payload. Loading v12–v31 derives default
    off-street stalls for standing buildings and default policy.
  - A `parking` snapshot carries garages, occupied curbs, building stall occupancy and cruising
    counts for the Parking data view and parked-car rendering.

## Consequences

- High parking minimums make driving effortless but consume lot area, lowering density and taxes
  per metre of road. Low or zero minimums allow dense, walkable blocks while rewarding curb
  management, garages, bike lanes and buses.
- Parked cars do not occupy `Traffic` slots, keeping LA-scale tick cost flat.
- Existing replays will be re-blessed once parking is active from the start.
