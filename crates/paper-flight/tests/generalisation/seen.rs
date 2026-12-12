//! The proof of the flying program on seen planes: entries of the same
//! typed kinds as those of the corpus, about the presets, whose answers the
//! tests of this crate and the flight page already give. The flying program
//! must decide each as written here before it flies a plane of the corpus
//! (`docs/flight/corpus.md`, "The rule for the test"). The presets are
//! seen planes, so nothing here says anything about generalisation.

use paper_flight::BalanceVerdict;
use paper_fold::{Preset, parse_program};

use crate::expectation::{Claim, Class, Quantity, Relation, Subject, Throw, Trim};
use crate::flight::{Asked, Fleet, Prepared, Verdict, first_balanced};

/// One entry on a seen plane, the verdict the flying program must give, and
/// where the crate already says so.
struct Known {
    about: Preset,
    claim: Claim,
    verdict: Verdict,
    known_from: &'static str,
}

const fn known(about: Preset, claim: Claim, verdict: Verdict, known_from: &'static str) -> Known {
    Known { about, claim, verdict, known_from }
}

const fn compared(quantity: Quantity, relation: Relation, than: Preset) -> Claim {
    Claim::Compared { quantity, relation, than: Subject::Preset(than) }
}

const GLIDES: &[Class] = &[Class::Glide, Class::StallAndRecovery];
const NOT_SUITED: &[Class] = &[Class::Loop, Class::Tumble, Class::RepeatedStalls, Class::FoldedUp];

const KNOWN: &[Known] = &[
    // Classes of a flight.
    known(
        Preset::ClassicDart,
        Claim::Class { throw: Throw::FIRM, one_of: &[Class::Glide] },
        Verdict::Hit,
        "flight page, D103: the dart glides from 8 and 10 m/s, 10° up; `corpus_flights.rs`: 9 m/s lands after 8 to 13 m",
    ),
    known(
        Preset::NakamuraLock,
        Claim::Class { throw: Throw::TOSS, one_of: GLIDES },
        Verdict::Hit,
        "`handling.rs`: thrown level at a speed it takes (3.8 to 7.8 m/s), a preset glides",
    ),
    known(
        Preset::TheStable,
        Claim::Class { throw: Throw::STRONG, one_of: NOT_SUITED },
        Verdict::Hit,
        "flight page, section 'The corpus, read': `the_stable` at 15 m/s, 10° up, tumbles (released at 5°; at its trim of 6.4° it loops, also in the set)",
    ),
    known(
        Preset::ClassicDart,
        Claim::Class { throw: Throw::FIRM, one_of: NOT_SUITED },
        Verdict::Miss,
        "the same flight as the first entry, asked for a class it does not get",
    ),
    // The verdict on the balance.
    known(
        Preset::TheBasic,
        Claim::Balance { one_of: &[BalanceVerdict::Balanced] },
        Verdict::Hit,
        "flight page, table of the presets: balanced, with its centre of mass behind the neutral point",
    ),
    known(
        Preset::TheBasic,
        Claim::Balance { one_of: &[BalanceVerdict::TailHeavy] },
        Verdict::Miss,
        "the same, asked for another verdict",
    ),
    // The speeds a plane takes.
    known(
        Preset::NakamuraLock,
        Claim::TakesSpeeds { from: 4.0, to: 6.0 },
        Verdict::Hit,
        "flight page, table of the presets: 3.8 to 7.8 m/s",
    ),
    known(
        Preset::TheBasic,
        Claim::TakesSpeeds { from: 4.0, to: 6.0 },
        Verdict::Miss,
        "flight page: balanced, and takes no speed gently (its path dips by more than 30°)",
    ),
    // Numbers with a unit.
    known(
        Preset::Suzanne,
        Claim::Number { quantity: Quantity::FastestThrow, from: 8.0, to: 60.0 },
        Verdict::Hit,
        "flight page, table of the presets: 5.4 to 10.2 m/s",
    ),
    known(
        Preset::TheBasic,
        Claim::Number { quantity: Quantity::FastestThrow, from: 0.0, to: 9.99 },
        Verdict::NotDecided,
        "it takes no speed, so it has no fastest throw",
    ),
    known(
        Preset::Suzanne,
        Claim::Number { quantity: Quantity::BankAfterError, from: 0.0, to: 29.9 },
        Verdict::Hit,
        "flight page, table of the presets: 3°",
    ),
    known(
        Preset::HeavyNosed,
        Claim::Number { quantity: Quantity::BankAfterError, from: 0.0, to: 29.9 },
        Verdict::Miss,
        "flight page, table of the presets: 30° (the count stops there)",
    ),
    // Orders between two planes, and a ratio.
    known(
        Preset::ClassicDart,
        compared(Quantity::GlideSpeed, Relation::More, Preset::TheChamp),
        Verdict::Hit,
        "flight page, table of the presets: 7.0 against 4.3 m/s",
    ),
    known(
        Preset::ClassicDart,
        compared(Quantity::GlideSpeed, Relation::Ratio { from: 0.93, to: 1.0 }, Preset::Suzanne),
        Verdict::Hit,
        "flight page, table of the presets: 7.0 against 7.2 m/s",
    ),
    known(
        Preset::TheChamp,
        compared(Quantity::BestGlideRatio, Relation::More, Preset::ClassicDart),
        Verdict::Hit,
        "flight page, D29 drag budget and the polars at 5 m/s: 4.2 to 4.4 against 3.4 to 3.5",
    ),
    known(
        Preset::ClassicDart,
        compared(Quantity::StaticMargin, Relation::More, Preset::TheBasic),
        Verdict::Hit,
        "flight page, table of the presets: centre of mass 4 % ahead of the neutral point against 12 % behind it",
    ),
    known(
        Preset::TheBasic,
        compared(Quantity::TrimAngle, Relation::More, Preset::ClassicDart),
        Verdict::Hit,
        "flight page, table of the presets: 13.2° against 5.0°",
    ),
    known(
        Preset::TheBasic,
        compared(Quantity::TrimAngle, Relation::Less, Preset::ClassicDart),
        Verdict::Miss,
        "the same order, asked the other way round",
    ),
    known(
        Preset::Suzanne,
        compared(Quantity::YawStiffness, Relation::More, Preset::ClassicDart),
        Verdict::Hit,
        "flight page, D28: the yaw stiffness `C_nβ`: +0.155 against +0.087",
    ),
    // Added on 2026-12-12 after the corpus flew, from review R29: the
    // kinds that the corpus uses and the entries above did not prove. The
    // flying program did not change for them. "paper-cli" means the
    // number of `paper-cli --program <preset> --report`, read before the
    // entry was run here.
    known(
        Preset::TheBasic,
        compared(Quantity::TrimAngle, Relation::NotLess, Preset::ClassicDart),
        Verdict::Hit,
        "flight page, table of the presets: 13.2° against 5.0°",
    ),
    known(
        Preset::ClassicDart,
        compared(Quantity::TrimAngle, Relation::NotLess, Preset::TheBasic),
        Verdict::Miss,
        "flight page, table of the presets: 5.0° against 13.2°",
    ),
    known(
        Preset::Suzanne,
        compared(Quantity::StallSpeed, Relation::More, Preset::ClassicDart),
        Verdict::Hit,
        "paper-cli: 2.46 against 1.94 m/s",
    ),
    known(
        Preset::ClassicDart,
        compared(Quantity::StallSpeed, Relation::More, Preset::Suzanne),
        Verdict::Miss,
        "paper-cli: 1.94 against 2.46 m/s",
    ),
    known(
        Preset::ClassicDart,
        compared(Quantity::SideslipStiffness, Relation::More, Preset::NakamuraLock),
        Verdict::Hit,
        "paper-cli: 2.17e-4 against 1.10e-4 m³",
    ),
    known(
        Preset::ClassicDart,
        compared(Quantity::SideslipStiffness, Relation::Less, Preset::NakamuraLock),
        Verdict::Miss,
        "paper-cli: 2.17e-4 against 1.10e-4 m³",
    ),
    known(
        Preset::ClassicDart,
        compared(Quantity::GlideSpeed, Relation::Ratio { from: 1.0, to: 1.1 }, Preset::Suzanne),
        Verdict::Miss,
        "flight page, table of the presets: 7.0 against 7.2 m/s, a ratio below 1",
    ),
    known(
        Preset::ClassicDart,
        Claim::TakesSpeeds { from: 4.0, to: 6.0 },
        Verdict::Miss,
        "flight page, table of the presets: it takes 6.0 to 8.7 m/s, so not 4 to 6",
    ),
];

#[test]
fn the_flying_program_decides_entries_on_seen_planes_as_the_crate_knows_them() {
    let asked: Vec<Asked> = KNOWN
        .iter()
        .map(|known| Asked { about: Subject::Preset(known.about), trim: Trim::AsFolded, claim: known.claim })
        .collect();
    let fleet = Fleet::for_statements(&asked);
    let decisions = fleet.decide_all(&asked);
    let mut wrong = Vec::new();
    for (known, decision) in KNOWN.iter().zip(&decisions) {
        let line = format!(
            "{}: {:?} -> {:?}: {} (known: {:?}, {})",
            known.about.id(),
            known.claim,
            decision.verdict(),
            decision.words(),
            known.verdict,
            known.known_from
        );
        println!("{line}");
        if decision.verdict() != known.verdict {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "decided otherwise than the crate knows:\n{}", wrong.join("\n"));
}

/// A plane of the fold test corpus that the model calls tail-heavy
/// (`tests/handling.rs`), as a seen plane that no rise can trim.
fn tail_heavy() -> paper_fold::FoldProgram {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../paper-fold/tests/corpus/glider_layered_leading_edge.ron");
    let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    parse_program(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The trim rule takes the first candidate that is balanced, in the order
/// given, and reports every verdict it met if none is.
#[test]
fn the_trim_rule_takes_the_first_balanced_candidate() {
    let candidates = [(0.0, tail_heavy()), (0.0005, Preset::ClassicDart.program()), (0.001, Preset::Suzanne.program())];
    match first_balanced("seen", candidates.clone()) {
        Prepared::Built { rise, .. } => assert_eq!(rise, Some(0.0005)),
        Prepared::NoTrim { tried } => panic!("no trim: {tried:?}"),
    }
    match first_balanced("seen", candidates.into_iter().take(1)) {
        Prepared::NoTrim { tried } => assert_eq!(tried, vec![(0.0, BalanceVerdict::TailHeavy)]),
        Prepared::Built { rise, .. } => panic!("trimmed at {rise:?}"),
    }
}
