//! A project opened, built and packed in one call each; see docs/features/build-crate.md.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::build::{self, Outcome};
use crate::config::{self, Project};
use crate::pack::{self, Contents};

/// Why a project does not open, build or pack.
pub enum Error {
    /// No `assetc.toml` in the folder or any above it.
    NoProject,
    /// `assetc.toml` does not load.
    Config(config::Error),
    /// A target `assetc.toml` does not have, or one that does not resolve.
    Target(String),
    /// The build did not run (a bad setting, an unreadable input, …).
    Build(build::Error),
    /// The build ran and these sources failed; see [`Outcome::failures`].
    Failed(Box<Outcome>),
    /// The build succeeded, or did not start, and the pack was not written.
    Pack(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProject => write!(f, "no {} found (run assetc init)", config::FILE_NAME),
            Self::Config(e) => write!(f, "{e}"),
            Self::Target(e) | Self::Pack(e) => write!(f, "{e}"),
            Self::Build(e) => write!(f, "{e}"),
            Self::Failed(outcome) => {
                write!(f, "{}", outcome.summary())?;
                for failure in &outcome.failures {
                    write!(f, "\n{failure}")?;
                }
                Ok(())
            }
        }
    }
}

/// The message, as a build script whose `main` returns the error prints it this way.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for Error {}

/// A pack written by [`Project::pack`].
#[derive(Debug)]
pub struct Packed {
    /// The `.pak` file.
    pub file: PathBuf,
    pub contents: Contents,
    /// The build before it.
    pub outcome: Outcome,
}

impl Project {
    /// The project of the `assetc.toml` in `dir` or the nearest folder above it.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, Error> {
        let project = config::load(dir.as_ref()).map_err(Error::Config)?;
        if project.root.is_none() {
            return Err(Error::NoProject);
        }
        Ok(project)
    }

    /// The project with `[targets.<name>]` applied.
    pub fn with_target(mut self, name: &str) -> Result<Self, Error> {
        self.config = self.config.target(name).map_err(Error::Target)?;
        Ok(self)
    }

    /// Builds what changed since the last build, as `assetc build` does. Any source that fails
    /// is an error; [`build::run`] returns the outcome either way.
    pub fn build(&self) -> Result<Outcome, Error> {
        let (Some(input), Some(output)) = (self.input_dir(), self.output_dir()) else {
            return Err(Error::NoProject);
        };
        let outcome = build::run(&input, &output, &self.config).map_err(Error::Build)?;
        if outcome.failures.is_empty() {
            Ok(outcome)
        } else {
            Err(Error::Failed(Box::new(outcome)))
        }
    }

    /// Builds, then bundles the output into one `.pak` file, as `assetc pack` does.
    pub fn pack(&self) -> Result<Packed, Error> {
        let settings = pack::Settings::new(&self.config.pack).map_err(Error::Pack)?;
        let output = self.output_dir().ok_or(Error::NoProject)?;
        let outcome = self.build()?;
        let (file, contents) = pack::write(&output, &settings).map_err(Error::Pack)?;
        Ok(Packed {
            file,
            contents,
            outcome,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn project(dir: &Path, config: &str) -> Project {
        fs::write(dir.join(config::FILE_NAME), config).unwrap();
        fs::create_dir_all(dir.join("assets")).unwrap();
        let schema = dir.join("assets/items.aschema");
        fs::write(&schema, r#"{ "$dialect": "a/1", "types": {} }"#).unwrap();
        // The saved cache does not trust files as new as the build.
        let hour = std::time::Duration::from_secs(3600);
        let file = fs::File::options().write(true).open(schema).unwrap();
        file.set_modified(std::time::SystemTime::now() - hour)
            .unwrap();
        Project::open(dir).unwrap()
    }

    #[test]
    fn builds_and_packs_a_target() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(
            dir.path(),
            "input = \"assets\"\noutput = \"out\"\n[targets.web]\noutput = \"web\"\n",
        );
        let outcome = project.build().unwrap();
        assert_eq!(outcome.built.len(), 1);
        assert_eq!(project.build().unwrap().up_to_date, 1);

        let web = project.with_target("web").unwrap();
        let packed = web.pack().unwrap();
        assert_eq!(packed.file, dir.path().join("web/assetc.pak"));
        assert_eq!(packed.contents.entries.len(), 2);
        assert_eq!(packed.outcome.built.len(), 1);
        assert_eq!(pack::read(&packed.file).unwrap().entries.len(), 2);
    }

    #[test]
    fn a_failed_build_packs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), "input = \"assets\"\noutput = \"out\"\n");
        fs::write(dir.path().join("assets/bad.png"), "not a png").unwrap();
        let Err(e @ Error::Failed(_)) = project.pack() else {
            panic!("the build must fail");
        };
        assert!(e.to_string().contains("bad.png"), "{e}");
        assert!(!dir.path().join("out/assetc.pak").exists());
    }

    #[test]
    fn a_bad_pack_setting_fails_before_building() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(
            dir.path(),
            "input = \"assets\"\noutput = \"out\"\n[pack]\nalignment = 3\n",
        );
        assert!(matches!(project.pack(), Err(Error::Pack(_))));
        assert!(!dir.path().join("out").exists());
    }

    #[test]
    fn needs_a_project_and_a_known_target() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(Project::open(dir.path()), Err(Error::NoProject)));
        let project = project(dir.path(), "input = \"assets\"\noutput = \"out\"\n");
        assert!(matches!(project.with_target("nope"), Err(Error::Target(_))));
    }
}
