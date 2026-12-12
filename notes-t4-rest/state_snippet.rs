    /// What the throw arrow shows (D118), read from the values the panel
    /// shows too: the exact fields, or the aim and the strength of aim and
    /// hold.
    fn arrow(&self, gauge: Gauge) -> Arrow {
        match self.mode {
            ThrowMode::Exact => Arrow { elevation: self.angles.elevation, heading: self.angles.heading, speed: self.speed },
            ThrowMode::AimAndHold => {
                Arrow { elevation: self.aim.elevation, heading: self.aim.heading, speed: gauge.speed(self.charge) }
            }
        }
    }

    /// Sets what the throw arrow shows to `arrow` ([`ThrowState::arrow`]).
    fn set_arrow(&mut self, arrow: Arrow, gauge: Gauge) {
        match self.mode {
            ThrowMode::Exact => {
                (self.angles.elevation, self.angles.heading, self.speed) = (arrow.elevation, arrow.heading, arrow.speed);
            }
            ThrowMode::AimAndHold => {
                self.aim = Aim { elevation: arrow.elevation, heading: arrow.heading };
                self.charge = gauge.charge(arrow.speed);
            }
        }
    }

    /// What the throw arrow may be set to: the ranges of the exact fields,
    /// or those of the aim's keys and of the charge gauge.
    fn arrow_limits(&self, gauge: Gauge) -> arrow::Limits {
        let speed_step = 0.1;
        match self.mode {
            ThrowMode::Exact => {
                arrow::Limits { elevation: range::ELEVATION, heading: range::HEADING, speed: range::SPEED, speed_step }
            }
            ThrowMode::AimAndHold => arrow::Limits {
                elevation: aim::LOWEST..=aim::HIGHEST,
                heading: -aim::WIDEST..=aim::WIDEST,
                speed: gauge.speed(Charge::EMPTY)..=gauge.speed(Charge::FULL),
                speed_step,
            },
        }
    }

    /// The throw the arrow `arrow` sets up: with the tilt and bank of the
    /// exact fields, or as the aim throws.
    fn arrow_throw(&self, arrow: Arrow) -> ThrowSettings {
        match self.mode {
            ThrowMode::Exact => ThrowSettings {
                speed: arrow.speed,
                angles: ReleaseAngles { elevation: arrow.elevation, heading: arrow.heading, ..self.angles },
            },
            ThrowMode::AimAndHold => Aim { elevation: arrow.elevation, heading: arrow.heading }.with(arrow.speed),
        }
    }
