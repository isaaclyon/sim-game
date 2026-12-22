//! Which places cars can get between, once some streets are one-way (ADR 0066) or
//! closed to them (ADR 0068).

use super::{LaneId, NodeId, RoadNetwork};

impl RoadNetwork {
    /// Whether any active road is one-way or pedestrian.
    pub fn has_closed_lanes(&self) -> bool {
        self.active_roads()
            .any(|r| self.class[r as usize].closes_lanes())
    }

    /// Per node, the lowest node it is joined to by road, whichever way cars go: where
    /// walkers can get to.
    pub fn walk_components(&self) -> Vec<u32> {
        let mut component = vec![u32::MAX; self.node_count()];
        for start in 0..component.len() as NodeId {
            self.flood(start, &mut component, |_| true);
        }
        component
    }

    /// Per node, the lowest node it can drive to and back from.
    pub fn drive_components(&self) -> Vec<u32> {
        if !self.has_closed_lanes() {
            return self.walk_components();
        }
        // Kosaraju: finish order along the traffic, then floods against it.
        let n = self.node_count();
        let mut seen = vec![false; n];
        let mut order = Vec::with_capacity(n);
        let mut stack: Vec<(NodeId, usize)> = Vec::new();
        for start in 0..n as NodeId {
            if std::mem::replace(&mut seen[start as usize], true) {
                continue;
            }
            stack.push((start, 0));
            while let Some((node, k)) = stack.last_mut() {
                let Some(&lane) = self.out_lanes(*node).get(*k) else {
                    order.push(*node);
                    stack.pop();
                    continue;
                };
                *k += 1;
                let to = self.lane_to[lane as usize];
                if self.drives(lane) && !std::mem::replace(&mut seen[to as usize], true) {
                    stack.push((to, 0));
                }
            }
        }
        let mut component = vec![u32::MAX; n];
        for &start in order.iter().rev() {
            self.flood(start, &mut component, |out| self.drives(out ^ 1));
        }
        // Name each after its lowest node, as `walk_components` does.
        let mut lowest = vec![u32::MAX; n];
        for (node, &c) in component.iter().enumerate() {
            lowest[c as usize] = lowest[c as usize].min(node as u32);
        }
        component.iter().map(|&c| lowest[c as usize]).collect()
    }

    /// Gives every node reached from `start` over lanes that `open` allows, and not reached
    /// before, the component `start`.
    fn flood(&self, start: NodeId, component: &mut [u32], open: impl Fn(LaneId) -> bool) {
        if component[start as usize] != u32::MAX {
            return;
        }
        component[start as usize] = start;
        let mut pending = vec![start];
        while let Some(node) = pending.pop() {
            for &lane in self.out_lanes(node) {
                let to = self.lane_to[lane as usize];
                if component[to as usize] == u32::MAX && open(lane) {
                    component[to as usize] = start;
                    pending.push(to);
                }
            }
        }
    }

    /// Per node, whether closed lanes keep cars there from driving out to the rest of its
    /// town and back: it is not in the largest part of it that hangs together by car.
    pub fn cut_off(&self) -> Vec<bool> {
        if !self.has_closed_lanes() {
            return vec![false; self.node_count()];
        }
        let (walk, drive) = (self.walk_components(), self.drive_components());
        let mut size = vec![0u32; walk.len()];
        for &d in &drive {
            size[d as usize] += 1;
        }
        // The largest per town; the first of equals.
        let mut main = vec![u32::MAX; walk.len()];
        for (&w, &d) in walk.iter().zip(&drive) {
            let best = &mut main[w as usize];
            if *best == u32::MAX || size[d as usize] > size[*best as usize] {
                *best = d;
            }
        }
        (walk.iter().zip(&drive))
            .map(|(&w, &d)| main[w as usize] != d)
            .collect()
    }
}
