use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

use proptest::prelude::*;

use crate::catalog::{Profile, ProfileId};
use crate::fixture::{
    HOSTS, KESTREL, QUILLMERE, SELECTORS, any_edit, any_edit_of, any_folder_id, any_host, any_icon,
    any_name, any_selector, any_time, at, catalog, host, listed, profile, profile_in, read_whole,
    site,
};
use crate::layout::{
    DroppedName, Edit, Folder, FolderIcon, FolderId, HOSTS_REMEMBERED, Layout, LayoutError,
    LocalName, Naming, Site, Use, reconcile, without_browsers_names,
};
use crate::order::Order;

fn folder(id: u64, name: &str) -> Folder {
    Folder {
        id: FolderId(id),
        name: name.to_owned(),
        icon: FolderIcon::Wallet,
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
    Edit::CreateFolder {
        name: name.to_owned(),
        icon: FolderIcon::Wallet,
    }
}

fn launch(selector: &str, seconds: u64, link_host: Option<&str>, always: bool) -> Edit {
    Edit::RecordLaunch {
        profile: profile(selector),
        at: at(seconds, 250),
        host: link_host.map(host),
        always,
    }
}

fn rule(name: &str, selector: &str) -> Edit {
    Edit::SetRule(site(name, profile(selector)))
}

fn opened_hosts(layout: &Layout) -> Vec<&str> {
    layout
        .last_opened
        .iter()
        .map(|opened| opened.host.as_str())
        .collect()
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
fn a_folder_name_is_kept_up_to_the_longest_in_code_points_and_refused_past_it() {
    let created = |letters: usize| {
        let name = format!(" {} ", "é".repeat(letters));
        Layout::default()
            .apply(&create(&name), &catalog(&[]))
            .map(|layout| layout.folders.len())
    };

    assert_eq!(
        [created(63), created(64), created(65)],
        [Ok(1), Ok(1), Err(LayoutError::NameTooLong)]
    );
}

#[test]
fn creating_a_folder_with_the_name_of_another_in_another_case_is_refused_naming_the_other() {
    let layout = applied(&[create("Tidewater")]);

    assert_eq!(
        refusal(&layout, &create(" tIDEWATER ")),
        LayoutError::NameTaken {
            name: "Tidewater".to_owned()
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
fn renaming_a_folder_to_the_name_of_another_in_another_case_is_refused_naming_the_other() {
    let layout = applied(&[create("Tidewater"), create("Kiln")]);

    assert_eq!(
        refusal(&layout, &rename(2, "TIDEWATER")),
        LayoutError::NameTaken {
            name: "Tidewater".to_owned()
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
fn every_folder_icon_keeps_its_stored_code_and_its_name() {
    assert_eq!(
        FolderIcon::ALL.map(|icon| (icon.code(), icon.name())),
        [
            (0, "folder"),
            (1, "briefcase"),
            (2, "building"),
            (3, "house"),
            (4, "users"),
            (5, "user"),
            (6, "heart"),
            (7, "shopping-bag"),
            (8, "wallet"),
            (9, "landmark"),
            (10, "plane"),
            (11, "graduation-cap"),
            (12, "book"),
            (13, "flask"),
            (14, "code"),
            (15, "palette"),
            (16, "gamepad"),
            (17, "music"),
            (18, "camera"),
            (19, "film"),
            (20, "globe"),
            (21, "shield"),
            (22, "wrench"),
            (23, "leaf"),
            (24, "star"),
            (25, "flag"),
            (26, "coffee"),
            (27, "dumbbell"),
            (28, "car"),
            (29, "baby"),
        ]
    );
}

#[test]
fn every_stored_folder_icon_code_reads_back_as_its_icon() {
    for icon in FolderIcon::ALL {
        assert_eq!(FolderIcon::from_code(icon.code()), Some(icon));
    }
}

#[test]
fn a_folder_icon_code_past_the_set_reads_as_no_icon() {
    assert_eq!(
        (FolderIcon::from_code(30), FolderIcon::from_code(255)),
        (None, None)
    );
}

#[test]
fn a_created_folder_keeps_the_icon_it_was_given() {
    let layout = applied(&[Edit::CreateFolder {
        name: "Tidewater".to_owned(),
        icon: FolderIcon::Dumbbell,
    }]);

    assert_eq!(layout.folders[0].icon, FolderIcon::Dumbbell);
}

#[test]
fn changing_a_folders_icon_keeps_its_name_and_its_place() {
    let layout = applied(&[
        create("Tidewater"),
        create("Kiln"),
        Edit::SetFolderIcon {
            folder: FolderId(1),
            icon: FolderIcon::GraduationCap,
        },
    ]);

    assert_eq!(
        layout.folders,
        [
            Folder {
                icon: FolderIcon::GraduationCap,
                ..folder(1, "Tidewater")
            },
            folder(2, "Kiln"),
        ]
    );
}

#[test]
fn changing_the_icon_of_a_folder_that_does_not_exist_is_refused() {
    let layout = applied(&[create("Tidewater")]);

    assert_eq!(
        refusal(
            &layout,
            &Edit::SetFolderIcon {
                folder: FolderId(5),
                icon: FolderIcon::Car,
            }
        ),
        LayoutError::NoSuchFolder {
            folder: FolderId(5)
        }
    );
}

#[test]
fn a_deleted_folder_comes_back_in_its_place_with_its_name_icon_and_profiles_under_a_new_id() {
    let layout = applied(&[
        create("Tidewater"),
        create("Kiln"),
        create("Harbour"),
        file("p1", 2),
        file("p2", 1),
        file("p3", 2),
    ]);
    let (deleted, undo) = layout.deleting(FolderId(2)).unwrap();

    let restored = deleted
        .apply(&Edit::RestoreFolder(undo), &catalog(&["p1", "p2", "p3"]))
        .unwrap();

    assert_eq!(
        (restored.folders, restored.filed),
        (
            vec![
                folder(1, "Tidewater"),
                folder(4, "Kiln"),
                folder(3, "Harbour")
            ],
            BTreeMap::from([
                (profile("p1"), FolderId(4)),
                (profile("p2"), FolderId(1)),
                (profile("p3"), FolderId(4)),
            ])
        )
    );
}

#[test]
fn deleting_a_folder_through_its_undo_value_is_the_same_as_deleting_it_by_an_edit() {
    let layout = applied(&[create("Tidewater"), create("Kiln"), file("p1", 2)]);

    let (deleted, _) = layout.deleting(FolderId(2)).unwrap();

    assert_eq!(
        Ok(deleted),
        layout.apply(&Edit::DeleteFolder(FolderId(2)), &catalog(&["p1"]))
    );
}

#[test]
fn a_restored_folder_takes_back_only_the_profiles_still_in_the_catalog() {
    let layout = applied(&[create("Tidewater"), file("p1", 1), file("p2", 1)]);
    let (deleted, undo) = layout.deleting(FolderId(1)).unwrap();

    let restored = deleted
        .apply(&Edit::RestoreFolder(undo), &catalog(&["p2"]))
        .unwrap();

    assert_eq!(
        restored.filed,
        BTreeMap::from([(profile("p2"), FolderId(1))])
    );
}

#[test]
fn a_restored_folder_whose_place_is_past_the_end_comes_back_last() {
    let layout = applied(&[create("Tidewater"), create("Kiln"), create("Harbour")]);
    let (without_harbour, undo) = layout.deleting(FolderId(3)).unwrap();
    let alone = without_harbour
        .apply(&Edit::DeleteFolder(FolderId(1)), &BTreeSet::new())
        .unwrap();

    let restored = alone
        .apply(&Edit::RestoreFolder(undo), &BTreeSet::new())
        .unwrap();

    assert_eq!(restored.folders, [folder(2, "Kiln"), folder(3, "Harbour")]);
}

#[test]
fn restoring_a_folder_after_another_of_its_name_in_another_case_was_made_is_refused() {
    let layout = applied(&[create("Tidewater"), create("Kiln")]);
    let (deleted, undo) = layout.deleting(FolderId(2)).unwrap();
    let remade = deleted.apply(&create("KILN"), &BTreeSet::new()).unwrap();

    assert_eq!(
        refusal(&remade, &Edit::RestoreFolder(undo)),
        LayoutError::NameReturned {
            name: "Kiln".to_owned()
        }
    );
}

#[test]
fn a_set_rule_is_listed_after_the_rules_made_before() {
    let layout = applied(&[
        rule("mail.larchmere.example", "p2"),
        rule("docs.larchmere.example", "p1"),
    ]);

    assert_eq!(
        layout.rules,
        [
            site("mail.larchmere.example", profile("p2")),
            site("docs.larchmere.example", profile("p1")),
        ]
    );
}

#[test]
fn a_rule_for_a_host_that_has_one_replaces_it_and_is_listed_last() {
    let layout = applied(&[
        rule("mail.larchmere.example", "p2"),
        rule("docs.larchmere.example", "p1"),
        rule("mail.larchmere.example", "p3"),
    ]);

    assert_eq!(
        layout.rules,
        [
            site("docs.larchmere.example", profile("p1")),
            site("mail.larchmere.example", profile("p3")),
        ]
    );
}

#[test]
fn setting_the_rule_a_host_already_has_changes_nothing() {
    let layout = applied(&[
        rule("mail.larchmere.example", "p2"),
        rule("docs.larchmere.example", "p1"),
    ]);

    let set_again = layout
        .apply(
            &rule("mail.larchmere.example", "p2"),
            &catalog(&["p1", "p2"]),
        )
        .unwrap();

    assert_eq!(set_again, layout);
}

#[test]
fn a_rule_naming_a_profile_outside_the_catalog_is_refused() {
    assert_eq!(
        refusal(&Layout::default(), &rule("mail.larchmere.example", "p9")),
        LayoutError::NoSuchProfile {
            profile: profile("p9")
        }
    );
}

#[test]
fn removing_a_rule_keeps_the_others_in_order() {
    let layout = applied(&[
        rule("mail.larchmere.example", "p2"),
        rule("docs.larchmere.example", "p1"),
        rule("tide.birchgate.example", "p3"),
        Edit::RemoveRule(host("docs.larchmere.example")),
    ]);

    assert_eq!(
        layout.rules,
        [
            site("mail.larchmere.example", profile("p2")),
            site("tide.birchgate.example", profile("p3")),
        ]
    );
}

#[test]
fn removing_the_rule_of_a_host_with_none_changes_nothing() {
    let layout = applied(&[rule("mail.larchmere.example", "p2")]);

    let removed = layout
        .apply(
            &Edit::RemoveRule(host("docs.larchmere.example")),
            &BTreeSet::new(),
        )
        .unwrap();

    assert_eq!(removed, layout);
}

#[test]
fn a_removed_rule_comes_back_in_its_place_for_its_host_and_profile() {
    let layout = applied(&[
        rule("mail.larchmere.example", "p2"),
        rule("docs.larchmere.example", "p1"),
        rule("tide.birchgate.example", "p3"),
    ]);
    let (removed, gone) = layout
        .removing_rule(&host("docs.larchmere.example"))
        .unwrap();

    let restored = removed
        .apply(&Edit::RestoreRule(gone), &catalog(&["p1", "p2", "p3"]))
        .unwrap();

    assert_eq!(
        restored.rules,
        [
            site("mail.larchmere.example", profile("p2")),
            site("docs.larchmere.example", profile("p1")),
            site("tide.birchgate.example", profile("p3")),
        ]
    );
}

#[test]
fn a_removed_rule_does_not_come_back_over_a_rule_made_since_for_its_host() {
    let layout = applied(&[rule("mail.larchmere.example", "p2")]);
    let (removed, gone) = layout
        .removing_rule(&host("mail.larchmere.example"))
        .unwrap();
    let ruled_again = removed
        .apply(
            &rule("mail.larchmere.example", "p3"),
            &catalog(&["p1", "p2", "p3"]),
        )
        .unwrap();

    assert_eq!(
        refusal(&ruled_again, &Edit::RestoreRule(gone)),
        LayoutError::RuleReturned {
            host: host("mail.larchmere.example")
        }
    );
}

#[test]
fn a_removed_rule_whose_profile_left_the_catalog_does_not_come_back() {
    let layout = applied(&[rule("mail.larchmere.example", "p2")]);
    let (removed, gone) = layout
        .removing_rule(&host("mail.larchmere.example"))
        .unwrap();

    assert_eq!(
        removed
            .apply(&Edit::RestoreRule(gone), &catalog(&["p1"]))
            .unwrap_err(),
        LayoutError::NoSuchProfile {
            profile: profile("p2")
        }
    );
}

#[test]
fn removing_the_rule_of_a_host_with_none_gives_nothing_to_restore() {
    let layout = applied(&[rule("mail.larchmere.example", "p2")]);

    assert_eq!(
        layout
            .removing_rule(&host("docs.larchmere.example"))
            .unwrap_err(),
        LayoutError::NoSuchRule {
            host: host("docs.larchmere.example")
        }
    );
}

#[test]
fn the_rule_for_a_host_names_its_profile_and_a_host_without_one_has_none() {
    let layout = applied(&[
        rule("mail.larchmere.example", "p2"),
        rule("docs.larchmere.example", "p1"),
    ]);

    assert_eq!(
        (
            layout.rule_for(&host("docs.larchmere.example")),
            layout.rule_for(&host("larchmere.example"))
        ),
        (Some(&profile("p1")), None)
    );
}

#[test]
fn a_first_launch_records_one_use_at_its_time() {
    let layout = applied(&[launch("p2", 1_716_942_211, None, false)]);

    assert_eq!(
        layout.uses,
        BTreeMap::from([(
            profile("p2"),
            Use {
                last: at(1_716_942_211, 250),
                count: 1
            }
        )])
    );
}

#[test]
fn another_launch_adds_a_use_and_keeps_its_time() {
    let layout = applied(&[
        launch("p2", 1_716_942_211, None, false),
        launch("p1", 1_716_942_300, None, false),
        launch("p2", 1_716_942_500, None, false),
    ]);

    assert_eq!(
        layout.uses.get(&profile("p2")),
        Some(&Use {
            last: at(1_716_942_500, 250),
            count: 2
        })
    );
}

#[test]
fn a_use_count_at_its_highest_stays_there() {
    let layout = Layout {
        uses: BTreeMap::from([(
            profile("p2"),
            Use {
                last: at(1_600_000_000, 0),
                count: u64::MAX,
            },
        )]),
        ..Layout::default()
    };

    let launched = layout
        .apply(&launch("p2", 1_700_000_000, None, false), &catalog(&["p2"]))
        .unwrap();

    assert_eq!(launched.uses[&profile("p2")].count, u64::MAX);
}

#[test]
fn launching_a_profile_outside_the_catalog_is_refused() {
    assert_eq!(
        refusal(
            &Layout::default(),
            &launch("p9", 1_700_000_000, Some("mail.larchmere.example"), true)
        ),
        LayoutError::NoSuchProfile {
            profile: profile("p9")
        }
    );
}

#[test]
fn a_launch_without_a_link_remembers_no_host() {
    let layout = applied(&[launch("p2", 1_700_000_000, None, false)]);

    assert_eq!(layout.last_opened, []);
}

#[test]
fn a_launch_with_a_link_puts_its_host_and_profile_first() {
    let layout = applied(&[
        launch("p2", 1_700_000_000, Some("mail.larchmere.example"), false),
        launch("p1", 1_700_000_100, Some("docs.larchmere.example"), false),
    ]);

    assert_eq!(
        layout.last_opened,
        [
            site("docs.larchmere.example", profile("p1")),
            site("mail.larchmere.example", profile("p2")),
        ]
    );
}

#[test]
fn a_host_opened_again_moves_first_with_the_profile_it_opened_in() {
    let layout = applied(&[
        launch("p2", 1_700_000_000, Some("mail.larchmere.example"), false),
        launch("p1", 1_700_000_100, Some("docs.larchmere.example"), false),
        launch("p3", 1_700_000_200, Some("mail.larchmere.example"), false),
    ]);

    assert_eq!(
        layout.last_opened,
        [
            site("mail.larchmere.example", profile("p3")),
            site("docs.larchmere.example", profile("p1")),
        ]
    );
}

#[test]
fn the_last_profile_for_a_host_is_the_one_it_was_opened_in_and_an_unopened_host_has_none() {
    let layout = applied(&[
        launch("p2", 1_700_000_000, Some("mail.larchmere.example"), false),
        launch("p1", 1_700_000_100, Some("docs.larchmere.example"), false),
    ]);

    assert_eq!(
        (
            layout.last_opened_for(&host("mail.larchmere.example")),
            layout.last_opened_for(&host("tide.birchgate.example"))
        ),
        (Some(&profile("p2")), None)
    );
}

fn launched_on_hosts(count: usize) -> Layout {
    (0..count)
        .map(|index| {
            launch(
                "p1",
                1_700_000_000,
                Some(&format!("h{index}.larchmere.example")),
                false,
            )
        })
        .fold(Layout::default(), |layout, edit| {
            layout.apply(&edit, &catalog(&["p1"])).unwrap()
        })
}

#[test]
fn the_host_record_keeps_up_to_two_hundred_and_fifty_six_hosts() {
    let layout = launched_on_hosts(256);

    assert_eq!(
        (
            HOSTS_REMEMBERED,
            layout.last_opened.len(),
            opened_hosts(&layout).last().copied()
        ),
        (256, 256, Some("h0.larchmere.example"))
    );
}

#[test]
fn a_two_hundred_and_fifty_seventh_host_drops_the_least_recently_opened() {
    let layout = launched_on_hosts(257);

    assert_eq!(
        (
            layout.last_opened.len(),
            opened_hosts(&layout).first().copied(),
            opened_hosts(&layout).last().copied()
        ),
        (
            256,
            Some("h256.larchmere.example"),
            Some("h1.larchmere.example")
        )
    );
}

#[test]
fn a_host_opened_again_at_the_bound_is_kept_and_the_next_least_recent_is_dropped() {
    let opened_again = launched_on_hosts(256)
        .apply(
            &launch("p1", 1_700_000_500, Some("h0.larchmere.example"), false),
            &catalog(&["p1"]),
        )
        .unwrap();

    let layout = opened_again
        .apply(
            &launch("p1", 1_700_000_600, Some("h256.larchmere.example"), false),
            &catalog(&["p1"]),
        )
        .unwrap();

    assert_eq!(
        (
            layout.last_opened.len(),
            layout.last_opened_for(&host("h0.larchmere.example")),
            layout.last_opened_for(&host("h1.larchmere.example"))
        ),
        (256, Some(&profile("p1")), None)
    );
}

#[test]
fn a_launch_with_always_and_a_link_sets_the_rule_for_its_host() {
    let layout = applied(&[
        rule("mail.larchmere.example", "p1"),
        launch("p2", 1_700_000_000, Some("mail.larchmere.example"), true),
    ]);

    assert_eq!(
        layout.rules,
        [site("mail.larchmere.example", profile("p2"))]
    );
}

#[test]
fn a_launch_with_always_and_no_link_sets_no_rule() {
    let layout = applied(&[launch("p2", 1_700_000_000, None, true)]);

    assert_eq!(layout.rules, []);
}

#[test]
fn a_launch_with_a_link_and_without_always_sets_no_rule() {
    let layout = applied(&[launch(
        "p2",
        1_700_000_000,
        Some("mail.larchmere.example"),
        false,
    )]);

    assert_eq!(layout.rules, []);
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
fn reconciling_keeps_the_folders() {
    let layout = applied(&[create("Tidewater"), create("Kiln")]);

    let reconciled = reconcile(&layout, &BTreeSet::new(), &read_whole(&[QUILLMERE]));

    assert_eq!(
        reconciled.folders,
        [folder(1, "Tidewater"), folder(2, "Kiln")]
    );
}

#[test]
fn reconciling_drops_uses_rules_and_hosts_naming_profiles_outside_the_catalog() {
    let layout = applied(&[
        launch("p1", 1_700_000_000, Some("mail.larchmere.example"), true),
        launch("p2", 1_700_000_100, Some("docs.larchmere.example"), true),
    ]);

    let reconciled = reconcile(&layout, &catalog(&["p2"]), &read_whole(&[QUILLMERE]));

    assert_eq!(
        (
            reconciled.uses.keys().cloned().collect::<Vec<_>>(),
            reconciled.rules,
            reconciled.last_opened
        ),
        (
            vec![profile("p2")],
            vec![site("docs.larchmere.example", profile("p2"))],
            vec![site("docs.larchmere.example", profile("p2"))]
        )
    );
}

#[test]
fn reconciling_keeps_uses_rules_and_hosts_under_a_folder_that_was_not_read_whole() {
    let kestrel = profile_in(KESTREL, "Profile 2");
    let layout = Layout {
        uses: BTreeMap::from([(
            kestrel.clone(),
            Use {
                last: at(1_700_000_000, 0),
                count: 3,
            },
        )]),
        rules: vec![site("mail.larchmere.example", kestrel.clone())],
        last_opened: vec![site("docs.larchmere.example", kestrel)],
        ..Layout::default()
    };

    let reconciled = reconcile(&layout, &catalog(&["p1"]), &read_whole(&[QUILLMERE]));

    assert_eq!(reconciled, layout);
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

fn any_catalog() -> impl Strategy<Value = BTreeSet<ProfileId>> {
    prop::sample::subsequence(SELECTORS.as_slice(), 0..=SELECTORS.len())
        .prop_map(|selectors| catalog(&selectors))
}

fn any_catalog_in_any_folder() -> impl Strategy<Value = BTreeSet<ProfileId>> {
    prop::collection::btree_set(any_profile_in_any_folder(), 0..8)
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

fn any_site() -> impl Strategy<Value = Site> {
    (any_host(), any_profile_in_any_folder()).prop_map(|(host, profile)| Site { host, profile })
}

fn any_local_name() -> impl Strategy<Value = LocalName> {
    (any_profile_in_any_folder(), any_name())
        .prop_map(|(profile, name)| LocalName { profile, name })
}

fn any_layout() -> impl Strategy<Value = Layout> {
    (
        prop::collection::vec((any_folder_id(), any_name(), any_icon()), 0..4),
        prop::collection::btree_map(any_profile_in_any_folder(), any_folder_id(), 0..6),
        prop::collection::vec(any_profile_in_any_folder(), 0..7),
        prop::collection::btree_map(
            any_profile_in_any_folder(),
            (any_time(), 1_u64..9).prop_map(|(last, count)| Use { last, count }),
            0..6,
        ),
        prop::collection::vec(any_site(), 0..5),
        prop::collection::vec(any_site(), 0..5),
        prop::collection::vec(any_local_name(), 0..5),
    )
        .prop_map(
            |(folders, filed, pinned, uses, rules, last_opened, names)| Layout {
                folders: folders
                    .into_iter()
                    .map(|(id, name, icon)| Folder { id, name, icon })
                    .collect(),
                filed,
                pinned,
                uses,
                rules,
                last_opened,
                names,
            },
        )
}

fn keys(layout: &Layout) -> Vec<&ProfileId> {
    layout
        .pinned
        .iter()
        .chain(layout.filed.keys())
        .chain(layout.uses.keys())
        .chain(layout.rules.iter().map(|rule| &rule.profile))
        .chain(layout.last_opened.iter().map(|site| &site.profile))
        .collect()
}

fn unique_hosts(sites: &[Site]) -> bool {
    let hosts: HashSet<&str> = sites.iter().map(|site| site.host.as_str()).collect();
    hosts.len() == sites.len()
}

#[derive(Debug, Clone)]
enum Step {
    Edit(Edit),
    Refresh(BTreeSet<ProfileId>, BTreeSet<PathBuf>),
}

fn any_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => any_edit_of(|| any_profile_in_any_folder().boxed()).prop_map(Step::Edit),
        1 => (any_catalog_in_any_folder(), any_read_whole())
            .prop_map(|(catalog, read_whole)| Step::Refresh(catalog, read_whole)),
    ]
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
        keys(layout)
            .iter()
            .all(|profile| catalog.contains(*profile)),
        "{layout:?}"
    );
    assert!(unique_hosts(&layout.rules), "{layout:?}");
    assert!(unique_hosts(&layout.last_opened), "{layout:?}");
    assert!(layout.last_opened.len() <= HOSTS_REMEMBERED, "{layout:?}");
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
    fn two_deleted_folders_come_back_in_their_places_whichever_is_undone_first(
        count in 2_usize..7,
        first in 0_usize..7,
        second in 0_usize..7,
        oldest_first in any::<bool>(),
    ) {
        let (first, second) = (first % count, second % count);
        prop_assume!(first != second);
        let names: Vec<String> = (0..count).map(|index| format!("Shelf {index}")).collect();
        let layout = applied(&names.iter().map(|name| create(name)).collect::<Vec<_>>());
        let id_of = |layout: &Layout, name: &str| {
            layout.folders.iter().find(|folder| folder.name == name).unwrap().id
        };
        let (once, older) = layout.deleting(id_of(&layout, &names[first])).unwrap();
        let (twice, newer) = once
            .deleting_after(id_of(&once, &names[second]), older.order())
            .unwrap();
        let undos = if oldest_first { [older, newer] } else { [newer, older] };
        let restored = undos.into_iter().fold(twice, |layout, undo| {
            layout.apply(&Edit::RestoreFolder(undo), &BTreeSet::new()).unwrap()
        });
        let shown: Vec<&String> = restored.folders.iter().map(|folder| &folder.name).collect();
        prop_assert_eq!(shown, names.iter().collect::<Vec<_>>());
    }

    #[test]
    fn two_removed_rules_come_back_in_their_places_whichever_is_undone_first(
        first in 0_usize..4,
        second in 0_usize..4,
        oldest_first in any::<bool>(),
    ) {
        prop_assume!(first != second);
        let layout = applied(&[
            rule(HOSTS[0], "p1"),
            rule(HOSTS[1], "p2"),
            rule(HOSTS[2], "p3"),
            rule(HOSTS[3], "p1"),
        ]);
        let (once, older) = layout.removing_rule(&host(HOSTS[first])).unwrap();
        let (twice, newer) = once
            .removing_rule_after(&host(HOSTS[second]), older.order())
            .unwrap();
        let undos = if oldest_first { [older, newer] } else { [newer, older] };
        let restored = undos.into_iter().fold(twice, |layout, undo| {
            layout
                .apply(&Edit::RestoreRule(undo), &catalog(&["p1", "p2", "p3"]))
                .unwrap()
        });
        prop_assert_eq!(restored.rules, layout.rules);
    }

    #[test]
    fn removing_any_rule_and_restoring_it_gives_back_the_layout(
        edits in prop::collection::vec(any_edit(), 0..40),
        removed in any_host(),
    ) {
        let catalog = catalog(&SELECTORS);
        let layout = edits.iter().fold(Layout::default(), |layout, edit| {
            layout.apply(edit, &catalog).unwrap_or(layout)
        });
        if let Ok((without, gone)) = layout.removing_rule(&removed) {
            prop_assert_eq!(without.apply(&Edit::RestoreRule(gone), &catalog), Ok(layout));
        }
    }

    #[test]
    fn edits_between_refreshes_keep_every_key_in_the_catalog_or_under_a_folder_not_read_whole(
        steps in prop::collection::vec(any_step(), 0..40),
    ) {
        let mut layout = Layout::default();
        let mut catalog = BTreeSet::new();
        let mut read_whole = BTreeSet::new();
        for step in steps {
            match step {
                Step::Edit(edit) => {
                    if let Ok(edited) = reconcile(&layout, &catalog, &read_whole).apply(&edit, &catalog) {
                        layout = edited;
                    }
                }
                Step::Refresh(listed, read) => {
                    (catalog, read_whole) = (listed, read);
                    layout = reconcile(&layout, &catalog, &read_whole);
                }
            }
            for key in keys(&layout) {
                prop_assert!(
                    catalog.contains(key) || !read_whole.contains(&key.data_dir),
                    "{:?} in {:?}", key, layout
                );
            }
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn any_run_of_launches_keeps_the_host_record_within_its_bound_with_each_host_once(
        launches in prop::collection::vec((0_usize..400, any_selector(), any::<bool>()), 400..700),
    ) {
        let catalog = catalog(&SELECTORS);
        let mut layout = Layout::default();
        for (index, selector, always) in launches {
            layout = layout
                .apply(
                    &launch(selector, 1_700_000_000, Some(&format!("h{index}.larchmere.example")), always),
                    &catalog,
                )
                .unwrap();
            prop_assert!(layout.last_opened.len() <= HOSTS_REMEMBERED);
            prop_assert!(unique_hosts(&layout.last_opened));
            prop_assert!(unique_hosts(&layout.rules));
        }
    }

    #[test]
    fn a_use_rule_or_host_under_a_folder_not_read_whole_always_survives_reconciling(
        layout in any_layout(),
        catalog in any_catalog_in_any_folder(),
        read_whole in any_read_whole(),
    ) {
        let reconciled = reconcile(&layout, &catalog, &read_whole);

        let unread = |profile: &ProfileId| !read_whole.contains(&profile.data_dir);
        for (profile, used) in layout.uses.iter().filter(|(profile, _)| unread(profile)) {
            prop_assert_eq!(reconciled.uses.get(profile), Some(used));
        }
        for site in layout.rules.iter().filter(|site| unread(&site.profile)) {
            prop_assert!(reconciled.rules.contains(site), "{:?}", site);
        }
        for site in layout.last_opened.iter().filter(|site| unread(&site.profile)) {
            prop_assert!(reconciled.last_opened.contains(site), "{:?}", site);
        }
        for named in layout.names.iter().filter(|named| unread(&named.profile)) {
            prop_assert!(reconciled.names.contains(named), "{:?}", named);
        }
    }

    #[test]
    fn a_use_rule_or_host_under_a_folder_read_whole_survives_reconciling_exactly_when_the_catalog_holds_it(
        layout in any_layout(),
        catalog in any_catalog_in_any_folder(),
        read_whole in any_read_whole(),
    ) {
        let reconciled = reconcile(&layout, &catalog, &read_whole);

        let read = |profile: &ProfileId| read_whole.contains(&profile.data_dir);
        for profile in layout.uses.keys().filter(|profile| read(profile)) {
            prop_assert_eq!(reconciled.uses.contains_key(profile), catalog.contains(profile));
        }
        for site in layout.rules.iter().filter(|site| read(&site.profile)) {
            prop_assert_eq!(reconciled.rules.contains(site), catalog.contains(&site.profile));
        }
        for site in layout.last_opened.iter().filter(|site| read(&site.profile)) {
            prop_assert_eq!(reconciled.last_opened.contains(site), catalog.contains(&site.profile));
        }
        for named in layout.names.iter().filter(|named| read(&named.profile)) {
            prop_assert_eq!(reconciled.names.contains(named), catalog.contains(&named.profile));
        }
    }
}

fn own(selector: &str, name: &str) -> Profile {
    listed(selector, name)
}

fn named(selector: &str, name: &str) -> LocalName {
    LocalName {
        profile: profile(selector),
        name: name.to_owned(),
    }
}

fn naming(layout: &Layout, profile: &Profile, typed: &str) -> (Layout, Naming) {
    layout
        .naming(
            profile,
            typed,
            &catalog(&["p1", "p2", "p3"]),
            &Order::default(),
        )
        .unwrap()
}

fn with_names(names: &[(&str, &str)]) -> Layout {
    Layout {
        names: names
            .iter()
            .map(|(selector, name)| named(selector, name))
            .collect(),
        ..Layout::default()
    }
}

fn dropped_by(layout: &Layout, profile: &Profile) -> (Layout, DroppedName) {
    match naming(layout, profile, "") {
        (layout, Naming::Cleared(dropped)) => (layout, dropped),
        (_, other) => panic!("the name was not dropped: {other:?}"),
    }
}

#[test]
fn a_typed_name_becomes_the_profiles_name_of_its_own() {
    let (layout, outcome) = naming(&Layout::default(), &own("p1", "Saltmarsh"), "Day job");

    assert_eq!(
        (layout.names, outcome),
        (vec![named("p1", "Day job")], Naming::Named)
    );
}

#[test]
fn a_typed_name_is_kept_without_the_spaces_around_it() {
    let (layout, _) = naming(&Layout::default(), &own("p1", "Saltmarsh"), "  Day job \t");

    assert_eq!(layout.local_name(&profile("p1")), Some("Day job"));
}

#[test]
fn a_profile_named_later_is_listed_after_those_named_before_it() {
    let (layout, _) = naming(
        &with_names(&[("p2", "Heron")]),
        &own("p1", "Saltmarsh"),
        "Day job",
    );

    assert_eq!(layout.names, [named("p2", "Heron"), named("p1", "Day job")]);
}

#[test]
fn renaming_a_profile_that_has_a_name_of_its_own_keeps_its_place_in_the_list() {
    let (layout, outcome) = naming(
        &with_names(&[("p1", "Day job"), ("p2", "Heron")]),
        &own("p1", "Saltmarsh"),
        "Night shift",
    );

    assert_eq!(
        (layout.names, outcome),
        (
            vec![named("p1", "Night shift"), named("p2", "Heron")],
            Naming::Named
        )
    );
}

#[test]
fn the_browsers_own_name_typed_on_a_profile_with_no_name_of_its_own_changes_nothing() {
    let (layout, outcome) = naming(&Layout::default(), &own("p1", "Saltmarsh"), " Saltmarsh ");

    assert_eq!((layout, outcome), (Layout::default(), Naming::Unchanged));
}

#[test]
fn the_browsers_own_name_typed_drops_the_name_the_profile_had() {
    let before = with_names(&[("p2", "Heron"), ("p1", "Day job")]);

    let (layout, outcome) = naming(&before, &own("p1", "Saltmarsh"), "Saltmarsh");

    let Naming::MatchesBrowser(dropped) = outcome else {
        panic!("the name was not dropped: {outcome:?}");
    };
    assert_eq!(
        (layout.names, dropped.local()),
        (vec![named("p2", "Heron")], &named("p1", "Day job"))
    );
}

#[test]
fn the_browsers_own_name_in_other_letter_cases_is_a_name_of_its_own() {
    let (layout, _) = naming(&Layout::default(), &own("p1", "Saltmarsh"), "SALTMARSH");

    assert_eq!(layout.names, [named("p1", "SALTMARSH")]);
}

#[test]
fn the_name_a_profile_already_has_changes_nothing() {
    let before = with_names(&[("p1", "Day job")]);

    let (layout, outcome) = naming(&before, &own("p1", "Saltmarsh"), "Day job ");

    assert_eq!((layout, outcome), (before, Naming::Unchanged));
}

#[test]
fn an_empty_name_drops_the_name_the_profile_had_and_gives_it_back_to_restore() {
    let before = with_names(&[("p1", "Day job"), ("p2", "Heron")]);

    let (layout, outcome) = naming(&before, &own("p1", "Saltmarsh"), "  ");

    let Naming::Cleared(dropped) = outcome else {
        panic!("the name was not dropped: {outcome:?}");
    };
    assert_eq!(
        (layout.names, dropped.local()),
        (vec![named("p2", "Heron")], &named("p1", "Day job"))
    );
}

#[test]
fn an_empty_name_on_a_profile_with_no_name_of_its_own_changes_nothing() {
    let before = with_names(&[("p2", "Heron")]);

    let (layout, outcome) = naming(&before, &own("p1", "Saltmarsh"), "");

    assert_eq!((layout, outcome), (before, Naming::Unchanged));
}

#[test]
fn a_name_of_sixty_four_letters_with_marks_is_kept_and_one_of_sixty_five_is_refused() {
    let longest = "é".repeat(64);
    let catalog = catalog(&["p1"]);
    let profile = own("p1", "Saltmarsh");
    let keeping = Layout::default().naming(&profile, &longest, &catalog, &Order::default());
    let refusing = Layout::default().naming(
        &profile,
        &format!("{longest}e"),
        &catalog,
        &Order::default(),
    );

    assert_eq!(
        (
            keeping.map(|(layout, _)| layout.names),
            refusing.map(|(layout, _)| layout.names)
        ),
        (
            Ok(vec![named("p1", &longest)]),
            Err(LayoutError::LocalNameTooLong)
        )
    );
}

#[test]
fn naming_a_profile_the_catalog_does_not_hold_is_refused() {
    let refused = Layout::default().naming(
        &own("p4", "Saltmarsh"),
        "Day job",
        &catalog(&["p1"]),
        &Order::default(),
    );

    assert_eq!(
        refused,
        Err(LayoutError::NoSuchProfile {
            profile: profile("p4")
        })
    );
}

#[test]
fn restoring_a_dropped_name_puts_it_back_in_its_place() {
    let before = with_names(&[("p1", "Day job"), ("p2", "Heron"), ("p3", "Okafors")]);
    let (layout, dropped) = dropped_by(&before, &own("p2", "Kiln"));

    let restored = layout
        .apply(&Edit::RestoreName(dropped), &catalog(&["p1", "p2", "p3"]))
        .unwrap();

    assert_eq!(restored, before);
}

#[test]
fn two_dropped_names_restored_in_either_order_return_to_their_places() {
    let before = with_names(&[("p1", "Day job"), ("p2", "Heron"), ("p3", "Okafors")]);
    let catalog = catalog(&["p1", "p2", "p3"]);
    let (once, first) = dropped_by(&before, &own("p1", "Saltmarsh"));
    let (twice, second) = once
        .naming(&own("p3", "Kiln"), "", &catalog, first.order())
        .map(|(layout, outcome)| match outcome {
            Naming::Cleared(dropped) => (layout, dropped),
            other => panic!("the name was not dropped: {other:?}"),
        })
        .unwrap();
    let restore = |layout: &Layout, dropped: &DroppedName| {
        layout
            .apply(&Edit::RestoreName(dropped.clone()), &catalog)
            .unwrap()
    };

    assert_eq!(
        [
            restore(&restore(&twice, &first), &second).names,
            restore(&restore(&twice, &second), &first).names
        ],
        [before.names.clone(), before.names]
    );
}

#[test]
fn restoring_a_name_is_refused_while_the_profile_has_another_name_of_its_own() {
    let (layout, dropped) = dropped_by(&with_names(&[("p1", "Day job")]), &own("p1", "Saltmarsh"));
    let (renamed, _) = naming(&layout, &own("p1", "Saltmarsh"), "Night shift");

    assert_eq!(
        refusal(&renamed, &Edit::RestoreName(dropped)),
        LayoutError::RenamedSince {
            name: "Night shift".to_owned()
        }
    );
}

#[test]
fn restoring_a_name_is_refused_once_its_profile_left_the_catalog() {
    let (layout, dropped) = dropped_by(&with_names(&[("p1", "Day job")]), &own("p1", "Saltmarsh"));

    assert_eq!(
        layout.apply(&Edit::RestoreName(dropped), &catalog(&["p2"])),
        Err(LayoutError::NoSuchProfile {
            profile: profile("p1")
        })
    );
}

#[test]
fn reconciling_drops_a_name_whose_profile_left_a_folder_read_whole() {
    let layout = with_names(&[("p1", "Day job"), ("p2", "Heron")]);

    let reconciled = reconcile(&layout, &catalog(&["p2"]), &read_whole(&[QUILLMERE]));

    assert_eq!(reconciled.names, [named("p2", "Heron")]);
}

#[test]
fn reconciling_keeps_a_name_under_a_folder_that_was_not_read_whole() {
    let layout = Layout {
        names: vec![LocalName {
            profile: profile_in(KESTREL, "Profile 2"),
            name: "Day job".to_owned(),
        }],
        ..Layout::default()
    };

    let reconciled = reconcile(&layout, &catalog(&["p1"]), &read_whole(&[QUILLMERE]));

    assert_eq!(reconciled, layout);
}

#[test]
fn a_name_the_browser_has_come_to_give_the_profile_itself_is_no_longer_kept() {
    let layout = with_names(&[("p1", "Day job"), ("p2", "Heron"), ("p3", "Okafors")]);

    let kept = without_browsers_names(
        &layout,
        &[
            own("p1", " Day job "),
            own("p2", "Kiln"),
            own("p3", "okafors"),
        ],
    );

    assert_eq!(kept.names, [named("p2", "Heron"), named("p3", "Okafors")]);
}

#[test]
fn a_name_of_a_profile_not_shown_is_kept_whatever_it_is() {
    let layout = with_names(&[("p1", "Day job")]);

    assert_eq!(
        without_browsers_names(&layout, &[own("p2", "Day job")]),
        layout
    );
}

fn name_edit(selector: &str, name: &str, browsers_name: &str) -> Edit {
    Edit::Name {
        profile: profile(selector),
        name: name.to_owned(),
        browsers_name: browsers_name.to_owned(),
    }
}

#[test]
fn a_name_edit_gives_the_profile_the_typed_name_without_the_spaces_around_it() {
    let layout = applied(&[name_edit("p2", "  Night shift ", "Saltmarsh")]);

    assert_eq!(layout.names, [named("p2", "Night shift")]);
}

#[test]
fn a_name_edit_naming_the_browsers_own_name_drops_the_name_of_its_own() {
    let before = with_names(&[("p2", "Day job"), ("p3", "Heron")]);

    let layout = before
        .apply(
            &name_edit("p2", "Saltmarsh", "Saltmarsh"),
            &catalog(&["p1", "p2", "p3"]),
        )
        .unwrap();

    assert_eq!(layout.names, [named("p3", "Heron")]);
}

#[test]
fn a_blank_name_edit_drops_the_name_of_its_own() {
    let before = with_names(&[("p2", "Day job")]);

    let layout = before
        .apply(&name_edit("p2", " ", "Saltmarsh"), &catalog(&["p2"]))
        .unwrap();

    assert_eq!(layout.names, []);
}

#[test]
fn a_name_edit_for_a_profile_the_catalog_does_not_hold_is_refused() {
    assert_eq!(
        refusal(
            &Layout::default(),
            &name_edit("p8", "Night shift", "Saltmarsh")
        ),
        LayoutError::NoSuchProfile {
            profile: profile("p8")
        }
    );
}
