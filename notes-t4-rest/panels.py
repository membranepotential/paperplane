p='/home/felix/Documents/paperplane/.claude/worktrees/agent-a9b92b8927be8c542/crates/paper-app/src/throw_stage/panels.rs'
s=open(p).read()
a="""            widgets::live_readout(ui, text::ANGLE, &Unit::Degrees.format(state.aim.elevation.degrees()));
            widgets::live_readout(ui, text::DIRECTION, &text::direction(state.aim.heading));"""
b="""            // What the arrow shows, from the same place (D118): while a
            // throw charges, the strength it has reached.
            let shown = match &session.phase {
                Phase::Aiming(aiming) => pending(state, &aiming.hand, session.gauge()),
                _ => state.arrow_throw(state.arrow(session.gauge())),
            };
            widgets::live_readout(ui, text::ANGLE, &Unit::Degrees.format(shown.angles.elevation.degrees()));
            widgets::live_readout(ui, text::DIRECTION, &text::direction(shown.angles.heading));
            widgets::live_readout(ui, text::STRENGTH, &Unit::MetresPerSecond.format(shown.speed));"""
assert s.count(a)==1
s=s.replace(a,b)
open(p,'w').write(s)
