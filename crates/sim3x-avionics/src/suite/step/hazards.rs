//! Terrain, obstacles, traffic and airspace.

use crate::navdata::NavDb;
use crate::suite::hazards::Surroundings;
use crate::suite::{Suite, hazards};

impl Suite {
    /// Looks for what is dangerous around the aircraft.
    pub(in crate::suite) fn watch_surroundings(&mut self, dt_s: f64, db: &dyn NavDb) {
        let around = Surroundings {
            fix: self.sensed.gps.as_ref(),
            altitude_ft: self.flight.altitude_ft,
            pressure_altitude_ft: self.sensed.air.map(|air| air.pressure_alt_ft),
            vs_fpm: self.sensed.air.map_or(0.0, |air| air.vs_fpm),
            above_ground_ft: self.flight.above_ground_ft,
            on_ground: self.sensed.on_ground,
            traffic: self.sensed.traffic.as_deref(),
            service: self.sensed.traffic_service(),
            user_points: &self.fms.user_points,
            // Of a glide that leads to no airport the heights above the ground are called.
            landing: hazards::landing(&self.fms, db)
                .filter(|_| !self.emergency_glide.leads_nowhere()),
            terrain_failed: self.sensed.terrain_failed,
        };
        self.hazards
            .step(&around, &self.settings, db, &mut self.alerts, dt_s);
    }
}
