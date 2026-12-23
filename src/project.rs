//! The open project and its scanned directories, as Bevy resources.

use std::ops::{Deref, DerefMut};
use std::path::PathBuf;

use assetc_build::Project;
use assetc_build::tree::{Node, scan};
use bevy::prelude::Resource;

/// The project the window has open.
#[derive(Resource)]
pub struct OpenProject(pub Project);

impl Deref for OpenProject {
    type Target = Project;

    fn deref(&self) -> &Project {
        &self.0
    }
}

impl DerefMut for OpenProject {
    fn deref_mut(&mut self) -> &mut Project {
        &mut self.0
    }
}

/// The scanned state of one browsed directory.
#[derive(Debug)]
pub enum Listing {
    NoProject,
    Missing(PathBuf),
    Failed(String),
    Loaded(Vec<Node>),
}

impl Listing {
    fn scan(dir: Option<PathBuf>) -> Self {
        let Some(dir) = dir else {
            return Self::NoProject;
        };
        if !dir.exists() {
            return Self::Missing(dir);
        }
        match scan(&dir) {
            Ok(nodes) => Self::Loaded(nodes),
            Err(e) => Self::Failed(format!("{}: {e}", dir.display())),
        }
    }
}

/// Scanned input and output directories of the project.
#[derive(Debug, Resource)]
pub struct FileTrees {
    pub input: Listing,
    pub output: Listing,
}

impl FileTrees {
    pub fn scan(project: &Project) -> Self {
        Self {
            input: Listing::scan(project.input_dir()),
            output: Listing::scan(project.output_dir()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_reports_missing_dir() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope");
        assert!(matches!(Listing::scan(Some(missing)), Listing::Missing(_)));
        assert!(matches!(Listing::scan(None), Listing::NoProject));
    }
}
