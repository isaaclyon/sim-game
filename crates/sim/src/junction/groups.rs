//! Which tracks a car may take where dividers part a lane's tracks into groups (ADR 0092).
//!
//! A car keeps to its group until the next junction, so it picks the one its turn there is made
//! from: right from the group at the kerb, left and round from the innermost, straight on from any.
//! Where cars may not use the kerb's group, the next one turns right.

use std::ops::Range;

use super::{Junctions, Turn, reverse};
use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, RoadNetwork, Side, TURN_LEFT, TURN_ON, TURN_RIGHT};
use crate::traffic::{Track, Traffic};

/// What a car looks for on the lane it enters.
pub(crate) struct Aim {
    /// How it leaves the road, or None if it ends its trip there.
    pub turn: Option<Turn>,
    /// The tracks it may take.
    pub open: Range<u8>,
    /// It may drive straight on along the side lane if there is no room on the others (ADR 0093).
    pub spare: bool,
}

impl Aim {
    fn new(turn: Option<Turn>, open: Range<u8>) -> Self {
        Self {
            turn,
            open,
            spare: false,
        }
    }

    pub fn tracks(&self, lane: LaneId) -> impl DoubleEndedIterator<Item = Track> + use<> {
        self.open.clone().map(move |index| Track::new(lane, index))
    }

    /// The same, and the side lane if that will do.
    pub fn all_tracks(&self, lane: LaneId) -> impl Iterator<Item = Track> + use<> {
        let spare = self.spare.then_some(Track::kerb(lane));
        self.tracks(lane).chain(spare)
    }
}

/// The tracks of `open` in the same group as its track `like`.
fn beside(net: &RoadNetwork, lane: LaneId, open: Range<u8>, like: u8) -> Range<u8> {
    let tracks = net.side(lane).tracks();
    let same = |k: &u8| tracks[*k as usize].group == tracks[like as usize].group;
    let first = open.clone().find(same).unwrap_or(like);
    let last = open.rev().find(same).unwrap_or(like);
    first..last + 1
}

/// The tracks of `open` that cars make `turn` from: a car's own arrows, or its group's. Where a turn
/// lane that has no room there was to do it, the track beside it does.
fn turning(net: &RoadNetwork, lane: LaneId, open: Range<u8>, turn: Turn) -> Range<u8> {
    let (bit, end) = match turn {
        Turn::Left => (TURN_LEFT, open.end - 1),
        Turn::Straight => (TURN_ON, open.start),
        Turn::Right => (TURN_RIGHT, open.start),
    };
    let side = net.side(lane);
    let allows = |k: &u8| side.turns(*k) & bit != 0;
    let first = open.clone().find(allows);
    let last = open.clone().rev().find(allows);
    match (first, last) {
        (Some(first), Some(last)) => first..last + 1,
        _ if turn == Turn::Straight => open,
        _ => end..end + 1,
    }
}

/// Whether the same tracks stand together on both.
fn same_groups(a: &Side, b: &Side) -> bool {
    let (a, b) = (a.tracks().iter(), b.tracks().iter());
    a.map(|t| t.group).eq(b.map(|t| t.group))
}

impl Junctions {
    /// The next piece of the road of `lane`, where it only bends and cars keep their group.
    pub(crate) fn round_bend(net: &RoadNetwork, lane: LaneId) -> Option<LaneId> {
        let exits = net.out_lanes(net.lane_to[lane as usize]).iter();
        exits.copied().find(|&next| Self::goes_on(net, lane, next))
    }

    /// Whether `next` is the same road going on past a place where nothing else meets it, with
    /// the same dividers: a car cannot change groups there.
    fn goes_on(net: &RoadNetwork, lane: LaneId, next: LaneId) -> bool {
        net.is_parted(lane)
            && net.is_parted(next)
            && next != reverse(lane)
            && net.out_lanes(net.lane_to[lane as usize]).len() == 2
            && same_groups(net.side(lane), net.side(next))
    }

    /// Where on `lane` a car may go that comes `from` a track, if it is on the road already, and
    /// takes the lanes of `rest` after it. `kerb` is for buses and fire trucks
    /// (`Track::open_to`), and a bus `halts` where its route ends, at the kerb or, if so told, at the
    /// platform inside the road (ADR 0094).
    pub(crate) fn aim(
        &self,
        net: &RoadNetwork,
        from: Option<Track>,
        lane: LaneId,
        rest: &[LaneId],
        kerb: bool,
        halts: Option<bool>,
    ) -> Aim {
        let open = net.open_tracks(lane, kerb);
        let mut at = lane;
        let mut rest = rest.iter().copied();
        let mut next = rest.next();
        while let Some(on) = next.filter(|&on| Self::goes_on(net, at, on)) {
            at = on;
            next = rest.next();
        }
        let turn = next.map(|next| self.turn(at, next));
        let from = from.filter(|from| Self::goes_on(net, from.lane, lane));
        if let (None, Some(inner)) = (turn, halts)
            && (kerb || from.is_none())
        {
            let at = if inner { open.start } else { 0 };
            return Aim::new(turn, at..at + 1);
        }
        if !net.is_sorted(lane) || open.len() < 2 {
            return Aim::new(turn, open);
        }
        if let Some(from) = from {
            let group = net.side(from.lane).group(from.index);
            let tracks = net.side(lane).tracks();
            let same = |k: &u8| tracks[*k as usize].group == group;
            // Its own may be the buses' there.
            if let Some(like) = open.clone().find(same) {
                return Aim::new(turn, beside(net, lane, open, like));
            }
        }
        let open = match turn {
            Some(turn @ (Turn::Right | Turn::Left)) => turning(net, lane, open, turn),
            Some(Turn::Straight) | None => {
                let main = net.main_tracks(lane, kerb);
                let main = match turn {
                    Some(on) => turning(net, lane, main, on),
                    None => main,
                };
                let spare = main.start > open.start && turn.is_some();
                return Aim {
                    turn,
                    open: main,
                    spare,
                };
            }
        };
        Aim::new(turn, open)
    }

    /// `aim` for driving `agent` and its next lane.
    #[inline]
    pub(crate) fn aim_of(&self, net: &RoadNetwork, agents: &Agents, agent: AgentId) -> Option<Aim> {
        let a = agent as usize;
        let [next, after] = agents.next_lanes(agent);
        let next = next?;
        let (kerb, halts) = (agents.kerb[a], agents.halt[a].is_finite());
        if !net.is_sorted(next) {
            let turn = after.map(|after| self.turn(next, after));
            let open = match turn.is_none() && halts {
                true => 0..1,
                false => net.open_tracks(next, kerb),
            };
            return Some(Aim::new(turn, open));
        }
        Some(self.aim_sorted(net, agents, agent, next))
    }

    #[inline(never)]
    fn aim_sorted(&self, net: &RoadNetwork, agents: &Agents, agent: AgentId, next: LaneId) -> Aim {
        let a = agent as usize;
        let (kerb, halts) = (agents.kerb[a], agents.halts(agent));
        let rest = &agents.path[a][agents.path_idx[a] as usize + 2..];
        self.aim(net, Some(agents.track(agent)), next, rest, kerb, halts)
    }

    /// Whether a bus on track `from` turns over tracks beside it where buses have a lane inside the
    /// road. It has a green of its own for that (ADR 0094).
    #[inline]
    pub(super) fn turns_over(
        &self,
        net: &RoadNetwork,
        from: Track,
        next: LaneId,
        kerb: bool,
    ) -> bool {
        kerb && net.has_inner_buses(from.lane)
            && match self.turn(from.lane, next) {
                Turn::Straight => false,
                Turn::Right => from.index > 0,
                Turn::Left => from.index + 1 < net.tracks(from.lane),
            }
    }

    /// Whether a car on track `from` may turn into `next` from there. One whose route changed
    /// since it chose its track goes ahead all the same.
    pub(crate) fn may_turn(
        &self,
        net: &RoadNetwork,
        from: Track,
        next: LaneId,
        kerb: bool,
    ) -> bool {
        if from.index >= net.tracks(from.lane) {
            let hand = match self.turn(from.lane, next) {
                Turn::Straight => return false,
                Turn::Left => 0,
                Turn::Right => 1,
            };
            return net.bays(from.lane)[hand] == Some(from.index);
        }
        let open = net.open_tracks(from.lane, kerb);
        if !net.is_sorted(from.lane) || !open.contains(&from.index) {
            return true;
        }
        turning(net, from.lane, open, self.turn(from.lane, next)).contains(&from.index)
    }

    /// The tracks of its next lane that driving `agent` may take: `aim_of` without the turn, which
    /// most roads need not know.
    #[inline]
    pub(crate) fn open_ahead(
        &self,
        net: &RoadNetwork,
        agents: &Agents,
        agent: AgentId,
    ) -> Option<Aim> {
        let a = agent as usize;
        let next = agents.next_lanes(agent)[0]?;
        if net.is_sorted(next) || agents.halt[a].is_finite() {
            return self.aim_of(net, agents, agent);
        }
        let open = net.open_tracks(next, agents.kerb[a]);
        Some(Aim::new(None, open))
    }

    /// Whether a track of its next lane that driving `agent` may take is `exit_clear`.
    #[inline]
    pub fn way_clear(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        agent: AgentId,
    ) -> bool {
        let Some(aim) = self.open_ahead(net, agents, agent) else {
            return false;
        };
        let next = agents.next_lanes(agent)[0].expect("it aims for one");
        (aim.tracks(next)).any(|t| self.exit_clear(net, traffic, agents, t))
    }
}
