//! Compatibility for a fixed set of resource names in this game's original events.
//! Keep directory listings, event commands and all existing files authoritative.
use std::sync::Arc;
use wolf_host::{GameFiles, Refusal};
use wolf_parsers::ByteSource;

// Verified against the stock event lists by qa/picture_paths.py. Avoid generic
// basename matching: the same filenames also appear in other graphic sets.
pub const FALLBACKS: &[(&str, &str)] = &[
    // Map002 uses the same 5 x 3 sheet and initial cell as common event 242.
    ("Picture/explosion.png", "BattleEffect/explosion.png"),
    // Every working word_effect in CE 354 and all 480 working references
    // in the other lists combined read hword, including repeated slot 2200.
    ("Picture/word_effect30.png", "hword/word_effect30.png"),
    ("Picture/word_effect36.png", "hword/word_effect36.png"),
    ("Picture/word_effect55.png", "hword/word_effect55.png"),
    ("Picture/word_effect56.png", "hword/word_effect56.png"),
    ("Picture/word_effect57.png", "hword/word_effect57.png"),
    ("Picture/word_effect58.png", "hword/word_effect58.png"),
    ("Picture/word_effect59.png", "hword/word_effect59.png"),
    // CE 379 sets slot -9 to the b frame on entering mode 12. CE 380's
    // second branch for this mode elides its suffix. Groups 03..05 and 07
    // all use a,b,b,c,b at the same positions. Reuse the existing b frame.
    ("cg/event_14_06.jpg", "cg/event_14_06b.jpg"),
];

#[derive(Debug)]
struct Pictures(Arc<dyn GameFiles>);
pub fn with_picture_paths(files: Arc<dyn GameFiles>) -> Arc<dyn GameFiles> {
    Arc::new(Pictures(files))
}

impl GameFiles for Pictures {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.read(path).or_else(|| {
            let &(_, replacement) = FALLBACKS.iter().find(|(missing, _)| *missing == path)?;
            if self.0.is_pending(path) {
                return None;
            }
            self.0.read(replacement)
        })
    }
    fn list(&self, dir: &str) -> Vec<String> {
        self.0.list(dir)
    }
    fn basic_folder(&self) -> &str {
        self.0.basic_folder()
    }
    fn without_basic_folder(&self) -> Option<Arc<dyn GameFiles>> {
        self.0.without_basic_folder().map(with_picture_paths)
    }
    fn refusal(&self) -> Option<Refusal> {
        self.0.refusal()
    }
    fn is_pending(&self, path: &str) -> bool {
        self.0.is_pending(path)
    }
    fn open_source(&self, path: &str) -> Option<Arc<dyn ByteSource>> {
        self.0.open_source(path)
    }
    fn open_executable(&self, name: &str) -> Option<Arc<dyn ByteSource>> {
        self.0.open_executable(name)
    }
    fn has_protected_name(&self) -> Option<bool> {
        self.0.has_protected_name()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wolf_host::MemoryFiles;

    #[test]
    fn only_listed_misses_and_no_new_entries() {
        let mut files = MemoryFiles::new();
        for (i, &(_, target)) in FALLBACKS.iter().enumerate() {
            files.insert(target, vec![i as u8]);
        }
        files.insert("word/word_effect30.png", vec![99]);
        files.insert("hword/word_effect31.png", vec![99]);
        files.insert("Picture/paja_body.png", vec![99]);
        let data = with_picture_paths(Arc::new(files));
        for (i, &(path, _)) in FALLBACKS.iter().enumerate() {
            assert_eq!(data.read(path), Some(vec![i as u8]));
        }
        for path in [
            "Picture/word_effect31.png",
            "Picture/paja_body2.png",
            "Other/explosion.png",
            "cg/event_14_07.jpg",
        ] {
            assert!(data.read(path).is_none());
        }
        assert_eq!(data.list("Picture"), vec!["Picture/paja_body.png"]);
    }
    #[test]
    fn actual_files_win_and_unavailable_targets_stay_unavailable() {
        let mut files = MemoryFiles::new();
        let empty = with_picture_paths(Arc::new(MemoryFiles::new()));
        for &(path, target) in FALLBACKS {
            assert!(empty.read(path).is_none());
            files.insert(path, vec![1]);
            files.insert(target, vec![2]);
        }
        let data = with_picture_paths(Arc::new(files));
        for &(path, _) in FALLBACKS {
            assert_eq!(data.read(path), Some(vec![1]));
        }
    }
}
