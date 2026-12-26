//! Property tests for the version rules.
//!
//! The rule under test: no sequence of changes yields a lower level than its
//! most severe change. The first half holds the rules to it as plain
//! functions of levels and versions. The second half holds the whole of
//! classification to it, on pairs of release indexes generated from a list
//! of edits, and holds the check `build` makes to the minimum version.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use mif_release_core::CoreError;
use mif_release_core::changes::{ChangeList, classify, minimum_version, most_severe};
use mif_release_core::consumers::Consumers;
use mif_release_core::index::{Index, IndexOutput, IndexRecord, IndexType};
use mif_release_core::profile::{ChangeKind, Level, Profile, Status};
use mif_release_core::release::check_version;
use proptest::collection::{btree_map, btree_set, vec};
use proptest::prelude::*;
use proptest::sample::select;
use semver::Version;
use serde_json::json;

/// The cases each property runs.
const CASES: u32 = 2_000;
/// The most records a generated release changes.
const RECORDS: usize = 5;

const LEVELS: [Level; 3] = [Level::Patch, Level::Minor, Level::Major];

const KINDS: [ChangeKind; 19] = [
    ChangeKind::Correction,
    ChangeKind::RecordAdded,
    ChangeKind::Renamed,
    ChangeKind::Redefined,
    ChangeKind::AttributeChanged,
    ChangeKind::Moved,
    ChangeKind::StatusChanged,
    ChangeKind::BindingAdded,
    ChangeKind::BindingRemoved,
    ChangeKind::StrengthChanged,
    ChangeKind::Split,
    ChangeKind::Merged,
    ChangeKind::Retired,
    ChangeKind::ContractAttributeRemoved,
    ChangeKind::ContractAttributeRenamed,
    ChangeKind::ContractAttributeAdded,
    ChangeKind::OutputAdded,
    ChangeKind::OutputRemoved,
    ChangeKind::OutputReshaped,
];

static PROFILE: LazyLock<Profile> = LazyLock::new(|| {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault/release-profile.yaml");
    Profile::load(&path).unwrap()
});

static CONSUMERS: LazyLock<Consumers> = LazyLock::new(|| {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault/consumers.yaml");
    Consumers::load(&path).unwrap()
});

/// The fixture profile with these levels under `changeRules`.
fn profile_with(overrides: &BTreeMap<ChangeKind, Level>) -> Profile {
    let mut profile = PROFILE.clone();
    profile.change_rules.levels.clone_from(overrides);
    profile
}

/// The highest of `levels`, worked out without the ordering the code under
/// test relies on.
fn highest(levels: &[Level]) -> Option<Level> {
    [Level::Major, Level::Minor, Level::Patch]
        .into_iter()
        .find(|level| levels.contains(level))
}

fn level() -> impl Strategy<Value = Level> {
    select(LEVELS.to_vec())
}

fn kind() -> impl Strategy<Value = ChangeKind> {
    select(KINDS.to_vec())
}

fn overrides() -> impl Strategy<Value = BTreeMap<ChangeKind, Level>> {
    btree_map(kind(), level(), 0..=KINDS.len())
}

/// One number of a version: small most of the time, so that generated
/// versions often tie, and anything below the largest `u64` otherwise.
fn number() -> impl Strategy<Value = u64> {
    prop_oneof![4 => 0_u64..5, 1 => 5_u64..u64::MAX]
}

fn version() -> impl Strategy<Value = Version> {
    (number(), number(), number())
        .prop_map(|(major, minor, patch)| Version::new(major, minor, patch))
}

fn version_below_one() -> impl Strategy<Value = Version> {
    (number(), number()).prop_map(|(minor, patch)| Version::new(0, minor, patch))
}

fn version_from_one() -> impl Strategy<Value = Version> {
    (1_u64..u64::MAX, number(), number())
        .prop_map(|(major, minor, patch)| Version::new(major, minor, patch))
}

/// What one release does to one record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit {
    Keep,
    Correct,
    Rename,
    Redefine,
    Reroute,
    Renotate,
    Strengthen,
    Propose,
    Phase,
    Retire,
}

impl Edit {
    const ALL: [Self; 10] = [
        Self::Keep,
        Self::Correct,
        Self::Rename,
        Self::Redefine,
        Self::Reroute,
        Self::Renotate,
        Self::Strengthen,
        Self::Propose,
        Self::Phase,
        Self::Retire,
    ];

    /// The kind of change the edit is reported as.
    const fn kind(self) -> Option<ChangeKind> {
        match self {
            Self::Keep => None,
            Self::Correct => Some(ChangeKind::Correction),
            Self::Rename => Some(ChangeKind::Renamed),
            Self::Redefine => Some(ChangeKind::Redefined),
            Self::Reroute | Self::Renotate => Some(ChangeKind::AttributeChanged),
            Self::Strengthen => Some(ChangeKind::StrengthChanged),
            Self::Propose | Self::Phase => Some(ChangeKind::StatusChanged),
            Self::Retire => Some(ChangeKind::Retired),
        }
    }
}

/// What one release does to the release as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Whole {
    DropOutput,
    ReshapeOutput,
    DropContractAttribute,
}

impl Whole {
    const ALL: [Self; 3] = [
        Self::DropOutput,
        Self::ReshapeOutput,
        Self::DropContractAttribute,
    ];

    const fn kind(self) -> ChangeKind {
        match self {
            Self::DropOutput => ChangeKind::OutputRemoved,
            Self::ReshapeOutput => ChangeKind::OutputReshaped,
            Self::DropContractAttribute => ChangeKind::ContractAttributeRemoved,
        }
    }
}

/// A previous release and the edits made since.
#[derive(Debug, Clone)]
struct Scenario {
    previous: Version,
    /// One edit for each record of the previous release.
    edits: Vec<Edit>,
    /// The records added.
    added: usize,
    whole: BTreeSet<Whole>,
}

impl Scenario {
    /// The kind of each change the edits make.
    fn kinds(&self) -> Vec<ChangeKind> {
        let added = (self.added > 0).then_some(ChangeKind::RecordAdded);
        self.edits
            .iter()
            .filter_map(|edit| edit.kind())
            .chain(self.whole.iter().map(|whole| whole.kind()))
            .chain(added)
            .collect()
    }

    /// The scenario with some of its edits left out: an edit stays when its
    /// place in `kept` is true. The places after the records are the three
    /// edits to the whole release and the added records.
    fn only(&self, kept: &[bool]) -> Self {
        let stays = |place: usize| kept.get(place).copied().unwrap_or(false);
        let edits = self.edits.iter().enumerate();
        Self {
            previous: self.previous.clone(),
            edits: edits
                .map(|(place, edit)| if stays(place) { *edit } else { Edit::Keep })
                .collect(),
            added: if stays(RECORDS + Whole::ALL.len()) {
                self.added
            } else {
                0
            },
            whole: Whole::ALL
                .into_iter()
                .enumerate()
                .filter(|(place, whole)| stays(RECORDS + place) && self.whole.contains(whole))
                .map(|(_, whole)| whole)
                .collect(),
        }
    }

    fn before(&self) -> Index {
        let records = (0..self.edits.len()).map(|n| record(n, Edit::Keep));
        index(
            &self.previous.to_string(),
            records.collect(),
            &BTreeSet::new(),
        )
    }

    fn after(&self) -> Index {
        let edited = self.edits.iter().enumerate();
        let added = (0..self.added).map(|n| record(900 + n, Edit::Keep));
        let records = edited.map(|(n, edit)| record(n, *edit)).chain(added);
        index("0.0.0", records.collect(), &self.whole)
    }

    fn compare(&self, profile: &Profile) -> ChangeList {
        classify(
            Some(&self.before()),
            &self.after(),
            profile,
            &CONSUMERS,
            None,
        )
    }
}

fn scenario() -> impl Strategy<Value = Scenario> {
    (
        version(),
        vec(select(Edit::ALL.to_vec()), 0..=RECORDS),
        0_usize..3,
        btree_set(select(Whole::ALL.to_vec()), 0..=Whole::ALL.len()),
    )
        .prop_map(|(previous, edits, added, whole)| Scenario {
            previous,
            edits,
            added,
            whole,
        })
}

/// The index record of rule `n` after `edit`.
fn record(n: usize, edit: Edit) -> IndexRecord {
    let text =
        |changing: Edit, old: &str, new: &str| if edit == changing { new } else { old }.to_owned();
    let name = text(Edit::Rename, "Rule", "Rule, renamed");
    let attributes = json!({
        "name": name,
        "statements": text(Edit::Redefine, "Moor before dusk.", "Moor before dark."),
        "hardness": text(Edit::Strengthen, "soft", "hard"),
        "exception_path": text(Edit::Reroute, "harbour master", "duty officer"),
    });
    IndexRecord {
        key: format!("00000000-0000-5000-8000-{n:012}"),
        entity_type: "constraint".to_owned(),
        notation: format!("{}-{n}", text(Edit::Renotate, "C", "D")),
        earlier_notations: Vec::new(),
        name,
        status: match edit {
            Edit::Propose => Status::Proposed,
            Edit::Phase => Status::Retiring,
            Edit::Retire => Status::Retired,
            _ => Status::Accepted,
        },
        parent: None,
        successors: Vec::new(),
        attributes: attributes.as_object().cloned().unwrap_or_default(),
        sha256: text(Edit::Correct, "0", "1").repeat(64),
    }
}

fn index(version: &str, records: Vec<IndexRecord>, whole: &BTreeSet<Whole>) -> Index {
    let mut contract = vec!["name", "statements", "hardness", "status", "exception_path"];
    if !whole.contains(&Whole::DropContractAttribute) {
        contract.push("verification");
    }
    let tables = if whole.contains(&Whole::ReshapeOutput) {
        "0.2.0"
    } else {
        "0.1.0"
    };
    let output = |name: &str, version: &str| IndexOutput {
        name: name.to_owned(),
        version: version.to_owned(),
        mapping_sha256: None,
    };
    let mut outputs = vec![output("tables", tables)];
    if !whole.contains(&Whole::DropOutput) {
        outputs.push(output("policy", "0.1.0"));
    }
    let constraint = IndexType {
        contract: contract.into_iter().map(str::to_owned).collect(),
        status_attribute: "status".to_owned(),
        parent_attribute: None,
    };
    Index {
        format_version: "0.3.0".to_owned(),
        version: version.to_owned(),
        types: BTreeMap::from([("constraint".to_owned(), constraint)]),
        outputs,
        records,
        relationships: Vec::new(),
    }
}

/// The level a change list states, or `None` when it states no changes.
fn stated(list: &ChangeList) -> Option<Level> {
    LEVELS
        .into_iter()
        .find(|level| level.as_str() == list.level)
}

/// The lowest version a change list allows.
fn minimum(list: &ChangeList) -> Option<Version> {
    list.minimum_version
        .as_deref()
        .map(|text| Version::parse(text).unwrap())
}

/// The records in another order: sorted by the rank each is dealt.
fn reordered(records: &[IndexRecord], ranks: &[u8]) -> Vec<IndexRecord> {
    let mut dealt: Vec<(u8, &IndexRecord)> = ranks.iter().copied().zip(records).collect();
    dealt.sort_by_key(|(rank, _)| *rank);
    dealt
        .into_iter()
        .map(|(_, record)| record.clone())
        .collect()
}

/// The highest version below `version`, for a version above 0.0.0.
const fn just_below(version: &Version) -> Version {
    match (version.major, version.minor, version.patch) {
        (major, minor, patch) if patch > 0 => Version::new(major, minor, patch - 1),
        (major, minor, _) if minor > 0 => Version::new(major, minor - 1, u64::MAX),
        (major, _, _) => Version::new(major.saturating_sub(1), u64::MAX, u64::MAX),
    }
}

fn too_low(result: &Result<(), CoreError>) -> bool {
    matches!(
        result,
        Err(CoreError::Refused {
            reason: "version-too-low",
            ..
        })
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(CASES))]

    /// The level of a list of changes is the highest level among them, and
    /// so is never lower than any one of them.
    #[test]
    fn the_level_of_a_list_is_the_highest_level_among_its_changes(
        levels in vec(level(), 1..40),
    ) {
        let whole = most_severe(levels.iter().copied());
        prop_assert_eq!(whole, highest(&levels));
        prop_assert!(levels.iter().all(|level| Some(*level) <= whole));
    }

    /// One more change never lowers the level of a list.
    #[test]
    fn adding_a_change_never_lowers_the_level(
        levels in vec(level(), 0..40),
        added in level(),
        place in any::<prop::sample::Index>(),
    ) {
        let before = most_severe(levels.iter().copied());
        let mut longer = levels.clone();
        longer.insert(place.index(levels.len() + 1), added);
        let after = most_severe(longer);
        prop_assert!(after >= before);
        prop_assert!(after >= Some(added));
    }

    /// The order of the changes does not affect the level.
    #[test]
    fn the_order_of_the_changes_does_not_affect_the_level(
        (levels, shuffled) in vec(level(), 1..40)
            .prop_flat_map(|levels| (Just(levels.clone()), Just(levels).prop_shuffle())),
    ) {
        prop_assert_eq!(most_severe(levels), most_severe(shuffled));
    }

    /// The minimum next version is above the previous version at every
    /// level, and a more severe level never yields a lower minimum.
    #[test]
    fn the_minimum_version_is_above_the_previous_and_rises_with_the_level(
        previous in version(),
        a in level(),
        b in level(),
    ) {
        let (lower, higher) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(minimum_version(&previous, lower) > previous);
        prop_assert!(minimum_version(&previous, higher) > previous);
        prop_assert!(minimum_version(&previous, lower) <= minimum_version(&previous, higher));
    }

    /// Below 1.0 a major change raises the minor number and leaves the major
    /// number at 0, as a minor change does.
    #[test]
    fn below_one_a_major_change_raises_the_minor_number(previous in version_below_one()) {
        let next = Version::new(0, previous.minor + 1, 0);
        prop_assert_eq!(&minimum_version(&previous, Level::Major), &next);
        prop_assert_eq!(&minimum_version(&previous, Level::Minor), &next);
    }

    /// From 1.0 a major change raises the major number, a minor change the
    /// minor number, and at any version a patch change the patch number.
    #[test]
    fn from_one_each_level_raises_its_own_number(
        previous in version_from_one(),
        any_previous in version(),
    ) {
        let (major, minor) = (previous.major, previous.minor);
        prop_assert_eq!(minimum_version(&previous, Level::Major), Version::new(major + 1, 0, 0));
        prop_assert_eq!(minimum_version(&previous, Level::Minor), Version::new(major, minor + 1, 0));
        let Version { major, minor, patch, .. } = any_previous;
        prop_assert_eq!(
            minimum_version(&any_previous, Level::Patch),
            Version::new(major, minor, patch + 1)
        );
    }

    /// A profile's change rules raise the level of a kind and never lower
    /// it, and the level of a list of kinds is the highest level so raised.
    #[test]
    fn with_change_rules_the_level_of_a_list_is_the_highest_raised_level(
        overrides in overrides(),
        kinds in vec(kind(), 1..40),
    ) {
        let profile = profile_with(&overrides);
        let mut levels = Vec::new();
        for kind in &kinds {
            let raised = profile.level_of(*kind);
            let ruled = overrides.get(kind).copied().unwrap_or(Level::Patch);
            prop_assert_eq!(Some(raised), highest(&[kind.default_level(), ruled]));
            prop_assert!(raised >= kind.default_level());
            levels.push(raised);
        }
        prop_assert_eq!(most_severe(levels.iter().copied()), highest(&levels));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(CASES))]

    /// Through classification, with the profile's change rules applied: the
    /// list states the highest level among its changes, no change is below
    /// the level its kind has under the profile, the list is not below the
    /// level of any edit made, and the minimum version is the one that level
    /// gives.
    #[test]
    fn a_change_list_states_the_highest_level_among_its_changes(
        scenario in scenario(),
        overrides in overrides(),
    ) {
        let profile = profile_with(&overrides);
        let list = scenario.compare(&profile);
        let levels: Vec<Level> = list.changes.iter().map(|change| change.level).collect();
        let level = stated(&list);

        prop_assert!(list.refusals.is_empty());
        prop_assert_eq!(level, highest(&levels));
        prop_assert_eq!(list.level == "none", list.changes.is_empty());
        prop_assert_eq!(list.breaking, level == Some(Level::Major));
        for change in &list.changes {
            prop_assert!(change.level >= profile.level_of(change.kind));
            prop_assert_eq!(change.breaking, change.level == Level::Major);
        }
        for kind in scenario.kinds() {
            prop_assert!(list.changes.iter().any(|change| change.kind == kind));
            prop_assert!(level >= Some(profile.level_of(kind)));
        }
        let expected = level.map(|level| minimum_version(&scenario.previous, level));
        prop_assert_eq!(minimum(&list), expected);
    }

    /// Through classification: a release that makes more edits is never at
    /// a lower level, and never allows a lower version, than one that makes
    /// only some of them.
    #[test]
    fn more_edits_never_lower_the_level_of_a_change_list(
        scenario in scenario(),
        overrides in overrides(),
        kept in vec(any::<bool>(), RECORDS + Whole::ALL.len() + 1),
    ) {
        let profile = profile_with(&overrides);
        let more = scenario.compare(&profile);
        let fewer = scenario.only(&kept).compare(&profile);
        prop_assert!(stated(&fewer) <= stated(&more));
        prop_assert!(minimum(&fewer) <= minimum(&more));
        prop_assert!(fewer.changes.len() <= more.changes.len());
    }

    /// Through classification: the order of the records in either index
    /// changes nothing in the change list.
    #[test]
    fn the_order_of_the_records_does_not_affect_a_change_list(
        scenario in scenario(),
        overrides in overrides(),
        ranks in vec(any::<u8>(), 2 * (RECORDS + 3)),
    ) {
        let profile = profile_with(&overrides);
        let (mut before, mut after) = (scenario.before(), scenario.after());
        let list = classify(Some(&before), &after, &profile, &CONSUMERS, None);
        let (first, second) = ranks.split_at(RECORDS + 3);
        before.records = reordered(&before.records, first);
        after.records = reordered(&after.records, second);
        prop_assert_eq!(after.records.len(), scenario.edits.len() + scenario.added);
        let shuffled = classify(Some(&before), &after, &profile, &CONSUMERS, None);
        prop_assert_eq!(shuffled, list);
    }

    /// The check `build` makes: a version is accepted exactly when it is at
    /// or above the minimum the changes allow, or, when nothing changed,
    /// when it is above the previous version.
    #[test]
    fn a_version_is_accepted_exactly_when_it_reaches_the_minimum(
        scenario in scenario(),
        overrides in overrides(),
        asked in version(),
    ) {
        let list = scenario.compare(&profile_with(&overrides));
        let accepted = stated(&list).map_or_else(
            || asked > scenario.previous,
            |level| asked >= minimum_version(&scenario.previous, level),
        );
        let result = check_version(&asked, &list);
        prop_assert_eq!(result.is_ok(), accepted);
        prop_assert_eq!(too_low(&result), !accepted);
    }

    /// The same check at the edges: the previous version is refused, the
    /// minimum is accepted, and the highest version below it is refused.
    #[test]
    fn the_minimum_is_accepted_and_the_version_just_below_it_is_refused(
        scenario in scenario(),
        overrides in overrides(),
    ) {
        let list = scenario.compare(&profile_with(&overrides));
        prop_assert!(too_low(&check_version(&scenario.previous, &list)));
        if let Some(minimum) = minimum(&list) {
            prop_assert!(check_version(&minimum, &list).is_ok());
            prop_assert!(too_low(&check_version(&just_below(&minimum), &list)));
        }
    }

    /// A release that removes a record is refused at every version.
    #[test]
    fn a_refusal_is_refused_at_every_version(
        scenario in scenario().prop_filter("a record to remove", |s| !s.edits.is_empty()),
        asked in version(),
    ) {
        let mut after = scenario.after();
        after.records.remove(0);
        let list = classify(Some(&scenario.before()), &after, &PROFILE, &CONSUMERS, None);
        prop_assert_eq!(list.minimum_version.as_deref(), None);
        let refused = matches!(
            check_version(&asked, &list),
            Err(CoreError::Refused { reason: "record-removed", .. })
        );
        prop_assert!(refused);
    }

    /// A first release may take any version.
    #[test]
    fn a_first_release_may_take_any_version(scenario in scenario(), asked in version()) {
        let list = classify(None, &scenario.after(), &PROFILE, &CONSUMERS, None);
        prop_assert_eq!(list.level.as_str(), "initial");
        prop_assert!(check_version(&asked, &list).is_ok());
    }
}
