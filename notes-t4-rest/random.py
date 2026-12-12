import re
root='/home/felix/Documents/paperplane/.claude/worktrees/agent-a9b92b8927be8c542/crates/paper-app/src/random_play/'
def edit(p,pairs):
    s=open(root+p).read()
    for a,b in pairs:
        assert s.count(a)>=1,(p,a[:80])
        s=s.replace(a,b)
    open(root+p,'w').write(s)
edit('actions.rs',[
("""    /// Alt is held from the press to the release.
    pub alt: bool,""","""    /// The key held from the press to the release: Alt for the fold
    /// screen's free line, Shift to scrub a flight (D119).
    pub held: Held,"""),
("alt: false, middle: Middle::Nothing","held: Held::Nothing, middle: Middle::Nothing"),
("""        alt: dice.chance(0.15),""","""        // One draw, as when this was Alt alone, so that older seeds play
        // as before up to the drags that now hold Shift.
        held: match dice.unit() {
            share if share < 0.10 => Held::Alt,
            share if share < 0.15 => Held::Shift,
            _ => Held::Nothing,
        },"""),
("Gesture::Drag(Drag { device, by, frames, alt, middle, cancelled }) =>","Gesture::Drag(Drag { device, by, frames, held, middle, cancelled }) =>"),
("frames: {frames}, alt: {alt}, middle","frames: {frames}, held: Held::{held:?}, middle"),
])
edit('mod.rs',[
("let Drag { device, by, frames, alt, middle, cancelled } = *drag;","let Drag { device, by, frames, held, middle, cancelled } = *drag;"),
("""        if alt {
            self.modifiers(Modifiers::ALT)?;
        }""","""        if held != Held::Nothing {
            self.modifiers(held.modifiers())?;
        }"""),
("""        if alt {
            self.modifiers(Modifiers::NONE)?;
        }""","""        if held != Held::Nothing {
            self.modifiers(Modifiers::NONE)?;
        }"""),
])
s=open(root+'known.rs').read()
s=s.replace("alt: false","held: Held::Nothing").replace("alt: true","held: Held::Alt")
open(root+'known.rs','w').write(s)
