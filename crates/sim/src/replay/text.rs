//! Writes a command log as the text `parse` reads.

use std::fmt::{self, Write};

use super::*;

/// Written as the format in the module docs; `parse` reads it back unchanged.
impl fmt::Display for CommandLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{TITLE} {LOG_VERSION}")?;
        writeln!(f, "seed {}", self.seed)?;
        let mut outside = String::new();
        if self.outside || self.agriculture.is_some() {
            outside.push_str(" outside");
            if let Some((_, only)) = ONLY.iter().find(|o| o.0 == self.connections) {
                write!(outside, " {only}")?;
            }
            if let Some(a) = self.agriculture {
                write!(outside, " farms {a}")?;
            }
        }
        match self.start {
            Start::Grid => writeln!(f, "grid {} {}", self.cols, self.rows)?,
            Start::Map(kind) => {
                let word = name(&MAPS, kind);
                writeln!(f, "{word} {} {}{outside}", self.cols, self.rows)?;
            }
            Start::Custom(s) => {
                write!(f, "custom {} {}", self.cols, self.rows)?;
                for v in [
                    s.water,
                    s.shoreline,
                    s.lakes,
                    s.relief,
                    s.cliffs,
                    s.forest,
                    s.warmth,
                    s.lushness,
                ] {
                    write!(f, " {v}")?;
                }
                writeln!(f, "{outside}")?;
            }
        }
        for (tick, cmd) in &self.commands {
            writeln!(f, "{tick} {}", command_text(cmd))?;
        }
        writeln!(f, "end {}", self.end)?;
        if let Some(e) = self.expect {
            writeln!(
                f,
                "expect hash {:016x} population {} buildings {} trips {}",
                e.hash, e.population, e.buildings, e.trips
            )?;
        }
        Ok(())
    }
}

pub(super) fn name<T: PartialEq + Copy>(table: &[(T, &'static str)], value: T) -> &'static str {
    table
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, n)| *n)
        .expect("every value is named")
}

/// `design3` is the fourth design the log defines.
fn class_name(class: RoadClass) -> String {
    match class {
        RoadClass::Custom(d) => format!("{}{}", design::WORD, d.layout),
        _ => name(&CLASSES, class).to_owned(),
    }
}

fn command_text(cmd: &Command) -> String {
    let mut s = String::new();
    let mut nums = |word: &str, values: &[f32]| {
        s.push_str(word);
        for v in values {
            write!(s, " {v}").expect("writing to a String");
        }
    };
    match *cmd {
        Command::SpawnAgents { count } => format!("spawn {count}"),
        Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class,
        } => {
            nums("road", &[ax, ay, bx, by]);
            s + " " + &class_name(class)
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
        } => {
            nums("curve", &[ax, ay, cx, cy, bx, by]);
            s + " " + &class_name(class) + if chain { " chain" } else { "" }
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
        } => {
            nums("roadgrid", &[ox, oy, ux, uy, cell]);
            let bend = if bend { " bend" } else { "" };
            format!("{s} {cols} {rows} {}{bend}", class_name(class))
        }
        Command::DefineRoad { ref layout } => design::text(layout),
        Command::RefitRoads { from, to } => {
            format!("refit {} {}", class_name(from), class_name(to))
        }
        Command::SetRoadClass { x, y, class } => {
            nums("class", &[x, y]);
            s + " " + &class_name(class)
        }
        Command::DeleteRoad { x, y } => {
            nums("delete", &[x, y]);
            s
        }
        Command::PaintZone {
            ax,
            ay,
            bx,
            by,
            zone,
        } => {
            nums("paint", &[ax, ay, bx, by]);
            s + " " + name(&ZONES, zone)
        }
        Command::FillBlock { x, y, zone } => {
            nums("fill", &[x, y]);
            s + " " + name(&ZONES, zone)
        }
        Command::ZoneSweep {
            pick,
            ref path,
            zone,
        } => {
            s = format!("zone {} {}", name(&PICKS, pick), name(&ZONES, zone));
            for (x, y) in path {
                write!(s, " {x} {y}").expect("writing to a String");
            }
            s
        }
        Command::LayOut {
            kind,
            ref outline,
            seed,
        } => {
            s = format!("quarter {} {seed}", name(&QUARTERS, kind));
            for (x, y) in outline {
                write!(s, " {x} {y}").expect("writing to a String");
            }
            s
        }
        Command::PlacePlant { kind, x, y } => {
            nums("plant", &[x, y]);
            s + " " + name(&PLANTS, kind)
        }
        Command::BuildLine { ax, ay, bx, by } => {
            nums("line", &[ax, ay, bx, by]);
            s
        }
        Command::PlaceWater { kind, x, y } => {
            nums("water", &[x, y]);
            s + " " + name(&WATER, kind)
        }
        Command::PlaceCrosswalk { x, y } => {
            nums("crosswalk", &[x, y]);
            s
        }
        Command::PlaceStation { x, y } => {
            nums("station", &[x, y]);
            s
        }
        Command::PlaceVia { line, x, y } => {
            nums("via", &[x, y]);
            s + &format!(" {line}")
        }
        Command::StartLoop { line, x, y } => {
            nums("stop", &[x, y]);
            s + &format!(" {line} loop")
        }
        Command::PlaceStop { line, x, y } => {
            nums("stop", &[x, y]);
            s + &format!(" {line}")
        }
        Command::GrowArea {
            kind,
            ref outline,
            seed,
        } => {
            s = format!("grow {} {seed}", name(&QUARTERS, kind));
            for (x, y) in outline {
                write!(s, " {x} {y}").expect("writing to a String");
            }
            s
        }
        Command::AnswerArea {
            area,
            phase,
            answer,
        } => format!("answer {area} {phase} {}", name(&ANSWERS, answer)),
        Command::LetGrow { area, steady } => format!("let-grow {area} {}", name(&MODES, steady)),
        Command::KeepReserve { dollars } => format!("reserve {dollars}"),
        Command::NotNow { request } => format!("not-now {request}"),
        Command::PlaceRailStation { x, y } => {
            nums("railstation", &[x, y]);
            s
        }
        Command::PlacePark { kind, x, y } => {
            nums("park", &[x, y]);
            s + " " + name(&PARKS, kind)
        }
        Command::PlaceGarage { kind, x, y } => {
            nums("garage", &[x, y]);
            s + " " + name(&GARAGES, kind)
        }
        Command::SetParkingPolicy(p) => format!(
            "parking {} {} {} {} {} {}",
            p.res, p.com, p.off, p.ind, p.curb_fee, p.garage_fee
        ),
        Command::PlaceSchool { kind, x, y } => {
            nums("school", &[x, y]);
            s + " " + name(&SCHOOLS, kind)
        }
        Command::SetUnits { x, y, units } => {
            nums("budget", &[x, y]);
            s + &format!(" {units}")
        }
        Command::UnlockAll => "unlock".to_owned(),
        Command::SetFires { on } => format!("fires {}", if on { "on" } else { "off" }),
        Command::Enact { policy, level } => {
            format!("enact {} {level}", name(&POLICIES, policy))
        }
        Command::EnactIn {
            district,
            policy,
            level,
        } => format!(
            "enact-in {district} {} {level}",
            name(&DISTRICT_POLICIES, policy)
        ),
        Command::Farm { action, ref path } => {
            s = format!("farm {action}");
            for (x, y) in path {
                write!(s, " {x} {y}").unwrap();
            }
            s
        }
        Command::DrawDistrict { erase, ref path } => {
            s = format!("district {}", name(&DRAWINGS, erase));
            for (x, y) in path {
                write!(s, " {x} {y}").expect("writing to a String");
            }
            s
        }
        Command::Undo => "undo".into(),
        Command::Redo => "redo".into(),
    }
}
