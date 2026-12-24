//! Which tracks a car may take where dividers part a lane's tracks into groups (ADR 0092).
//!
//! A car keeps to its group until the next junction, so it picks the one its turn there is made
//! from: right from the group at the kerb, left and round from the innermost, straight on from any.
//! Where cars may not use the kerb's group, the next one turns right.

use std::ops::Range;

use super::{Junctions, Turn, reverse};
use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, RoadNetwork, Side};
use crate::traffic::{Track, Traffic};

/// What a car looks for on the lane it enters.
pub(crate) struct Aim {
    /// How it leaves the road, or None if it ends its trip there.
    pub turn: Option<Turn>,
    /// The tracks it may take.
    pub open: Range<u8>,
}

impl Aim {
    pub fn tracks(&self, lane: LaneId) -> impl DoubleEndedIterator<Item = Track> + use<> {
        self.open.clone().map(move |index| Track::new(lane, index))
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

/// Whether the same tracks stand together on both.
fn same_groups(a: &Side, b: &Side) -> bool {
    let (a, b) = (a.tracks().iter(), b.tracks().iter());
    a.map(|t| t.group).eq(b.map(|t| t.group))
}

impl Junctions {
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
    /// (`Track::open_to`), and a bus `halts` at the kerb where its route ends.
    pub(crate) fn aim(
        &self,
        net: &RoadNetwork,
        from: Option<Track>,
        lane: LaneId,
        rest: &[LaneId],
        kerb: bool,
        halts: bool,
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
        if turn.is_none() && halts {
            return Aim { turn, open: 0..1 };
        }
        if !net.is_parted(lane) || open.len() < 2 {
            return Aim { turn, open };
        }
        if let Some(from) = from.filter(|from| Self::goes_on(net, from.lane, lane)) {
            let group = net.side(from.lane).tracks()[from.index as usize].group;
            let tracks = net.side(lane).tracks();
            let same = |k: &u8| tracks[*k as usize].group == group;
            // Its own may be the buses' there.
            if let Some(like) = open.clone().find(same) {
                let open = beside(net, lane, open, like);
                return Aim { turn, open };
            }
        }
        let open = match turn {
            Some(Turn::Right) => beside(net, lane, open.clone(), open.start),
            Some(Turn::Left) => beside(net, lane, open.clone(), open.end - 1),
            Some(Turn::Straight) | None => open,
        };
        Aim { turn, open }
    }

    /// `aim` for driving `agent` and its next lane.
    #[inline]
    pub(crate) fn aim_of(&self, net: &RoadNetwork, agents: &Agents, agent: AgentId) -> Option<Aim> {
        let a = agent as usize;
        let [next, after] = agents.next_lanes(agent);
        let next = next?;
        let (kerb, halts) = (agents.kerb[a], agents.halt[a].is_finite());
        if !net.is_parted(next) {
            let turn = after.map(|after| self.turn(next, after));
            let open = match turn.is_none() && halts {
                true => 0..1,
                false => net.open_tracks(next, kerb),
            };
            return Some(Aim { turn, open });
        }
        Some(self.aim_parted(net, agents, agent, next))
    }

    #[inline(never)]
    fn aim_parted(&self, net: &RoadNetwork, agents: &Agents, agent: AgentId, next: LaneId) -> Aim {
        let a = agent as usize;
        let (kerb, halts) = (agents.kerb[a], agents.halt[a].is_finite());
        let rest = &agents.path[a][agents.path_idx[a] as usize + 2..];
        self.aim(net, Some(agents.track(agent)), next, rest, kerb, halts)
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
        let open = net.open_tracks(from.lane, kerb);
        if !net.is_parted(from.lane) || !open.contains(&from.index) {
            return true;
        }
        let like = match self.turn(from.lane, next) {
            Turn::Straight => return true,
            Turn::Right => open.start,
            Turn::Left => open.end - 1,
        };
        beside(net, from.lane, open, like).contains(&from.index)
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
        if net.is_parted(next) || agents.halt[a].is_finite() {
            return self.aim_of(net, agents, agent);
        }
        let open = net.open_tracks(next, agents.kerb[a]);
        Some(Aim { turn: None, open })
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
