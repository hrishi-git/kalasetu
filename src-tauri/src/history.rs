//! Read-only interface for the timeline and team activity views.
use crate::repo::{self, FileVersion, Result, Revision};
use std::path::Path;
pub trait History {
    fn versions(&self, path: &str) -> Result<Vec<FileVersion>>;
    fn team(&self) -> Result<Vec<Revision>>;
    fn preview(&self, path: &str, id: &str, to: &Path, small: bool) -> Result<()>;
}
pub struct GitHistory<'a>(pub &'a Path);
impl History for GitHistory<'_> {
    fn versions(&self, path: &str) -> Result<Vec<FileVersion>> {
        repo::file_versions(self.0, path)
    }
    fn team(&self) -> Result<Vec<Revision>> {
        repo::team_versions(self.0)
    }
    fn preview(&self, path: &str, id: &str, to: &Path, small: bool) -> Result<()> {
        let source = repo::version_path(self.0, path, id)?;
        repo::assets::preview_version(self.0, id, &source, to, small)
    }
}
