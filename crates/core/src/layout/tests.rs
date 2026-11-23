use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

use proptest::prelude::*;

use crate::catalog::{Order, ProfileId};
use crate::fixture::{KESTREL, QUILLMERE, catalog, profile, profile_in, read_whole};
use crate::layout::{Edit, Folder, FolderId, Layout, LayoutError, reconcile};

fn folder(id: u64, name: &str) -> Folder {
    Folder {
        id: FolderId(id),
        name: name.to_owned(),
    }
}

fn applied(edits: &[Edit]) -> Layout {
    let catalog = catalog(&["p1", "p2", "p3"]);
    edits.iter().fold(Layout::default(), |layout, edit| {
        layout.apply(edit, &catalog).unwrap()
    })
}

fn refusal(layout: &Layout, edit: &Edit) -> LayoutError {
    layout
        .apply(edit, &catalog(&["p1", "p2", "p3"]))
        .unwrap_err()
}

fn create(name: &str) -> Edit {
    Edit::CreateFolder(name.to_owned())
}

fn file(selector: &str, folder: u64) -> Edit {
    Edit::File {
        profile: profile(selector),
        folder: FolderId(folder),
    }
}

fn rename(folder: u64, name: &str) -> Edit {
    Edit::RenameFolder {
        folder: FolderId(folder),
        name: name.to_owned(),
    }
}

#[test]
fn a_new_layout_has_no_folders_no_filed_profiles_no_pins_and_the_browser_order() {
    assert_eq!(
        Layout::default(),
        Layout {
            folders: Vec::new(),
            filed: BTreeMap::new(),
            pinned: Vec::new(),
            order: Order::Browser,
        }
    );
}

#[test]
fn pinning_adds_the_profile_after_those_pinned_before() {
    let layout = applied(&[Edit::Pin(profile("p2")), Edit::Pin(profile("p1"))]);

    assert_eq!(layout.pinned, [profile("p2"), profile("p1")]);
}

#[test]
fn a_pinned_profile_is_reported_pinned_and_another_is_not() {
    let layout = applied(&[Edit::Pin(profile("p2"))]);

    assert_eq!(
        (
            layout.is_pinned(&profile("p2")),
            layout.is_pinned(&profile("p1"))
        ),
        (true, false)
    );
}

#[test]
fn pinning_a_pinned_profile_changes_nothing() {
    let layout = applied(&[Edit::Pin(profile("p2")), Edit::Pin(profile("p1"))]);

    let pinned_again = layout
        .apply(&Edit::Pin(profile("p2")), &catalog(&["p1", "p2"]))
        .unwrap();

    assert_eq!(pinned_again, layout);
}

#[test]
fn pinning_a_profile_outside_the_catalog_is_refused() {
    assert_eq!(
        refusal(&Layout::default(), &Edit::Pin(profile("p9"))),
        LayoutError::NoSuchProfile {
            profile: profile("p9")
        }
    );
}

#[test]
fn unpinning_removes_the_profile_and_keeps_the_others_in_order() {
    let layout = applied(&[
        Edit::Pin(profile("p3")),
        Edit::Pin(profile("p1")),
        Edit::Pin(profile("p2")),
        Edit::Unpin(profile("p1")),
    ]);

    assert_eq!(layout.pinned, [profile("p3"), profile("p2")]);
}

#[test]
fn unpinning_an_unpinned_profile_changes_nothing() {
    let layout = applied(&[Edit::Pin(profile("p3"))]);

    let unpinned = layout
        .apply(&Edit::Unpin(profile("p1")), &catalog(&["p1", "p3"]))
        .unwrap();

    assert_eq!(unpinned, layout);
}

#[test]
fn unpinning_a_profile_outside_the_catalog_is_refused() {
    let layout = applied(&[Edit::Pin(profile("p3"))]);

    let refused = layout.apply(&Edit::Unpin(profile("p3")), &catalog(&["p1"]));

    assert_eq!(
        refused,
        Err(LayoutError::NoSuchProfile {
            profile: profile("p3")
        })
    );
}

#[test]
fn filing_puts_the_profile_in_the_folder() {
    let layout = applied(&[create("Tidewater"), create("Kiln"), file("p2", 2)]);

    assert_eq!(layout.folder_of(&profile("p2")), Some(&folder(2, "Kiln")));
}

#[test]
fn filing_a_filed_profile_moves_it_to_the_other_folder() {
    let layout = applied(&[
        create("Tidewater"),
        create("Kiln"),
        file("p2", 2),
        file("p2", 1),
    ]);

    assert_eq!(layout.filed, BTreeMap::from([(profile("p2"), FolderId(1))]));
}

#[test]
fn filing_a_profile_outside_the_catalog_is_refused() {
    let layout = applied(&[create("Tidewater")]);

    assert_eq!(
        refusal(&layout, &file("p9", 1)),
        LayoutError::NoSuchProfile {
            profile: profile("p9")
        }
    );
}

#[test]
fn filing_into_a_folder_that_does_not_exist_is_refused() {
    let layout = applied(&[create("Tidewater")]);

    assert_eq!(
        refusal(&layout, &file("p1", 2)),
        LayoutError::NoSuchFolder {
            folder: FolderId(2)
        }
    );
}

#[test]
fn unfiling_takes_the_profile_out_of_its_folder() {
    let layout = applied(&[
        create("Tidewater"),
        file("p1", 1),
        file("p2", 1),
        Edit::Unfile(profile("p1")),
    ]);

    assert_eq!(
        (layout.folder_of(&profile("p1")), layout.filed.len()),
        (None, 1)
    );
}

#[test]
fn unfiling_an_unfiled_profile_changes_nothing() {
    let layout = applied(&[create("Tidewater"), file("p2", 1)]);

    let unfiled = layout
        .apply(&Edit::Unfile(profile("p1")), &catalog(&["p1", "p2"]))
        .unwrap();

    assert_eq!(unfiled, layout);
}

#[test]
fn unfiling_a_profile_outside_the_catalog_is_refused() {
    let layout = applied(&[create("Tidewater"), file("p2", 1)]);

    let refused = layout.apply(&Edit::Unfile(profile("p2")), &catalog(&["p1"]));

    assert_eq!(
        refused,
        Err(LayoutError::NoSuchProfile {
            profile: profile("p2")
        })
    );
}

#[test]
fn a_created_folder_is_added_last_with_its_name_trimmed() {
    let layout = applied(&[create("Tidewater"), create("  Kiln Rota \t")]);

    assert_eq!(
        layout.folders,
        [folder(1, "Tidewater"), folder(2, "Kiln Rota")]
    );
}

#[test]
fn a_created_folder_takes_the_id_one_higher_than_the_highest_id_held() {
    let layout = applied(&[
        create("Tidewater"),
        create("Kiln"),
        Edit::DeleteFolder(FolderId(1)),
        create("Harbour"),
    ]);

    assert_eq!(layout.folders, [folder(2, "Kiln"), folder(3, "Harbour")]);
}

#[test]
fn creating_a_folder_with_a_blank_name_is_refused() {
    assert_eq!(
        refusal(&Layout::default(), &create(" \t ")),
        LayoutError::BlankName
    );
}

#[test]
fn creating_a_folder_with_the_name_of_another_in_another_case_is_refused() {
    let layout = applied(&[create("Tidewater")]);

    assert_eq!(
        refusal(&layout, &create(" tIDEWATER ")),
        LayoutError::NameTaken {
            name: "tIDEWATER".to_owned()
        }
    );
}

#[test]
fn renaming_a_folder_keeps_its_place_and_stores_the_name_trimmed() {
    let layout = applied(&[create("Tidewater"), create("Kiln"), rename(1, " Harbour ")]);

    assert_eq!(layout.folders, [folder(1, "Harbour"), folder(2, "Kiln")]);
}

#[test]
fn renaming_a_folder_that_does_not_exist_is_refused() {
    let layout = applied(&[create("Tidewater")]);

    assert_eq!(
        refusal(&layout, &rename(4, "Harbour")),
        LayoutError::NoSuchFolder {
            folder: FolderId(4)
        }
    );
}

#[test]
fn renaming_a_folder_to_a_blank_name_is_refused() {
    let layout = applied(&[create("Tidewater")]);

    assert_eq!(refusal(&layout, &rename(1, "  ")), LayoutError::BlankName);
}

#[test]
fn renaming_a_folder_to_the_name_of_another_in_another_case_is_refused() {
    let layout = applied(&[create("Tidewater"), create("Kiln")]);

    assert_eq!(
        refusal(&layout, &rename(2, "TIDEWATER")),
        LayoutError::NameTaken {
            name: "TIDEWATER".to_owned()
        }
    );
}

#[test]
fn renaming_a_folder_to_its_own_name_in_another_case_is_allowed() {
    let layout = applied(&[create("Tidewater"), rename(1, "TideWater")]);

    assert_eq!(layout.folders, [folder(1, "TideWater")]);
}

#[test]
fn deleting_a_folder_removes_it_and_unfiles_only_its_profiles() {
    let layout = applied(&[
        create("Tidewater"),
        create("Kiln"),
        file("p1", 1),
        file("p2", 2),
        file("p3", 1),
        Edit::DeleteFolder(FolderId(1)),
    ]);

    assert_eq!(
        (layout.folders, layout.filed),
        (
            vec![folder(2, "Kiln")],
            BTreeMap::from([(profile("p2"), FolderId(2))])
        )
    );
}

#[test]
fn deleting_a_folder_that_does_not_exist_is_refused() {
    let layout = applied(&[create("Tidewater")]);

    assert_eq!(
        refusal(&layout, &Edit::DeleteFolder(FolderId(3))),
        LayoutError::NoSuchFolder {
            folder: FolderId(3)
        }
    );
}

#[test]
fn choosing_an_ordering_keeps_it() {
    let layout = applied(&[Edit::ChooseOrder(Order::Recent)]);

    assert_eq!(layout.order, Order::Recent);
}

#[test]
fn reconciling_drops_pins_outside_the_catalog_and_keeps_the_rest_in_order() {
    let layout = applied(&[
        Edit::Pin(profile("p3")),
        Edit::Pin(profile("p2")),
        Edit::Pin(profile("p1")),
    ]);

    let reconciled = reconcile(&layout, &catalog(&["p1", "p3"]), &read_whole(&[QUILLMERE]));

    assert_eq!(reconciled.pinned, [profile("p3"), profile("p1")]);
}

#[test]
fn reconciling_drops_filed_profiles_outside_the_catalog() {
    let layout = applied(&[create("Tidewater"), file("p1", 1), file("p2", 1)]);

    let reconciled = reconcile(&layout, &catalog(&["p2"]), &read_whole(&[QUILLMERE]));

    assert_eq!(
        reconciled.filed,
        BTreeMap::from([(profile("p2"), FolderId(1))])
    );
}

#[test]
fn reconciling_drops_filed_profiles_naming_no_folder() {
    let layout = Layout {
        folders: vec![folder(2, "Kiln")],
        filed: BTreeMap::from([(profile("p1"), FolderId(1)), (profile("p2"), FolderId(2))]),
        ..Layout::default()
    };

    let reconciled = reconcile(&layout, &catalog(&["p1", "p2"]), &read_whole(&[QUILLMERE]));

    assert_eq!(
        reconciled.filed,
        BTreeMap::from([(profile("p2"), FolderId(2))])
    );
}

#[test]
fn reconciling_keeps_the_folders_and_the_ordering() {
    let layout = applied(&[
        create("Tidewater"),
        create("Kiln"),
        Edit::ChooseOrder(Order::Name),
    ]);

    let reconciled = reconcile(&layout, &BTreeSet::new(), &read_whole(&[QUILLMERE]));

    assert_eq!(
        (reconciled.folders, reconciled.order),
        (vec![folder(1, "Tidewater"), folder(2, "Kiln")], Order::Name)
    );
}

#[test]
fn reconciling_keeps_the_pins_and_filed_profiles_under_a_folder_that_was_not_read_whole() {
    let layout = Layout {
        folders: vec![folder(1, "Tidewater")],
        filed: BTreeMap::from([(profile_in(KESTREL, "Profile 2"), FolderId(1))]),
        pinned: vec![profile_in(KESTREL, "Profile 5")],
        ..Layout::default()
    };

    let reconciled = reconcile(&layout, &catalog(&["p1"]), &read_whole(&[QUILLMERE]));

    assert_eq!(reconciled, layout);
}

#[test]
fn reconciling_drops_keys_naming_no_profile_under_a_folder_read_whole_while_another_was_not() {
    let layout = Layout {
        folders: vec![folder(1, "Tidewater")],
        filed: BTreeMap::from([
            (profile("p2"), FolderId(1)),
            (profile_in(KESTREL, "Profile 2"), FolderId(1)),
        ]),
        pinned: vec![profile("p1"), profile_in(KESTREL, "Profile 5")],
        ..Layout::default()
    };

    let reconciled = reconcile(&layout, &catalog(&["p3"]), &read_whole(&[QUILLMERE]));

    assert_eq!(
        (reconciled.pinned, reconciled.filed),
        (
            vec![profile_in(KESTREL, "Profile 5")],
            BTreeMap::from([(profile_in(KESTREL, "Profile 2"), FolderId(1))])
        )
    );
}

#[test]
fn reconciling_drops_a_profile_under_a_folder_not_read_whole_when_it_is_filed_in_no_folder() {
    let layout = Layout {
        folders: vec![folder(2, "Kiln")],
        filed: BTreeMap::from([
            (profile_in(KESTREL, "Profile 2"), FolderId(1)),
            (profile_in(KESTREL, "Profile 5"), FolderId(2)),
        ]),
        ..Layout::default()
    };

    let reconciled = reconcile(&layout, &BTreeSet::new(), &BTreeSet::new());

    assert_eq!(
        reconciled.filed,
        BTreeMap::from([(profile_in(KESTREL, "Profile 5"), FolderId(2))])
    );
}

const SELECTORS: [&str; 4] = ["p1", "p2", "p3", "p4"];

fn any_selector() -> impl Strategy<Value = &'static str> {
    prop::sample::select(SELECTORS.as_slice())
}

fn any_catalog() -> impl Strategy<Value = BTreeSet<ProfileId>> {
    prop::sample::subsequence(SELECTORS.as_slice(), 0..=SELECTORS.len())
        .prop_map(|selectors| catalog(&selectors))
}

fn any_catalog_in_any_folder() -> impl Strategy<Value = BTreeSet<ProfileId>> {
    prop::collection::btree_set(any_profile_in_any_folder(), 0..8)
}

fn any_name() -> impl Strategy<Value = String> {
    prop::sample::select(
        [
            "Tidewater",
            " tidewater",
            "TIDEWATER ",
            "Kiln",
            "kILN",
            "Harbour",
            "",
            " \t ",
        ]
        .as_slice(),
    )
    .prop_map(str::to_owned)
}

fn any_folder_id() -> impl Strategy<Value = FolderId> {
    (1_u64..=5).prop_map(FolderId)
}

fn any_order() -> impl Strategy<Value = Order> {
    prop_oneof![Just(Order::Name), Just(Order::Recent), Just(Order::Browser)]
}

fn any_edit() -> impl Strategy<Value = Edit> {
    let any_profile = || any_selector().prop_map(profile);
    prop_oneof![
        any_profile().prop_map(Edit::Pin),
        any_profile().prop_map(Edit::Unpin),
        (any_profile(), any_folder_id())
            .prop_map(|(profile, folder)| Edit::File { profile, folder }),
        any_profile().prop_map(Edit::Unfile),
        any_name().prop_map(Edit::CreateFolder),
        (any_folder_id(), any_name())
            .prop_map(|(folder, name)| Edit::RenameFolder { folder, name }),
        any_folder_id().prop_map(Edit::DeleteFolder),
        any_order().prop_map(Edit::ChooseOrder),
    ]
}

const DATA_DIRS: [&str; 2] = [QUILLMERE, KESTREL];

fn any_profile_in_any_folder() -> impl Strategy<Value = ProfileId> {
    (prop::sample::select(DATA_DIRS.as_slice()), any_selector())
        .prop_map(|(data_dir, selector)| profile_in(data_dir, selector))
}

fn any_read_whole() -> impl Strategy<Value = BTreeSet<PathBuf>> {
    prop::sample::subsequence(DATA_DIRS.as_slice(), 0..=DATA_DIRS.len())
        .prop_map(|data_dirs| read_whole(&data_dirs))
}

fn any_layout() -> impl Strategy<Value = Layout> {
    (
        prop::collection::vec((any_folder_id(), any_name()), 0..4),
        prop::collection::btree_map(any_profile_in_any_folder(), any_folder_id(), 0..6),
        prop::collection::vec(any_profile_in_any_folder(), 0..7),
        any_order(),
    )
        .prop_map(|(folders, filed, pinned, order)| Layout {
            folders: folders
                .into_iter()
                .map(|(id, name)| Folder { id, name })
                .collect(),
            filed,
            pinned,
            order,
        })
}

fn assert_rules(layout: &Layout, catalog: &BTreeSet<ProfileId>) {
    let ids: HashSet<FolderId> = layout.folders.iter().map(|folder| folder.id).collect();
    let names: HashSet<String> = layout
        .folders
        .iter()
        .map(|folder| folder.name.to_lowercase())
        .collect();
    let pins: HashSet<&ProfileId> = layout.pinned.iter().collect();
    assert_eq!(ids.len(), layout.folders.len(), "{layout:?}");
    assert_eq!(names.len(), layout.folders.len(), "{layout:?}");
    assert!(
        layout
            .folders
            .iter()
            .all(|folder| !folder.name.is_empty() && folder.name.trim() == folder.name),
        "{layout:?}"
    );
    assert!(
        layout
            .filed
            .iter()
            .all(|(profile, folder)| catalog.contains(profile) && ids.contains(folder)),
        "{layout:?}"
    );
    assert_eq!(pins.len(), layout.pinned.len(), "{layout:?}");
    assert!(
        pins.iter().all(|profile| catalog.contains(*profile)),
        "{layout:?}"
    );
}

proptest! {
    #[test]
    fn any_sequence_of_edits_keeps_the_rules_of_a_layout(
        catalog in any_catalog(),
        edits in prop::collection::vec(any_edit(), 0..40),
    ) {
        let mut layout = Layout::default();
        for edit in &edits {
            if let Ok(edited) = layout.apply(edit, &catalog) {
                layout = edited;
            }
            assert_rules(&layout, &catalog);
        }
    }

    #[test]
    fn reconciling_twice_gives_what_reconciling_once_gave(
        layout in any_layout(),
        catalog in any_catalog_in_any_folder(),
        read_whole in any_read_whole(),
    ) {
        let once = reconcile(&layout, &catalog, &read_whole);

        prop_assert_eq!(reconcile(&once, &catalog, &read_whole), once);
    }

    #[test]
    fn after_reconciling_every_filed_profile_names_a_folder(
        layout in any_layout(),
        catalog in any_catalog_in_any_folder(),
        read_whole in any_read_whole(),
    ) {
        let reconciled = reconcile(&layout, &catalog, &read_whole);

        prop_assert!(reconciled.filed.values().all(|folder| reconciled.folder(*folder).is_some()));
    }

    #[test]
    fn a_pin_under_a_folder_not_read_whole_always_survives_reconciling(
        layout in any_layout(),
        catalog in any_catalog_in_any_folder(),
        read_whole in any_read_whole(),
    ) {
        let reconciled = reconcile(&layout, &catalog, &read_whole);

        for pinned in layout.pinned.iter().filter(|pinned| !read_whole.contains(&pinned.data_dir)) {
            prop_assert!(reconciled.is_pinned(pinned), "{:?}", pinned);
        }
    }

    #[test]
    fn a_pin_under_a_folder_read_whole_survives_reconciling_exactly_when_the_catalog_holds_it(
        layout in any_layout(),
        catalog in any_catalog_in_any_folder(),
        read_whole in any_read_whole(),
    ) {
        let reconciled = reconcile(&layout, &catalog, &read_whole);

        for pinned in layout.pinned.iter().filter(|pinned| read_whole.contains(&pinned.data_dir)) {
            prop_assert_eq!(reconciled.is_pinned(pinned), catalog.contains(pinned), "{:?}", pinned);
        }
    }

    #[test]
    fn a_profile_filed_in_a_folder_under_a_data_folder_not_read_whole_always_survives_reconciling(
        layout in any_layout(),
        catalog in any_catalog_in_any_folder(),
        read_whole in any_read_whole(),
    ) {
        let reconciled = reconcile(&layout, &catalog, &read_whole);

        for (filed, folder) in layout
            .filed
            .iter()
            .filter(|(filed, folder)| !read_whole.contains(&filed.data_dir) && layout.folder(**folder).is_some())
        {
            prop_assert_eq!(reconciled.filed.get(filed), Some(folder));
        }
    }

    #[test]
    fn a_profile_filed_in_a_folder_under_a_data_folder_read_whole_survives_exactly_when_the_catalog_holds_it(
        layout in any_layout(),
        catalog in any_catalog_in_any_folder(),
        read_whole in any_read_whole(),
    ) {
        let reconciled = reconcile(&layout, &catalog, &read_whole);

        for (filed, folder) in layout
            .filed
            .iter()
            .filter(|(filed, folder)| read_whole.contains(&filed.data_dir) && layout.folder(**folder).is_some())
        {
            prop_assert_eq!(reconciled.filed.contains_key(filed), catalog.contains(filed), "{:?} in {:?}", filed, folder);
        }
    }
}
