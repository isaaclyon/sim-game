use super::World;
impl World {
    pub fn tick(&mut self) {
        self.sync_roads();
        self.sync_rail();
        self.ensure_fire();
        self.ensure_schools();
        self.sync_roadside();
        self.tick_closures();
        self.tick_construction();
        self.ensure_power();
        self.ensure_water();
        self.tick_residents();
        self.tick_through_traffic();
        self.tick_commuters();
        self.tick_freight();
        self.wake_parked();
        self.measure_queues();
        self.plan_paths();
        self.look_for_a_way_in();
        self.tick_transit();
        self.tick_rail_rides();
        self.tick_doors();
        self.enter_lanes();
        self.tick_crosswalks();
        self.tick_level_crossings();
        self.tick_bays();
        self.mark_crossings();
        self.junctions
            .update_signals(&self.roads, &self.traffic, &self.agents, self.cfg.dt);
        self.advance_walkers();
        self.slow_trucks();
        let exits = self.traffic.advance(
            &self.roads,
            &mut self.agents,
            &self.junctions.stop,
            self.cfg.dt,
        );
        self.resolve_exits(&exits);
        self.traffic.recycle_exits(exits);
        self.totals.tick += 1;
        self.tick_power();
        self.tick_pollution();
        self.tick_happiness();
        self.settle_money();
        self.tick_water();
        let buildings = self.buildings.version;
        self.tick_fire();
        if self.buildings.version != buildings {
            self.after_farm_fire();
        }
        self.tick_parking();
        self.tick_density();
        self.grow_buildings();
        self.tick_requests();
        self.tick_growth();
        self.advance_era();
        // Current at every tick boundary, so a loaded world reads the same allocation.
        self.ensure_power();
        self.ensure_water();
        self.count_crowds();
        self.note_crowds();
    }
}
