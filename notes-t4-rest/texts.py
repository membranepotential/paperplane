p='/home/felix/Documents/paperplane/.claude/worktrees/agent-a9b92b8927be8c542/crates/paper-app/src/throw_stage/text.rs'
s=open(p).read()
pairs=[
('''pub const AIM_HELP: &str =
    "Press on the hall where the throw should go and hold to charge. Move to correct the aim, let go to throw.";
pub const AIM_HELP_TOUCH: &str = "Put a finger on the hall and drag to aim. Hold to charge, lift to throw.";''',
'''pub const AIM_HELP: &str = "Drag the arrow at the plane: its shaft sets the angle, its head the strength. Click the plane to throw, or hold it to charge from weak to strong.";
pub const AIM_HELP_TOUCH: &str = "Drag the arrow: its shaft sets the angle, its head the strength. Tap the plane to throw, or hold it to charge.";
pub const STRENGTH: &str = "Strength";'''),
('''pub const HINT_AIM: &str = "Press on the hall to aim and hold to charge, let go to throw. Drag with the right button to turn the view, scroll to zoom.";
pub const HINT_AIM_TOUCH: &str = "Drag to aim, hold to charge, lift to throw.";
pub const HINT_EXACT: &str =
    "Set the throw at the left, then press Throw or Space. Drag the hall to turn the view, scroll to zoom.";
/// Where the panels are tabs of one sheet: a narrow or low window.
pub const HINT_EXACT_SHEET: &str =
    "Set the throw in the Throw tab, then press Throw or Space. Drag the hall to look around.";
pub const HINT_EXACT_TOUCH: &str = "Set the throw, then press Throw.";''',
'''pub const HINT_AIM: &str = "Drag the arrow to aim. Click the plane to throw, hold it to charge. Drag the hall to turn the view, scroll to zoom.";
pub const HINT_AIM_TOUCH: &str = "Drag the arrow, then tap or hold the plane.";
pub const HINT_EXACT: &str = "Set the throw at the left or drag the arrow, then click the plane or press Space. Drag the hall to turn the view.";
/// Where the panels are tabs of one sheet: a narrow or low window.
pub const HINT_EXACT_SHEET: &str =
    "Drag the arrow or set the throw in the Throw tab, then click the plane. Drag the hall to look around.";
pub const HINT_EXACT_TOUCH: &str = "Drag the arrow, then tap the plane.";'''),
('''pub const HINT_FLYING: &str = "Click or press Space to skip to the end. Drag to turn the view, scroll to zoom.";
pub const HINT_FLYING_TOUCH: &str = "Tap to skip. Drag to look around.";''',
'''pub const HINT_FLYING: &str = "Click the plane or press Space to skip to the end. Drag to turn the view, scroll to zoom.";
pub const HINT_FLYING_TOUCH: &str = "Tap the plane to skip. Drag to look around.";'''),
('''pub const HINT_LANDED: &str =
    "Throw again, or a click on the hall, puts the plane back in the hand. Drag to turn the view, scroll to zoom.";
pub const HINT_LANDED_TOUCH: &str = "Tap for the next throw. Drag to turn.";''',
'''pub const HINT_LANDED: &str =
    "Throw again, or a click on the plane, puts it back in the hand. Drag to turn the view, scroll to zoom.";
pub const HINT_LANDED_TOUCH: &str = "Tap the plane for the next throw.";'''),
('''pub const HINT_SERIES_DONE: &str = "Every line is one of the 20 throws. Click the hall for the next throw.";
pub const HINT_SERIES_DONE_TOUCH: &str = "Tap for the next throw.";''',
'''pub const HINT_SERIES_DONE: &str = "Every line is one of the 20 throws. Throw again for the next throw.";
pub const HINT_SERIES_DONE_TOUCH: &str = "Throw again for the next throw.";'''),
]
for a,b in pairs:
    assert s.count(a)==1,a[:60]
    s=s.replace(a,b)
open(p,'w').write(s)
