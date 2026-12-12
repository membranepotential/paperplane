p='/home/felix/Documents/paperplane/.claude/worktrees/agent-a9b92b8927be8c542/crates/paper-app/src/throw_stage/tests.rs'
s=open(p).read()
a="""    /// Aims at `at` with the mouse and throws nothing: a press on the hall,
    /// called off with Escape. The plane is in the open hand again.
    fn aim_at(&mut self, at: Pos2) {
        self.press(at);
        self.key_down(Key::Escape);
        self.key_up(Key::Escape);
        self.release(at);
    }
"""
b="""    /// Turns the arrow (D118) toward `at` with the mouse: its shaft is
    /// dragged there, in a few frames, and let go. The plane stays in the
    /// open hand.
    fn aim_at(&mut self, at: Pos2) {
        let from = self.handle("throw-arrow-shaft");
        self.drag_by_mouse(from, at);
    }

    /// The mouse presses at `from`, moves to `to` in four frames and lets go.
    fn drag_by_mouse(&mut self, from: Pos2, to: Pos2) {
        self.press(from);
        for step in 1..=4 {
            self.send([Event::PointerMoved(from.lerp(to, step as f32 / 4.0))]);
        }
        self.release(to);
    }

    /// The middle of a target of the view (D117, D118): `throw-plane`,
    /// `throw-arrow-head` or `throw-arrow-shaft`.
    fn handle(&self, name: &str) -> Pos2 {
        self.app.control(name).unwrap_or_else(|| panic!("{name} takes presses")).rect.center()
    }

    /// Where the plane takes a press (D117).
    fn plane_at(&self) -> Pos2 {
        self.handle("throw-plane")
    }
"""
assert s.count(a)==1
s=s.replace(a,b)
open(p,'w').write(s)
