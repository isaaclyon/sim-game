//! Laying out a quarter (ADR 0108): the streets and zoning of a stretch of land the player outlined,
//! as one kind of place. A plan is a pure function of the roads and land there, the outline, the
//! kind and a seed. It lists roads in the order they are built, each joined to those before it, so
//! that it could be built a street at a time too.
//!
//! First comes a street round the land, where no road runs along its edge already (`edge`), and links
//! to the roads near by (`links`). Streets of the town continue across it (`through`) before
//! its own centre and back streets go in. What remains is divided by one street after another, each
//! across the ground it halves, until every block is as large as the kind's are (`split`), with the
//! kind's own shapes where they fit (`shapes`). Zoning follows from what each street side faces
//! (`zoning`).

mod draft;
mod edge;
mod ground;
mod kinds;
mod links;
mod ring;
mod shapes;
mod shore;
mod split;
mod streams;
mod through;
mod zoning;

pub use kinds::QuarterKind;

use crate::era::Era;
use crate::geometry::{Point, Shape, dist};
use crate::land::Land;
use crate::rng::{Rng, mix};
use crate::road::{RoadClass, RoadNetwork};
use crate::snap::Plan;
use crate::zone::{Zone, ZoneGrid};

use draft::Draft;
use kinds::{Heart, Kind};

/// Most corners an outline may have.
pub const MAX_CORNERS: usize = 64;
/// Least and most ground it may enclose, square metres.
pub const MIN_AREA: f32 = 8_000.0;
pub const MAX_AREA: f32 = 640_000.0;

/// Why nothing can be laid out, as the page reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum QuarterRefusal {
    /// Fewer than three corners, too many, or none on the map.
    Outline = 1,
    Small = 2,
    Large = 3,
    /// The era has not unlocked this kind.
    Era = 4,
    /// No room for a block: water, cliffs, buildings or streets take the ground, or it is too narrow.
    Room = 5,
    /// A kind that lies on a shore, and no river or sea is near.
    Shore = 6,
    /// For a growth area (ADR 0119) only: no street that stands would lead into it,
    Apart = 7,
    /// or it meets another one, or there are too many.
    Taken = 8,
}

/// The city as the planner sees it. What stands on the ground is asked for, not known here.
#[derive(Clone, Copy)]
pub(crate) struct Site<'a> {
    /// With current adjacency.
    pub net: &'a RoadNetwork,
    pub land: &'a Land,
    pub zones: &'a ZoneGrid,
    pub era: Era,
    /// Whether a road would take no building, placed piece or crosswalk.
    pub clear: &'a dyn Fn(Shape, RoadClass) -> bool,
    /// Ground nothing may be zoned on, though no road is there.
    pub taken: &'a dyn Fn(Point) -> bool,
    /// Where the buildings and placed pieces stand.
    pub fronts: &'a [Point],
    /// Where the bus stops are.
    pub stops: &'a [Point],
    /// Points whose blocks are to be left whole: dividing them cost something that stands there.
    pub whole: &'a [Point],
    /// Only streets of two lanes: wider ones left some too short for their junctions.
    pub narrow: bool,
}

#[derive(Default)]
pub(crate) struct QuarterPlan {
    /// In building order; each was planned with the ones before it built.
    pub roads: Vec<(Plan, RoadClass)>,
    /// Cells to zone, ascending within each zone.
    pub zones: Vec<(Zone, Vec<u32>)>,
}

/// Everything the steps share.
struct Work<'a> {
    draft: Draft<'a>,
    kind: &'static Kind,
    /// The ground asked for, off water and cliffs.
    region: Vec<Point>,
    /// How much of it streets enclose, square metres, and round how many parts new ones run.
    size: f32,
    rims: usize,
    rng: Rng,
    heart: Option<Point>,
    /// The main streets as lines, and points in blocks to leave open.
    mains: Vec<Vec<Point>>,
    square: Option<Vec<Point>>,
    open: Vec<Point>,
    /// The line a regular kind runs along.
    grain: Option<Point>,
    /// How many of each were laid.
    crescents: usize,
    closes: usize,
}

/// The first of `classes` the era has.
fn first(classes: &[RoadClass], site: &Site) -> RoadClass {
    (classes.iter().copied())
        .find(|&c| Era::of_road(c) <= site.era && !(site.narrow && c.is_broad()))
        .unwrap_or_default()
}

pub(crate) fn plan(
    site: &Site,
    kind: QuarterKind,
    outline: &[Point],
    seed: u32,
) -> Result<QuarterPlan, QuarterRefusal> {
    let table = kind.table();
    if table.era > site.era {
        return Err(QuarterRefusal::Era);
    }
    let outline = ground::outline(outline)?;
    if table.heart == Heart::Shore && shore::middle(site.land, &outline).is_none() {
        return Err(QuarterRefusal::Shore);
    }
    let mut work = Work {
        draft: Draft::new(site, &outline, table.link),
        kind: table,
        region: Vec::new(),
        size: 0.0,
        rims: 0,
        rng: Rng::new(mix(u64::from(seed) ^ 0x7175_6172, kind as u64)),
        heart: None,
        mains: Vec::new(),
        square: None,
        open: Vec::new(),
        grain: None,
        crescents: 0,
        closes: 0,
    };
    work.enclose(&outline)?;
    work.join_islands();
    work.through_streets(kind);
    work.build_heart();
    work.split();
    work.leave_park();
    let zones = work.zoning();
    if zones.is_empty() && work.draft.laid.is_empty() {
        return Err(QuarterRefusal::Room);
    }
    Ok(QuarterPlan {
        roads: work.draft.laid,
        zones,
    })
}

impl Work<'_> {
    fn build_heart(&mut self) {
        match self.kind.heart {
            Heart::None => {}
            Heart::Square(long, wide) => self.square(long, wide),
            Heart::Collector => self.collector(None),
            Heart::Stop => {
                let stop = self.stop();
                self.collector(stop);
                self.heart = stop.or(self.heart);
            }
            Heart::Shore => self.heart = shore::middle(self.draft.site.land, &self.region),
        }
        if self.heart.is_none() {
            self.heart = self.busiest_junction();
        }
    }

    /// The bus stop in or just outside the outline that is nearest its middle.
    fn stop(&self) -> Option<Point> {
        let middle = ring::frame(&self.region).centre;
        let border = closed(&self.region);
        (self.draft.site.stops.iter().copied())
            .filter(|&p| {
                crate::poly::contains(&self.region, p) || ring::nearest(&border, p).0 < 50.0
            })
            .min_by(|&a, &b| dist(a, middle).total_cmp(&dist(b, middle)))
    }

    /// Without a heart of its own, the quarter's junction nearest its middle is one.
    fn busiest_junction(&self) -> Option<Point> {
        let middle = ring::frame(&self.region).centre;
        let faces = self.draft.faces(&self.region);
        let on = |p: Point| {
            faces
                .iter()
                .any(|f| ring::nearest(&closed(&f.ring), p).0 < 1.0)
        };
        (self.draft.joints(3).into_iter())
            .filter(|&p| on(p))
            .min_by(|&a, &b| dist(a, middle).total_cmp(&dist(b, middle)))
            .or(Some(middle))
    }
}

/// A ring as a line that comes back to its start.
fn closed(ring: &[Point]) -> Vec<Point> {
    ring.iter().chain(ring.first()).copied().collect()
}
