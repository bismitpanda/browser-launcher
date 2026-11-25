#[cfg(test)]
mod tests;

use std::io;
use std::path::{Path, PathBuf};

use browser_launcher_core::DirectoryError;
use browser_launcher_core::catalog::CatalogError;
use browser_launcher_core::chromium::UserDataError;
use browser_launcher_core::firefox::{
    BrowserDirError, GroupDatabaseError, ProfileGroupsError, SkippedProfile,
};
use browser_launcher_core::installed::DataDirError;
use browser_launcher_core::session::RefreshFailure;
use browser_launcher_core::settings::UnreadableBrowser;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    Every,
    Some,
    One(SkippedProfile),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub browser: String,
    pub data_dir: PathBuf,
    pub reach: Reach,
    pub reason: String,
    pub help: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Missing,
    File,
    Denied,
    Unopenable,
    NoList,
    ListDenied,
    ListUnreadable,
    Damaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Found,
    Hand,
}

#[must_use]
pub fn unread(failure: &RefreshFailure) -> Unread {
    match failure {
        RefreshFailure::Catalog(CatalogError::Chromium {
            browser,
            data_dir,
            source,
        }) => whole(browser, data_dir, chromium_cause(source), By::Found),
        RefreshFailure::Catalog(CatalogError::Firefox {
            browser,
            data_dir,
            source,
        }) => whole(browser, data_dir, firefox_cause(source), By::Found),
        RefreshFailure::Catalog(CatalogError::ProfileGroup {
            browser,
            data_dir,
            source,
        }) => group(browser, data_dir, source),
        RefreshFailure::Catalog(CatalogError::Skipped {
            browser,
            data_dir,
            profile,
        }) => skipped(browser, data_dir, profile),
        RefreshFailure::AddedBrowser(UnreadableBrowser {
            name,
            data_dir,
            reason,
            ..
        }) => whole(name, data_dir, data_dir_cause(reason), By::Hand),
    }
}

impl Unread {
    #[must_use]
    pub fn line(&self) -> String {
        let reason = &self.reason;
        match &self.reach {
            Reach::Every => format!("the profiles of {}. {reason}", self.browser),
            Reach::Some => format!("some profiles of {}. {reason}", self.browser),
            Reach::One(profile) => format!(
                "One {} profile, “{}”, was skipped because its folder’s location is incomplete.",
                self.browser, profile.name
            ),
        }
    }
}

fn denied(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::PermissionDenied)
}

fn directory_cause(error: &DirectoryError) -> Cause {
    match error {
        DirectoryError::Missing { .. } => Cause::Missing,
        DirectoryError::NotADirectory { .. } => Cause::File,
        DirectoryError::Inaccessible { source, .. } if denied(source) => Cause::Denied,
        DirectoryError::Inaccessible { .. } => Cause::Unopenable,
    }
}

fn list_cause(error: &io::Error) -> Cause {
    if denied(error) {
        Cause::ListDenied
    } else {
        Cause::ListUnreadable
    }
}

fn chromium_cause(error: &UserDataError) -> Cause {
    match error {
        UserDataError::Directory(error) => directory_cause(error),
        UserDataError::NotChromiumDirectory { .. } => Cause::NoList,
        UserDataError::Unreadable { source, .. } => list_cause(source),
        UserDataError::Refused { .. } => Cause::Damaged,
    }
}

fn firefox_cause(error: &BrowserDirError) -> Cause {
    match error {
        BrowserDirError::Directory(error) => directory_cause(error),
        BrowserDirError::NotFirefoxDirectory { .. } => Cause::NoList,
        BrowserDirError::Unreadable { source, .. } => list_cause(source),
        BrowserDirError::Refused { .. } => Cause::Damaged,
    }
}

pub fn data_dir_cause(error: &DataDirError) -> Cause {
    match error {
        DataDirError::Directory(error) => directory_cause(error),
        DataDirError::NotABrowserFolder { .. } => Cause::NoList,
        DataDirError::Chromium(error) => chromium_cause(error),
        DataDirError::Firefox(error) => firefox_cause(error),
    }
}

fn whole(browser: &str, data_dir: &Path, cause: Cause, by: By) -> Unread {
    let folder = data_dir.display();
    let again = "then open the launcher again.";
    let (reason, help) = match (cause, by) {
        (Cause::Missing, By::Found) => (
            "Its data folder is missing.",
            format!(
                "There is no folder at {folder}. If it is on a drive that is not connected, \
                 connect it, {again}"
            ),
        ),
        (Cause::Missing, By::Hand) => (
            "Its data folder is missing.",
            format!(
                "There is no folder at {folder}. If it is on a drive that is not connected, \
                 connect it, {again} If the folder moved, remove {browser} in the settings and \
                 add it again."
            ),
        ),
        (Cause::File, By::Found) => (
            "Its data folder is a file.",
            format!(
                "{folder} is a file, not a folder. Move that file elsewhere and open {browser} \
                 once to make the folder again, {again}"
            ),
        ),
        (Cause::File, By::Hand) => (
            "Its data folder is a file.",
            format!(
                "{folder} is a file, not a folder. Remove {browser} in the settings and add it \
                 again with the folder it keeps its profiles in."
            ),
        ),
        (Cause::Denied, _) => (
            "The launcher may not read its folder.",
            format!(
                "The launcher is not allowed to read {folder}. Give your account read access to \
                 that folder, {again}"
            ),
        ),
        (Cause::Unopenable, _) => (
            "Its folder could not be opened.",
            format!(
                "{folder} could not be opened. If it is on a drive that is slow or not \
                 connected, check the drive, {again}"
            ),
        ),
        (Cause::NoList, By::Found) => (
            "It has no list of profiles yet.",
            format!(
                "{folder} holds no list of profiles. Open {browser} once; it makes the list, \
                 and the launcher reads it the next time it opens."
            ),
        ),
        (Cause::NoList, By::Hand) => (
            "Its data folder holds no list of profiles.",
            format!(
                "{folder} holds no list of profiles. If {browser} keeps its profiles in another \
                 folder, remove it in the settings and add it again with that folder."
            ),
        ),
        (Cause::ListDenied, _) => (
            "The launcher may not read its list of profiles.",
            format!(
                "The launcher is not allowed to read {browser}’s list of profiles in {folder}. \
                 Give your account read access to that folder and what it holds, {again}"
            ),
        ),
        (Cause::ListUnreadable, _) => (
            "Its list of profiles could not be read.",
            format!(
                "{browser}’s list of profiles in {folder} could not be read from the disk. \
                 Check the drive, {again}"
            ),
        ),
        (Cause::Damaged, _) => (
            "Its list of profiles is damaged.",
            format!(
                "{browser}’s list of profiles in {folder} is damaged. Open {browser} once; it \
                 rebuilds the list, and the launcher reads it the next time it opens."
            ),
        ),
    };
    Unread {
        browser: browser.to_owned(),
        data_dir: data_dir.to_path_buf(),
        reach: Reach::Every,
        reason: reason.to_owned(),
        help,
    }
}

fn group(browser: &str, data_dir: &Path, error: &ProfileGroupsError) -> Unread {
    let folder = data_dir.display();
    let unshown = format!("so some of {browser}’s profiles are not shown");
    let again = "then open the launcher again.";
    let (reason, help) = match error {
        ProfileGroupsError::Unlistable { source, .. }
        | ProfileGroupsError::Database(GroupDatabaseError::Uncopyable { source, .. })
            if denied(source) =>
        {
            (
                "The launcher may not read its profile groups.",
                format!(
                    "The launcher is not allowed to read {browser}’s profile groups in {folder}, \
                     {unshown}. Give your account read access to that folder and what it holds, \
                     {again}"
                ),
            )
        }
        ProfileGroupsError::Unlistable { .. } => (
            "Its profile groups could not be read.",
            format!(
                "{browser}’s profile groups in {folder} could not be read from the disk, \
                 {unshown}. Check the drive, {again}"
            ),
        ),
        ProfileGroupsError::Database(GroupDatabaseError::NoTemporaryFolder { .. }) => (
            "Its profile groups could not be read.",
            format!(
                "The launcher found no room to read {browser}’s profile groups in {folder}, \
                 {unshown}. Free some disk space, {again}"
            ),
        ),
        ProfileGroupsError::Database(GroupDatabaseError::Uncopyable { .. }) => (
            "One of its profile groups could not be read.",
            format!(
                "One of {browser}’s profile groups in {folder} could not be read, {unshown}. \
                 Check the drive and its free space, {again}"
            ),
        ),
        ProfileGroupsError::Database(
            GroupDatabaseError::Unreadable { .. } | GroupDatabaseError::NoProfileTable { .. },
        ) => (
            "One of its profile groups is damaged.",
            format!(
                "One of {browser}’s profile groups in {folder} is damaged, {unshown}. Open \
                 {browser} once, {again}"
            ),
        ),
    };
    Unread {
        browser: browser.to_owned(),
        data_dir: data_dir.to_path_buf(),
        reach: Reach::Some,
        reason: reason.to_owned(),
        help,
    }
}

fn skipped(browser: &str, data_dir: &Path, profile: &SkippedProfile) -> Unread {
    let SkippedProfile { name, written } = profile;
    Unread {
        browser: browser.to_owned(),
        data_dir: data_dir.to_path_buf(),
        reach: Reach::One(profile.clone()),
        reason: format!("Its profile “{name}” was skipped."),
        help: format!(
            "“{name}” is stored at {written}, which is not a full location, so {browser} cannot \
             open it either. If its folder still exists, add it again in {browser}’s profile \
             manager."
        ),
    }
}
