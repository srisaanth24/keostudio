//! Undo and redo as project snapshots.
use keo_timeline::Project;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Step { label: String, before: Arc<Project>, after: Arc<Project>, key: String, at: Instant }
#[derive(Default)]
pub struct History { undo: Vec<Step>, redo: Vec<Step>, /// Grows with every change, including undo and redo.
    pub revision: u64 }
const LIMIT: usize = 300;
impl History {
    /// Record a change. Quick changes with the same key, such as dragging a slider, become one step.
    pub fn push(&mut self, label: &str, key: &str, before: Arc<Project>, after: Arc<Project>) {
        self.revision += 1;
        self.redo.clear();
        // One import is one step, however long it takes.
        if let Some(l) = self.undo.last_mut().filter(|l| !key.is_empty() && l.key == key && (key.starts_with("import:") || l.at.elapsed() < Duration::from_millis(900))) { if key.starts_with("import:") { l.label = label.into(); } l.after = after; l.at = Instant::now(); return; }
        self.undo.push(Step { label: label.into(), before, after, key: key.into(), at: Instant::now() });
        if self.undo.len() > LIMIT { self.undo.remove(0); }
    }
    pub fn undo(&mut self) -> Option<(String, Arc<Project>)> { let s = self.undo.pop()?; self.revision += 1; let r = (s.label.clone(), s.before.clone()); self.redo.push(s); Some(r) }
    pub fn redo(&mut self) -> Option<(String, Arc<Project>)> { let mut s = self.redo.pop()?; s.key.clear(); self.revision += 1; let r = (s.label.clone(), s.after.clone()); self.undo.push(s); Some(r) }
    pub fn labels(&self) -> (Vec<&str>, Vec<&str>) { (self.undo.iter().map(|s| s.label.as_str()).collect(), self.redo.iter().rev().map(|s| s.label.as_str()).collect()) }
    /// End the current run of merged changes.
    pub fn settle(&mut self) { if let Some(l) = self.undo.last_mut() { l.key.clear(); } }
    /// Background facts, such as a finished proxy, that belong in every snapshot.
    pub fn patch(&mut self, f: &dyn Fn(&mut Project)) { for s in self.undo.iter_mut().chain(&mut self.redo) { f(Arc::make_mut(&mut s.before)); f(Arc::make_mut(&mut s.after)); } }
}
