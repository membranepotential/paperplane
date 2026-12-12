//! What the sources say about the flight of each plane of the corpus, and
//! what physics says about each construction. Written on 2026-12-11, before
//! any of these planes was flown in the flight model. The words of a
//! source become a throw and a value by the table of
//! `docs/flight/corpus.md`, "How the words of a source become a test".
//!
//! An entry is never changed to fit a flight. If one turns out to be wrong
//! about its source, the correction says so in the page.

use paper_flight::BalanceVerdict;
use paper_fold::Preset;

use crate::expectation::{
    Claim, Class, Expectation, Firmness, Note, Quantity, Relation, Source, Subject, Throw, Trim, Work,
};
use crate::planes::Plane;

const DART: Subject = Subject::Preset(Preset::ClassicDart);

const fn corpus(plane: Plane) -> Subject {
    Subject::Corpus(plane)
}

const fn collins(place: &'static str, firmness: Firmness) -> Source {
    Source::Stated { work: Work::Collins, place, firmness }
}

const fn ita(place: &'static str, firmness: Firmness) -> Source {
    Source::Stated { work: Work::Ita, place, firmness }
}

const fn toda(place: &'static str, firmness: Firmness) -> Source {
    Source::Stated { work: Work::TodaDewar, place, firmness }
}

const fn compared(quantity: Quantity, relation: Relation, than: Subject) -> Claim {
    Claim::Compared { quantity, relation, than }
}

/// The classes of a flight that a source calls a glide: the plane glides,
/// or it pulls up once, recovers and glides.
const GLIDES: &[Class] = &[Class::Glide, Class::StallAndRecovery];

const NOSE_FOLD: Source = Source::Physics {
    reasoning: "The fold takes plan area from the front of the wing and leaves the centre of mass nearly where it \
                was (measured on the fold), so the centre of mass lies further ahead of the point where added lift \
                acts, and the plane balances at a smaller angle of attack.",
};

const DIHEDRAL: Source = Source::Physics {
    reasoning: "A wing tilted up meets the air at a larger angle on the side the plane slips toward, so that side \
                rises and the plane turns back into its path; a wing tilted down does the reverse.",
};

const WING_AREA: Source = Source::Physics {
    reasoning: "The weight is the same, so the slowest speed at which the lift carries it goes with one over the \
                square root of the plan area: 0.873 for the wide wing and 1.162 for the narrow one.",
};

const WING_SPAN: Source = Source::Physics {
    reasoning: "The sheet and so the surface that rubs on the air are the same, and the drag that comes with lift \
                falls with the square of the span.",
};

const KEEL_CORNER_WINGS: Source = Source::Physics {
    reasoning: "The wings, the bends and the weight are those of the dart (shown on the fold), and the centre of \
                mass moves forward by 0.12 mm at most.",
};

const KEEL_CORNER_SIDE: Source = Source::Physics {
    reasoning: "The corner takes side area from the rear end of the keel, the place farthest behind the centre of \
                mass, and lays it further forward.",
};

pub const EXPECTATIONS: &[Expectation] = &[
    // Very Easy.
    Expectation {
        about: corpus(Plane::VeryEasy),
        says: "Tossed flat from shoulder height, it glides: the plane to learn to throw and adjust on.",
        source: collins("chapter 4, \"Very Easy\", introduction and step 14; the throw in chapter 2", Firmness::Claim),
        trim: Trim::ByRule,
        claim: Claim::Class { throw: Throw::TOSS, one_of: GLIDES },
        miss: "Any class but a glide or one stall with a recovery.",
    },
    Expectation {
        about: corpus(Plane::VeryEasy),
        says: "It takes the speeds of a toss.",
        source: collins("chapter 4, \"Very Easy\", step 14; the throw in chapter 2", Firmness::Claim),
        trim: Trim::ByRule,
        claim: Claim::TakesSpeeds { from: 4.0, to: 6.0 },
        miss: "A speed between 4 and 6 m/s that the plane does not take.",
    },
    Expectation {
        about: corpus(Plane::VeryEasy),
        says: "A higher-performance design, made to compete with the Nakamura lock.",
        source: collins("chapter 4, \"Very Easy\", introduction", Firmness::Claim),
        trim: Trim::AsFolded,
        claim: compared(Quantity::BestGlideRatio, Relation::NotLess, Subject::Preset(Preset::NakamuraLock)),
        miss: "A best glide ratio below that of the preset `nakamura_lock`.",
    },
    // Javelin.
    Expectation {
        about: corpus(Plane::Javelin),
        says: "A distance plane, close to a dart: thrown firmly, it flies on without a stall or a loop.",
        source: collins("chapter 4, \"Javelin\", introduction and step 12", Firmness::Claim),
        trim: Trim::ByRule,
        claim: Claim::Class { throw: Throw::FIRM, one_of: &[Class::Glide] },
        miss: "Any class but a glide.",
    },
    Expectation {
        about: corpus(Plane::Javelin),
        says: "Built for speed: it takes a fast throw.",
        source: collins("chapter 4, \"Javelin\", step 12", Firmness::Claim),
        trim: Trim::ByRule,
        claim: Claim::Number { quantity: Quantity::FastestThrow, from: 8.0, to: 60.0 },
        miss: "A fastest throw below 8 m/s.",
    },
    Expectation {
        about: corpus(Plane::Javelin),
        says: "A dart flies straight: a small error at the release does not bank it far.",
        source: collins("chapter 4, \"Javelin\", introduction", Firmness::Hint),
        trim: Trim::ByRule,
        claim: Claim::Number { quantity: Quantity::BankAfterError, from: 0.0, to: 29.9 },
        miss: "A bank of 30° or more after the release error.",
    },
    Expectation {
        about: corpus(Plane::Javelin),
        says: "Too much of a dart and not enough of a glider to take the record, which Suzanne took.",
        source: collins("chapter 4, \"Javelin\", introduction", Firmness::Claim),
        trim: Trim::AsFolded,
        claim: compared(Quantity::BestGlideRatio, Relation::Less, Subject::Preset(Preset::Suzanne)),
        miss: "A best glide ratio as large as that of the preset `suzanne`, or larger.",
    },
    Expectation {
        about: corpus(Plane::Javelin),
        says: "Built for speed, where Very Easy is built to glide: it glides faster.",
        source: collins("chapter 4, \"Javelin\", step 12, against \"Very Easy\", introduction", Firmness::Hint),
        trim: Trim::ByRule,
        claim: compared(Quantity::GlideSpeed, Relation::More, corpus(Plane::VeryEasy)),
        miss: "A glide speed not above that of Very Easy.",
    },
    // The Flying Leaf.
    Expectation {
        about: corpus(Plane::FlyingLeaf),
        says: "Ita's answer to The Basic, with weight added to the nose.",
        source: ita("chapter \"The Flying Leaf\", introduction", Firmness::Claim),
        trim: Trim::AsFolded,
        claim: compared(Quantity::StaticMargin, Relation::More, Subject::Preset(Preset::TheBasic)),
        miss: "A static margin not above that of the preset `the_basic`.",
    },
    Expectation {
        about: corpus(Plane::FlyingLeaf),
        says: "The Basic stalls and tumbles because its balance lies too far back; this plane is the cure.",
        source: ita("chapter \"The Flying Leaf\", introduction, with chapter \"The Basic\"", Firmness::Hint),
        trim: Trim::AsFolded,
        claim: Claim::Balance { one_of: &[BalanceVerdict::Balanced, BalanceVerdict::NoseHeavy] },
        miss: "The verdict tail-heavy.",
    },
    // Icarus.
    Expectation {
        about: corpus(Plane::Icarus),
        says: "It flies well: tossed straight forward, it glides.",
        source: toda("\"Icarus\", printed page 44, introduction; the throw on printed page 26", Firmness::Claim),
        trim: Trim::ByRule,
        claim: Claim::Class { throw: Throw::TOSS, one_of: GLIDES },
        miss: "Any class but a glide or one stall with a recovery.",
    },
    Expectation {
        about: corpus(Plane::Icarus),
        says: "It takes the speeds of a toss.",
        source: toda("\"Icarus\", printed page 44, introduction; the throw on printed page 26", Firmness::Claim),
        trim: Trim::ByRule,
        claim: Claim::TakesSpeeds { from: 4.0, to: 6.0 },
        miss: "A speed between 4 and 6 m/s that the plane does not take.",
    },
    Expectation {
        about: corpus(Plane::Icarus),
        says: "It is not suited to strong throws.",
        source: toda("\"Icarus\", printed page 44, introduction", Firmness::Claim),
        trim: Trim::ByRule,
        claim: Claim::Class {
            throw: Throw::STRONG,
            one_of: &[Class::Loop, Class::Tumble, Class::RepeatedStalls, Class::FoldedUp],
        },
        miss: "A glide, or any class but a loop, a tumble, repeated stalls or a folded-up plane.",
    },
    Expectation {
        about: corpus(Plane::Icarus),
        says: "It is not suited to strong throws: the fastest throw it takes is a slow one.",
        source: toda("\"Icarus\", printed page 44, introduction", Firmness::Claim),
        trim: Trim::ByRule,
        claim: Claim::Number { quantity: Quantity::FastestThrow, from: 0.0, to: 9.99 },
        miss: "A fastest throw of 10 m/s or more.",
    },
    // The dart with its nose folded back.
    Expectation {
        about: corpus(Plane::DartNoseFolded20),
        says: "Its centre of mass lies further ahead of the neutral point than the dart's.",
        source: NOSE_FOLD,
        trim: Trim::AsFolded,
        claim: compared(Quantity::StaticMargin, Relation::More, DART),
        miss: "A static margin not above the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartNoseFolded40),
        says: "Its centre of mass lies further ahead of the neutral point than with the nose folded back by 20 mm.",
        source: NOSE_FOLD,
        trim: Trim::AsFolded,
        claim: compared(Quantity::StaticMargin, Relation::More, corpus(Plane::DartNoseFolded20)),
        miss: "A static margin not above that of the 20 mm fold: the order turns round.",
    },
    Expectation {
        about: corpus(Plane::DartNoseFolded20),
        says: "It balances at a smaller angle of attack than the dart.",
        source: NOSE_FOLD,
        trim: Trim::AsFolded,
        claim: compared(Quantity::TrimAngle, Relation::Less, DART),
        miss: "A trim angle not below the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartNoseFolded40),
        says: "It balances at a smaller angle of attack than with the nose folded back by 20 mm.",
        source: NOSE_FOLD,
        trim: Trim::AsFolded,
        claim: compared(Quantity::TrimAngle, Relation::Less, corpus(Plane::DartNoseFolded20)),
        miss: "A trim angle not below that of the 20 mm fold: the order turns round.",
    },
    // The dart with other dihedral.
    Expectation {
        about: corpus(Plane::DartDihedral10),
        says: "A sideslip dies down faster than on the dart with level wings.",
        source: DIHEDRAL,
        trim: Trim::AsFolded,
        claim: compared(Quantity::SideslipStiffness, Relation::More, DART),
        miss: "A sideslip stiffness not above the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartDihedral20),
        says: "A sideslip dies down faster than with 10° of dihedral.",
        source: DIHEDRAL,
        trim: Trim::AsFolded,
        claim: compared(Quantity::SideslipStiffness, Relation::More, corpus(Plane::DartDihedral10)),
        miss: "A sideslip stiffness not above that of 10° of dihedral: the order turns round.",
    },
    Expectation {
        about: corpus(Plane::DartAnhedral10),
        says: "A sideslip dies down more slowly than on the dart with level wings, or grows.",
        source: DIHEDRAL,
        trim: Trim::AsFolded,
        claim: compared(Quantity::SideslipStiffness, Relation::Less, DART),
        miss: "A sideslip stiffness not below the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartDihedral20),
        says: "Its stall speed is not below the dart's.",
        source: Source::Physics {
            reasoning: "Tilted wings show less plan area to the air from below, and their lift leans inward, so the \
                        same sheet carries the same weight only at the same speed or a higher one.",
        },
        trim: Trim::AsFolded,
        claim: compared(Quantity::StallSpeed, Relation::NotLess, DART),
        miss: "A stall speed below the dart's.",
    },
    // The dart with a wider and a narrower wing.
    Expectation {
        about: corpus(Plane::DartWingWide),
        says: "Its stall speed is 0.80 to 0.95 times the dart's.",
        source: WING_AREA,
        trim: Trim::AsFolded,
        claim: compared(Quantity::StallSpeed, Relation::Ratio { from: 0.80, to: 0.95 }, DART),
        miss: "A ratio outside 0.80 to 0.95.",
    },
    Expectation {
        about: corpus(Plane::DartWingNarrow),
        says: "Its stall speed is 1.08 to 1.25 times the dart's.",
        source: WING_AREA,
        trim: Trim::AsFolded,
        claim: compared(Quantity::StallSpeed, Relation::Ratio { from: 1.08, to: 1.25 }, DART),
        miss: "A ratio outside 1.08 to 1.25.",
    },
    Expectation {
        about: corpus(Plane::DartWingWide),
        says: "Its best glide is flatter than the dart's.",
        source: WING_SPAN,
        trim: Trim::AsFolded,
        claim: compared(Quantity::BestGlideRatio, Relation::More, DART),
        miss: "A best glide ratio not above the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartWingNarrow),
        says: "Its best glide is steeper than the dart's.",
        source: WING_SPAN,
        trim: Trim::AsFolded,
        claim: compared(Quantity::BestGlideRatio, Relation::Less, DART),
        miss: "A best glide ratio not below the dart's.",
    },
    // The dart with the rear corner of its keel pushed in (request 132).
    Expectation {
        about: corpus(Plane::DartKeelCorner10),
        says: "It glides at the dart's speed, within 2 %.",
        source: KEEL_CORNER_WINGS,
        trim: Trim::AsFolded,
        claim: compared(Quantity::GlideSpeed, Relation::Ratio { from: 0.98, to: 1.02 }, DART),
        miss: "A glide speed more than 2 % from the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartKeelCorner20),
        says: "It glides at the dart's speed, within 2 %.",
        source: KEEL_CORNER_WINGS,
        trim: Trim::AsFolded,
        claim: compared(Quantity::GlideSpeed, Relation::Ratio { from: 0.98, to: 1.02 }, DART),
        miss: "A glide speed more than 2 % from the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartKeelCorner30),
        says: "It glides at the dart's speed, within 2 %.",
        source: KEEL_CORNER_WINGS,
        trim: Trim::AsFolded,
        claim: compared(Quantity::GlideSpeed, Relation::Ratio { from: 0.98, to: 1.02 }, DART),
        miss: "A glide speed more than 2 % from the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartKeelCorner10),
        says: "The air turns its nose back into the wind less strongly than the dart's.",
        source: KEEL_CORNER_SIDE,
        trim: Trim::AsFolded,
        claim: compared(Quantity::YawStiffness, Relation::Less, DART),
        miss: "A yaw stiffness not below the dart's.",
    },
    Expectation {
        about: corpus(Plane::DartKeelCorner20),
        says: "The air turns its nose back less strongly than with the 10 mm corner.",
        source: KEEL_CORNER_SIDE,
        trim: Trim::AsFolded,
        claim: compared(Quantity::YawStiffness, Relation::Less, corpus(Plane::DartKeelCorner10)),
        miss: "A yaw stiffness not below that of the 10 mm corner: the order turns round.",
    },
    Expectation {
        about: corpus(Plane::DartKeelCorner30),
        says: "The air turns its nose back less strongly than with the 20 mm corner.",
        source: KEEL_CORNER_SIDE,
        trim: Trim::AsFolded,
        claim: compared(Quantity::YawStiffness, Relation::Less, corpus(Plane::DartKeelCorner20)),
        miss: "A yaw stiffness not below that of the 20 mm corner: the order turns round.",
    },
];

pub const NOTES: &[Note] = &[
    Note {
        about: corpus(Plane::VeryEasy),
        says: "The great flights will please those with a bit more skill.",
        work: Work::Collins,
        place: "chapter 4, \"Very Easy\", introduction",
        why: "It names no throw and no measure of a great flight.",
    },
    Note {
        about: corpus(Plane::Javelin),
        says: "It has enough wing area to float a bit.",
        work: Work::Collins,
        place: "chapter 4, \"Javelin\", step 12",
        why: "It gives no measure of \"a bit\" and no plane to compare with.",
    },
    Note {
        about: corpus(Plane::FlyingLeaf),
        says: "Thrown hard with an exaggerated dihedral, it sometimes makes a long, slow, elegant flight.",
        work: Work::Ita,
        place: "chapter \"The Flying Leaf\", introduction",
        why: "The source says that the outcome varies, and gives no angle for the dihedral.",
    },
    Note {
        about: corpus(Plane::FlyingLeaf),
        says: "The wings can be made bigger or smaller.",
        work: Work::Ita,
        place: "chapter \"The Flying Leaf\", introduction",
        why: "It says nothing about the flight of the plane as the pictures fold it.",
    },
    Note {
        about: corpus(Plane::Icarus),
        says: "It is fun outdoors or from high places; if the wind catches it, it is gone.",
        work: Work::TodaDewar,
        place: "\"Icarus\", printed page 44, introduction",
        why: "The test has no wind and one release height.",
    },
];
