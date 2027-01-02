//! Reads the command log text format described in `replay/mod.rs`.

use super::{
    ANSWERS, CLASSES, CommandLog, DISTRICT_POLICIES, DRAWINGS, GARAGES, LOG_VERSION, LogError,
    MODES, Outcome, PARKS, PICKS, PLANTS, POLICIES, QUARTERS, SCHOOLS, Start, TITLE, WATER, ZONES,
    design,
};
use crate::Command;
use crate::land::MapSettings;
use crate::road::{Design, Layout, RoadClass};

struct Line<'a> {
    number: usize,
    words: std::str::SplitWhitespace<'a>,
}

impl<'a> Line<'a> {
    fn fail<T>(&self, message: impl Into<String>) -> Result<T, LogError> {
        Err(LogError {
            line: self.number,
            message: message.into(),
        })
    }

    fn word(&mut self, what: &str) -> Result<&'a str, LogError> {
        match self.words.next() {
            Some(w) => Ok(w),
            None => self.fail(format!("missing {what}")),
        }
    }

    fn keyword(&mut self, expected: &str) -> Result<(), LogError> {
        let w = self.word(expected)?;
        if w == expected {
            Ok(())
        } else {
            self.fail(format!("expected `{expected}`, found `{w}`"))
        }
    }

    fn number<T: std::str::FromStr>(&mut self, what: &str) -> Result<T, LogError> {
        let w = self.word(what)?;
        match w.parse() {
            Ok(v) => Ok(v),
            Err(_) => self.fail(format!("`{w}` is not a valid {what}")),
        }
    }

    /// Points to the end of the line, one at least.
    fn path(&mut self) -> Result<Vec<(f32, f32)>, LogError> {
        let [x, y] = self.coords()?;
        let mut path = vec![(x, y)];
        while self.words.clone().next().is_some() {
            let [x, y] = self.coords()?;
            path.push((x, y));
        }
        Ok(path)
    }

    fn coords<const N: usize>(&mut self) -> Result<[f32; N], LogError> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.number("coordinate")?;
        }
        Ok(out)
    }

    fn named<T: Copy>(&mut self, table: &[(T, &str)], what: &str) -> Result<T, LogError> {
        let w = self.word(what)?;
        match table.iter().find(|(_, n)| *n == w) {
            Some((v, _)) => Ok(*v),
            None => self.fail(format!("unknown {what} `{w}`")),
        }
    }

    fn class(&mut self) -> Result<RoadClass, LogError> {
        let number = self
            .words
            .clone()
            .next()
            .and_then(|w| w.strip_prefix(design::WORD));
        if let Some(number) = number.and_then(|n| n.parse().ok()) {
            self.words.next();
            // `World::apply` looks it up.
            return Ok(RoadClass::Custom(Design::unknown(number, false)));
        }
        self.named(&CLASSES, "road class")
    }

    fn layout(&mut self) -> Result<Layout, LogError> {
        let main = self.named(&[(false, "street"), (true, "main")], "kind of road")?;
        let mut strips = Vec::new();
        for w in self.words.by_ref() {
            match design::strip(w) {
                Some(s) => strips.push(s),
                None => return self.fail(format!("unknown strip `{w}`")),
            }
        }
        Ok(Layout { main, strips })
    }

    fn done(mut self) -> Result<(), LogError> {
        match self.words.next() {
            Some(w) => self.fail(format!("unexpected `{w}`")),
            None => Ok(()),
        }
    }

    fn command(&mut self) -> Result<Command, LogError> {
        let kind = self.word("command")?;
        Ok(match kind {
            "spawn" => Command::SpawnAgents {
                count: self.number("count")?,
            },
            design::WORD => Command::DefineRoad {
                layout: self.layout()?,
            },
            "road" => {
                let [ax, ay, bx, by] = self.coords()?;
                let class = self.class()?;
                Command::BuildRoad {
                    ax,
                    ay,
                    bx,
                    by,
                    class,
                }
            }
            "curve" => {
                let [ax, ay, cx, cy, bx, by] = self.coords()?;
                let class = self.class()?;
                let chain = self.words.clone().next() == Some("chain");
                if chain {
                    self.words.next();
                }
                Command::BuildCurve {
                    ax,
                    ay,
                    cx,
                    cy,
                    bx,
                    by,
                    class,
                    chain,
                }
            }
            "roadgrid" => {
                let [ox, oy, ux, uy, cell] = self.coords()?;
                let cols = self.number("column count")?;
                let rows = self.number("row count")?;
                let class = self.class()?;
                let bend = self.words.clone().next() == Some("bend");
                if bend {
                    self.words.next();
                }
                Command::BuildGrid {
                    ox,
                    oy,
                    ux,
                    uy,
                    cell,
                    cols,
                    rows,
                    class,
                    bend,
                }
            }
            "via" => {
                let [x, y] = self.coords()?;
                let line = self.number("line")?;
                Command::PlaceVia { line, x, y }
            }
            "stop" => {
                let [x, y] = self.coords()?;
                let line = self.number("line")?;
                if self.words.clone().next() == Some("loop") {
                    self.words.next();
                    Command::StartLoop { line, x, y }
                } else {
                    Command::PlaceStop { line, x, y }
                }
            }
            "class" => {
                let [x, y] = self.coords()?;
                let class = self.class()?;
                Command::SetRoadClass { x, y, class }
            }
            "refit" => Command::RefitRoads {
                from: self.class()?,
                to: self.class()?,
            },
            "delete" => {
                let [x, y] = self.coords()?;
                Command::DeleteRoad { x, y }
            }
            "paint" => {
                let [ax, ay, bx, by] = self.coords()?;
                let zone = self.named(&ZONES, "zone")?;
                Command::PaintZone {
                    ax,
                    ay,
                    bx,
                    by,
                    zone,
                }
            }
            "fill" => {
                let [x, y] = self.coords()?;
                let zone = self.named(&ZONES, "zone")?;
                Command::FillBlock { x, y, zone }
            }
            "zone" => {
                let pick = self.named(&PICKS, "zoning pick")?;
                let zone = self.named(&ZONES, "zone")?;
                let path = self.path()?;
                Command::ZoneSweep { pick, path, zone }
            }
            "quarter" => {
                let kind = self.named(&QUARTERS, "kind of quarter")?;
                let seed = self.number("seed")?;
                let outline = self.path()?;
                Command::LayOut {
                    kind,
                    outline,
                    seed,
                }
            }
            "plant" => {
                let [x, y] = self.coords()?;
                let kind = self.named(&PLANTS, "plant kind")?;
                Command::PlacePlant { kind, x, y }
            }
            "line" => {
                let [ax, ay, bx, by] = self.coords()?;
                Command::BuildLine { ax, ay, bx, by }
            }
            "water" => {
                let [x, y] = self.coords()?;
                let kind = self.named(&WATER, "water kind")?;
                Command::PlaceWater { kind, x, y }
            }
            "crosswalk" => {
                let [x, y] = self.coords()?;
                Command::PlaceCrosswalk { x, y }
            }
            "station" => {
                let [x, y] = self.coords()?;
                Command::PlaceStation { x, y }
            }
            "grow" => Command::GrowArea {
                kind: self.named(&QUARTERS, "kind of quarter")?,
                seed: self.number("seed")?,
                outline: self.path()?,
            },
            "answer" => Command::AnswerArea {
                area: self.number("area")?,
                phase: self.number("phase")?,
                answer: self.named(&ANSWERS, "answer")?,
            },
            "let-grow" => Command::LetGrow {
                area: self.number("area")?,
                steady: self.named(&MODES, "way to grow")?,
            },
            "reserve" => Command::KeepReserve {
                dollars: self.number("dollars")?,
            },
            "not-now" => Command::NotNow {
                request: self.number("request")?,
            },
            "park" => {
                let [x, y] = self.coords()?;
                let kind = self.named(&PARKS, "park kind")?;
                Command::PlacePark { kind, x, y }
            }
            "railstation" => {
                let [x, y] = self.coords()?;
                Command::PlaceRailStation { x, y }
            }
            "garage" => {
                let [x, y] = self.coords()?;
                let kind = self.named(&GARAGES, "garage kind")?;
                Command::PlaceGarage { kind, x, y }
            }
            "parking" => {
                let res: u8 = self.number("residential requirement")?;
                let com: u8 = self.number("commercial requirement")?;
                let off: u8 = self.number("office requirement")?;
                let ind: u8 = self.number("industrial requirement")?;
                let curb_fee: u8 = self.number("curb fee")?;
                let garage_fee: u8 = self.number("garage fee")?;
                Command::SetParkingPolicy(crate::world::ParkingPolicy {
                    res,
                    com,
                    off,
                    ind,
                    curb_fee,
                    garage_fee,
                })
            }
            "school" => {
                let [x, y] = self.coords()?;
                let kind = self.named(&SCHOOLS, "school kind")?;
                Command::PlaceSchool { kind, x, y }
            }
            "budget" => {
                let [x, y] = self.coords()?;
                let units = self.number("units")?;
                Command::SetUnits { x, y, units }
            }
            "undo" => Command::Undo,
            "redo" => Command::Redo,
            "unlock" => Command::UnlockAll,
            "fires" => Command::SetFires {
                on: self.named(&[(true, "on"), (false, "off")], "fires setting")?,
            },
            "enact" => Command::Enact {
                policy: self.named(&POLICIES, "policy")?,
                level: self.number("level")?,
            },
            "enact-in" => Command::EnactIn {
                district: self.number("district")?,
                policy: self.named(&DISTRICT_POLICIES, "district policy")?,
                level: self.number("level")?,
            },
            "farm" => Command::Farm {
                action: self.number("action")?,
                path: self.path()?,
            },
            "district" => Command::DrawDistrict {
                erase: self.named(&DRAWINGS, "drawing")?,
                path: self.path()?,
            },
            other => return self.fail(format!("unknown command `{other}`")),
        })
    }
}

pub(super) fn parse(text: &str) -> Result<CommandLog, LogError> {
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(number, l)| Line {
            number,
            words: l.split_whitespace(),
        });
    let last = text.lines().count();
    let mut next = |what: &str| {
        lines.next().ok_or_else(|| LogError {
            line: last,
            message: format!("missing {what} line"),
        })
    };

    let mut title = next("title")?;
    for word in TITLE.split_whitespace() {
        title.keyword(word)?;
    }
    let version: u32 = title.number("version")?;
    if version != LOG_VERSION {
        return title.fail(format!(
            "unsupported command log version {version}; this build reads version {LOG_VERSION}"
        ));
    }
    title.done()?;

    let mut seed_line = next("seed")?;
    seed_line.keyword("seed")?;
    let seed = seed_line.number("seed")?;
    seed_line.done()?;
    let mut grid = next("map")?;
    let (start, cols, rows) = match grid.word("map")? {
        "grid" => (
            Start::Grid,
            grid.number("column count")?,
            grid.number("row count")?,
        ),
        "custom" => {
            let (cols, rows) = (grid.number("column count")?, grid.number("row count")?);
            let s = MapSettings {
                water: grid.number("water")?,
                shoreline: grid.number("shoreline")?,
                lakes: grid.number("lakes")?,
                relief: grid.number("relief")?,
                cliffs: grid.number("cliffs")?,
                forest: grid.number("forest")?,
                warmth: grid.number("warmth")?,
                lushness: grid.number("lushness")?,
            }
            .clamped();
            (Start::Custom(s), cols, rows)
        }
        other => match super::MAPS.iter().find(|(_, word)| *word == other) {
            Some(&(kind, _)) => (
                Start::Map(kind),
                grid.number("column count")?,
                grid.number("row count")?,
            ),
            None => {
                let words = super::MAPS.map(|(_, word)| format!("`{word}`")).join(", ");
                return grid.fail(format!(
                    "expected {words}, `custom` or `grid`, found `{other}`"
                ));
            }
        },
    };
    let outside = match grid.words.next() {
        Some("outside") if start != Start::Grid => true,
        Some(word) => return grid.fail(format!("expected the end of the line, found `{word}`")),
        None => false,
    };

    let mut log = CommandLog::new(seed, cols, rows);
    log.start = start;
    log.outside = outside;
    if outside
        && let Some(&(only, word)) =
            (super::ONLY.iter()).find(|o| grid.words.clone().next() == Some(o.1))
    {
        grid.keyword(word)?;
        log.connections = only;
    }
    if outside && grid.words.clone().next() == Some("farms") {
        grid.keyword("farms")?;
        log.agriculture = Some(grid.number("agriculture")?);
    }
    grid.done()?;
    let mut previous = 0;
    loop {
        let mut line = next("end")?;
        let first = line.word("tick")?;
        if first == "end" {
            log.end = line.number("end tick")?;
            if log.end < previous {
                return line.fail("`end` comes before the last command");
            }
            line.done()?;
            break;
        }
        let Ok(tick) = first.parse::<u64>() else {
            return line.fail(format!("expected a tick or `end`, found `{first}`"));
        };
        if tick < previous {
            return line.fail("ticks must not decrease");
        }
        previous = tick;
        let cmd = line.command()?;
        line.done()?;
        log.commands.push((tick, cmd));
    }

    if let Some(mut line) = lines.next() {
        line.keyword("expect")?;
        line.keyword("hash")?;
        let hex = line.word("hash")?;
        let Ok(hash) = u64::from_str_radix(hex, 16) else {
            return line.fail(format!("`{hex}` is not a hexadecimal hash"));
        };
        line.keyword("population")?;
        let population = line.number("population")?;
        line.keyword("buildings")?;
        let buildings = line.number("building count")?;
        line.keyword("trips")?;
        let trips = line.number("trip count")?;
        line.done()?;
        log.expect = Some(Outcome {
            hash,
            population,
            buildings,
            trips,
        });
    }
    if let Some(line) = lines.next() {
        return line.fail("unexpected line after `expect`");
    }
    Ok(log)
}
