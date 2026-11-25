#[cfg(test)]
mod tests;

use redb::WriteTransaction;
use semver::Version;

pub const MIGRATIONS: &[Migration] = &[];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Major(u64),
    Minor(u64),
    Patch(u64),
}

impl Line {
    pub const fn of(version: &Version) -> Self {
        match (version.major, version.minor) {
            (0, 0) => Self::Patch(version.patch),
            (0, minor) => Self::Minor(minor),
            (major, _) => Self::Major(major),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Migration {
    from: Line,
    to: Line,
    run: fn(&WriteTransaction) -> Result<(), redb::Error>,
}

impl Migration {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the list of migrations is empty until a release breaks the database"
        )
    )]
    pub const fn new(
        from: Line,
        to: Line,
        run: fn(&WriteTransaction) -> Result<(), redb::Error>,
    ) -> Self {
        Self { from, to, run }
    }

    pub fn run(&self, transaction: &WriteTransaction) -> Result<(), redb::Error> {
        (self.run)(transaction)
    }
}

pub fn steps(migrations: &[Migration], from: Line, to: Line) -> Option<Vec<&Migration>> {
    let mut steps = Vec::new();
    let mut line = from;
    while line != to {
        if steps.len() == migrations.len() {
            return None;
        }
        let step = migrations.iter().find(|step| step.from == line)?;
        steps.push(step);
        line = step.to;
    }
    (!steps.is_empty()).then_some(steps)
}
