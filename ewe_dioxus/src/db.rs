/// Opening (and, if necessary, rebuilding) the ReDB lexicon database.
use ewe_lib::progress::{LoggingProgress, Progress};
use ewe_lib::wordnet::{Lexicon, ReDBLexicon};
use std::ops::Deref;
#[cfg(feature = "edit")]
use std::ops::DerefMut;
use std::path::{Path, PathBuf};
use std::sync::RwLockReadGuard;
#[cfg(feature = "edit")]
use std::sync::RwLockWriteGuard;
use std::time::SystemTime;
use teanga::disk_corpus::RedbDb;
use teanga::{Corpus, DiskCorpus};
use thiserror::Error;

use crate::backend::senses::key_layer_name;
use crate::settings::EweSettings;

#[derive(Error, Debug)]
#[error("Lexicon not available")]
pub struct LexiconUnavailable;

/// A read guard that derefs straight to `ReDBLexicon`, hiding the `Option` that
/// `crate::LEXICON` wraps it in (so a lexicon that failed to open at startup can later be
/// hot-swapped in - see the doc comment on `crate::LEXICON`). Only ever constructed once the
/// `Option` has already been confirmed `Some`, so the `unwrap` here can't fail in practice.
pub struct LexiconGuard<'a>(RwLockReadGuard<'a, Option<ReDBLexicon>>);

impl<'a> Deref for LexiconGuard<'a> {
    type Target = ReDBLexicon;
    fn deref(&self) -> &ReDBLexicon {
        self.0.as_ref().unwrap()
    }
}

/// The write-lock counterpart of [`LexiconGuard`].
#[cfg(feature = "edit")]
pub struct LexiconGuardMut<'a>(RwLockWriteGuard<'a, Option<ReDBLexicon>>);

#[cfg(feature = "edit")]
impl<'a> Deref for LexiconGuardMut<'a> {
    type Target = ReDBLexicon;
    fn deref(&self) -> &ReDBLexicon {
        self.0.as_ref().unwrap()
    }
}

#[cfg(feature = "edit")]
impl<'a> DerefMut for LexiconGuardMut<'a> {
    fn deref_mut(&mut self) -> &mut ReDBLexicon {
        self.0.as_mut().unwrap()
    }
}

/// Takes a read lock on the shared lexicon, or an error if it failed to load at startup (and
/// hasn't since been configured via `backend::setup::configure_wordnet_source`).
pub fn read_lexicon() -> Result<LexiconGuard<'static>, LexiconUnavailable> {
    let guard = crate::LEXICON.get().read().unwrap();
    if guard.is_none() {
        return Err(LexiconUnavailable);
    }
    Ok(LexiconGuard(guard))
}

/// Takes a write lock on the shared lexicon, or an error if it failed to load at startup (and
/// hasn't since been configured via `backend::setup::configure_wordnet_source`).
#[cfg(feature = "edit")]
pub fn write_lexicon() -> Result<LexiconGuardMut<'static>, LexiconUnavailable> {
    let guard = crate::LEXICON.get().write().unwrap();
    if guard.is_none() {
        return Err(LexiconUnavailable);
    }
    Ok(LexiconGuardMut(guard))
}

/// Takes a read lock on the shared settings, reflecting the most recently configured project
/// (see `backend::setup::configure_wordnet_source`) rather than necessarily what was loaded at
/// startup.
pub fn read_settings() -> RwLockReadGuard<'static, EweSettings> {
    crate::SETTINGS.get().read().unwrap()
}

/// Takes a write lock on the shared settings.
#[cfg(feature = "edit")]
pub fn write_settings() -> RwLockWriteGuard<'static, EweSettings> {
    crate::SETTINGS.get().write().unwrap()
}

/// Takes a read lock on the shared corpus. `None` means no corpus is loaded (it's supplementary
/// - used only to show usage examples - so callers should treat that as "nothing to show", not
/// an error).
pub fn read_corpus() -> RwLockReadGuard<'static, Option<DiskCorpus<RedbDb>>> {
    crate::CORPUS.get().read().unwrap()
}

/// True if `settings` clearly has no Wordnet configured yet - no `wordnet_source` to build from,
/// and no `database` file to open either. This is the normal starting state for a freshly
/// launched, not-yet-configured desktop app (see `backend::setup`), not an unexpected failure -
/// callers use this to skip logging a scary "failed to open" error for what's actually routine.
pub fn is_unconfigured_lexicon(settings: &EweSettings) -> bool {
    settings.wordnet_source.is_none() && !Path::new(&settings.database).exists()
}

/// True if `settings` clearly has no corpus configured yet - see [`is_unconfigured_lexicon`],
/// which this mirrors (the corpus is separate from, and optional independently of, the lexicon).
pub fn is_unconfigured_corpus(settings: &EweSettings) -> bool {
    settings.corpus_source.is_none() && !Path::new(&settings.corpus_database).exists()
}

/// Open the lexicon database at `settings.database`, reporting rebuild progress to stderr via
/// [`LoggingProgress`]. See [`open_lexicon_with_progress`] for the general form (used by
/// `backend::setup::configure_wordnet_source` to report progress back to the client instead).
pub fn open_lexicon(settings: &EweSettings) -> Result<ReDBLexicon, Box<dyn std::error::Error>> {
    open_lexicon_with_progress(settings, &mut LoggingProgress::new())
}

/// Open the lexicon database at `settings.database`. If it doesn't exist yet, or (unless
/// `settings.disable_auto_reload` is set) any file in `settings.wordnet_source` has been
/// modified more recently than the database, the database is rebuilt from source first,
/// reporting progress through `progress` as it goes.
pub fn open_lexicon_with_progress<Pr: Progress>(
    settings: &EweSettings,
    progress: &mut Pr,
) -> Result<ReDBLexicon, Box<dyn std::error::Error>> {
    let cache_size_bytes = settings.lexicon_cache_mb * 1024 * 1024;
    let rebuild = |progress: &mut Pr, source: &str| -> Result<ReDBLexicon, Box<dyn std::error::Error>> {
        let lexicon = ReDBLexicon::create(&settings.database, cache_size_bytes)?;
        Ok(lexicon.load(source, progress)?)
    };
    if let Some(source) = &settings.wordnet_source {
        if is_stale(&settings.database, source, settings.disable_auto_reload)? {
            eprintln!(
                "Wordnet source at {} is newer than {}, rebuilding database",
                source, settings.database
            );
            return rebuild(progress, source);
        }
    }
    match open_existing(&settings.database, cache_size_bytes) {
        Ok(lexicon) => match (&settings.wordnet_source, lexicon.n_entries()) {
            (Some(source), Ok(0)) => {
                eprintln!("Database {} contains no entries, rebuilding from {}", settings.database, source);
                drop(lexicon);
                rebuild(progress, source)
            }
            _ => Ok(lexicon),
        },
        Err(e) if e.is_database_locked() => Err(format!(
            "The database {} is in use by another process (is another ewe server still running?). \
             Stop it and try again.",
            settings.database
        )
        .into()),
        Err(e) => match &settings.wordnet_source {
            Some(source) => {
                // Outdated schema or corrupted file: keep the old file as a backup (it may hold
                // unsaved edits) and rebuild from the YAML source.
                let backup = format!("{}.bak", settings.database);
                eprintln!(
                    "Could not use database {} ({}); moving it to {} and rebuilding from {}",
                    settings.database, e, backup, source
                );
                std::fs::rename(&settings.database, &backup)?;
                rebuild(progress, source)
            }
            None => Err(format!(
                "Could not use database {}: {}. No wordnet_source is configured to rebuild it from.",
                settings.database, e
            )
            .into()),
        },
    }
}

/// `ReDBLexicon::open`, waiting a few seconds if the database is locked: after a rebuild of the
/// dev server the previous process can still be shutting down while the new one starts.
fn open_existing(database: &str, cache_size_bytes: usize) -> ewe_lib::wordnet::Result<ReDBLexicon> {
    let mut attempts = 0;
    loop {
        match ReDBLexicon::open(database, cache_size_bytes) {
            Err(e) if e.is_database_locked() && attempts < 10 => {
                attempts += 1;
                eprintln!("Database {} is locked, retrying ({}/10)", database, attempts);
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            r => return r,
        }
    }
}

/// True if the database at `database` doesn't exist, or if `disable_auto_reload` is unset
/// and any file under `source` (including the sibling `deprecations.csv`) is newer than it.
fn is_stale(database: &str, source: &str, disable_auto_reload: bool) -> Result<bool, Box<dyn std::error::Error>> {
    let db_mtime = match Path::new(database).metadata().and_then(|m| m.modified()) {
        Ok(mtime) => mtime,
        Err(_) => return Ok(true),
    };
    if disable_auto_reload {
        return Ok(false);
    }
    Ok(latest_source_mtime(source)? > db_mtime)
}

/// The most recent modification time among the source YAML files (searched recursively,
/// since large sources like NameNet split files across subdirectories) and the
/// deprecations file.
fn latest_source_mtime(source: &str) -> Result<SystemTime, Box<dyn std::error::Error>> {
    Ok(ewe_lib::source_mtime::latest_source_mtime(source)?)
}

/// Open the corpus database at `settings.corpus_database`. If it doesn't exist yet,
/// or (unless `settings.disable_auto_reload` is set) `settings.corpus_source` (a Teanga YAML
/// file, or a directory of them - see [`corpus_source_files`]) has been modified more
/// recently than the database, the database is rebuilt from source first.
/// Either way, a search index on the configured key layer (see [`key_layer_name`]) is
/// guaranteed to exist by the time this returns, so sense lookups don't have to scan
/// every document.
///
/// Rebuild progress goes to stderr as a percentage via [`LoggingProgress`]. See
/// [`open_corpus_with_progress`] for the general form (used by `backend::setup` to report
/// progress back to the client instead).
pub fn open_corpus(settings: &EweSettings) -> Result<DiskCorpus<RedbDb>, Box<dyn std::error::Error>> {
    open_corpus_with_progress(settings, &mut LoggingProgress::named("Loading corpus"))
}

fn open_corpus_db(settings: &EweSettings) -> teanga::TeangaResult<DiskCorpus<RedbDb>> {
    DiskCorpus::<RedbDb>::new_with_cache_size(
        &settings.corpus_database,
        settings.corpus_cache_mb * 1024 * 1024,
    )
}

/// A `Read` that reports every byte it hands out to a [`Progress`], so loading a corpus file can
/// show how far through it we are even though teanga's YAML reader has no progress hook of its
/// own.
struct ProgressReader<'a, R, Pr: Progress> {
    inner: R,
    progress: &'a mut Pr,
}

impl<R: std::io::Read, Pr: Progress> std::io::Read for ProgressReader<'_, R, Pr> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.progress.inc(n as u64);
        Ok(n)
    }
}

/// [`open_corpus`], reporting progress through `progress` while the database is rebuilt from
/// its source. The unit is bytes of source read (a percentage, so it's put in percent mode); it
/// isn't called at all when the existing database is up to date and just gets opened.
pub fn open_corpus_with_progress<Pr: Progress>(
    settings: &EweSettings,
    progress: &mut Pr,
) -> Result<DiskCorpus<RedbDb>, Box<dyn std::error::Error>> {
    let mut corpus = if let Some(source) = &settings.corpus_source {
        let files = corpus_source_files(source)?;
        if is_corpus_stale(&settings.corpus_database, source, &files, settings.disable_auto_reload)? {
            eprintln!(
                "Corpus source at {} is newer than {}, rebuilding database",
                source, settings.corpus_database
            );
            if Path::new(&settings.corpus_database).exists() {
                std::fs::remove_file(&settings.corpus_database)?;
            }
            let mut corpus = open_corpus_db(settings)?;
            let mut total = 0;
            for path in &files {
                total += std::fs::metadata(path)?.len();
            }
            progress.set_percent_mode(true);
            progress.start(total);
            for path in &files {
                eprintln!("Loading corpus file {}", path.display());
                // Buffered, since teanga's YAML reader pulls the input a byte at a time.
                let file = std::io::BufReader::with_capacity(
                    64 * 1024,
                    ProgressReader { inner: std::fs::File::open(path)?, progress: &mut *progress },
                );
                teanga::read_yaml(file, &mut corpus)?;
            }
            corpus.commit()?;
            progress.finish();
            corpus
        } else {
            open_corpus_db(settings)?
        }
    } else {
        open_corpus_db(settings)?
    };

    // The index is persisted in the database file, so this is a no-op (just an
    // index-file lookup) on every startup after the first.
    let layer = key_layer_name(&settings.id_prefix);
    if !corpus.has_index(&layer) {
        eprintln!("Building search index on '{}' layer", layer);
        corpus.create_index(&layer)?;
        corpus.commit()?;
    }

    Ok(corpus)
}

/// The YAML files making up the corpus at `source`: either `source` itself, or every
/// `.yaml`/`.yml` file directly inside it (sorted, so documents load in a stable order) when
/// it's a directory. Teanga's YAML reader can't be handed a directory - reading one fails with
/// an error on every byte, which it silently skips, so it spins forever instead of failing.
fn corpus_source_files(source: &str) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let path = Path::new(source);
    if !path.is_dir() {
        return Ok(vec![path.to_path_buf()]);
    }
    let mut files = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let file = entry?.path();
        let is_yaml = matches!(file.extension().and_then(|e| e.to_str()), Some("yaml" | "yml"));
        if is_yaml && file.is_file() {
            files.push(file);
        }
    }
    if files.is_empty() {
        return Err(format!("Corpus source directory {} contains no .yaml files", source).into());
    }
    files.sort();
    Ok(files)
}

/// True if the database at `database` doesn't exist, or if `disable_auto_reload` is unset
/// and `source` or any of the corpus source `files` in it is newer than it.
fn is_corpus_stale(database: &str, source: &str, files: &[PathBuf], disable_auto_reload: bool) -> Result<bool, Box<dyn std::error::Error>> {
    let db_mtime = match Path::new(database).metadata().and_then(|m| m.modified()) {
        Ok(mtime) => mtime,
        Err(_) => return Ok(true),
    };
    if disable_auto_reload {
        return Ok(false);
    }
    // For a directory, its own mtime changes when a file is added, removed or renamed, which
    // the files' mtimes alone miss (e.g. a deleted file, or one copied with its mtime kept).
    if Path::new(source).metadata()?.modified()? > db_mtime {
        return Ok(true);
    }
    for file in files {
        if file.metadata()?.modified()? > db_mtime {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory under the system temp dir, unique per test run, cleaned up on drop.
    struct ScratchDir(PathBuf);

    impl ScratchDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "ewe-db-test-{name}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            ScratchDir(dir)
        }
    }

    impl Drop for ScratchDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const META: &str = "_meta:
    text:
        type: characters
    tokens:
        type: span
        base: text
    test_key:
        type: element
        base: tokens
        data: string
";

    #[test]
    fn test_corpus_source_directory() {
        let scratch = ScratchDir::new("corpus-dir");
        let source = scratch.0.join("corpus");
        std::fs::create_dir(&source).unwrap();
        std::fs::write(source.join("a.yaml"), format!("{META}ecWc:
    text: This is an example
    tokens: [[0, 4], [5, 7], [8, 10], [11, 18]]
    test_key: [[3, \"test-00001740-n\"]]
")).unwrap();
        std::fs::write(source.join("b.yml"), format!("{META}Kjco:
    text: This is a document.
    tokens: [[0, 4], [5, 7], [8, 9], [10, 18], [18, 19]]
    test_key: [[3, \"test-00001740-n\"]]
")).unwrap();
        std::fs::write(source.join("notes.txt"), "not a corpus file").unwrap();

        let source_str = source.to_string_lossy().to_string();
        let files = corpus_source_files(&source_str).unwrap();
        assert_eq!(files.len(), 2);

        let mut settings = EweSettings::default();
        settings.id_prefix = "test".to_string();
        settings.corpus_source = Some(source_str.clone());
        settings.corpus_database = scratch.0.join("corpus.db").to_string_lossy().to_string();
        let corpus = open_corpus(&settings).unwrap();
        let mut ids = corpus.get_order().to_vec();
        ids.sort();
        assert_eq!(ids, vec!["Kjco".to_string(), "ecWc".to_string()]);
        drop(corpus);

        assert!(!is_corpus_stale(&settings.corpus_database, &source_str, &files, false).unwrap());

        // Removing a file leaves every remaining file older than the database, but the
        // directory's own mtime still marks it stale.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::remove_file(source.join("b.yml")).unwrap();
        let files = corpus_source_files(&source_str).unwrap();
        assert!(is_corpus_stale(&settings.corpus_database, &source_str, &files, false).unwrap());
    }

    /// Records every `Progress` call, to check what a corpus rebuild reports.
    #[derive(Default)]
    struct Recorder {
        started_with: Vec<u64>,
        incremented: u64,
        finished: usize,
        percent_mode: bool,
    }

    impl Progress for Recorder {
        fn start(&mut self, total: u64) {
            self.started_with.push(total);
        }
        fn inc(&mut self, amount: u64) {
            self.incremented += amount;
        }
        fn finish(&mut self) {
            self.finished += 1;
        }
        fn set_percent_mode(&mut self, percent_mode: bool) {
            self.percent_mode = percent_mode;
        }
    }

    #[test]
    fn test_open_corpus_reports_progress_in_bytes_only_when_rebuilding() {
        let scratch = ScratchDir::new("corpus-progress");
        let source = scratch.0.join("corpus");
        std::fs::create_dir(&source).unwrap();
        std::fs::write(source.join("a.yaml"), format!("{META}ecWc:
    text: This is an example
    tokens: [[0, 4], [5, 7], [8, 10], [11, 18]]
    test_key: [[3, \"test-00001740-n\"]]
")).unwrap();
        std::fs::write(source.join("b.yaml"), format!("{META}Kjco:
    text: This is a document.
    tokens: [[0, 4], [5, 7], [8, 9], [10, 18], [18, 19]]
    test_key: [[3, \"test-00001740-n\"]]
")).unwrap();
        let total: u64 = ["a.yaml", "b.yaml"]
            .iter()
            .map(|f| std::fs::metadata(source.join(f)).unwrap().len())
            .sum();

        let mut settings = EweSettings::default();
        settings.id_prefix = "test".to_string();
        settings.corpus_source = Some(source.to_string_lossy().to_string());
        settings.corpus_database = scratch.0.join("corpus.db").to_string_lossy().to_string();

        // First open builds the database: bytes read add up to the size of the sources.
        let mut progress = Recorder::default();
        drop(open_corpus_with_progress(&settings, &mut progress).unwrap());
        assert_eq!(progress.started_with, vec![total]);
        assert_eq!(progress.incremented, total);
        assert_eq!(progress.finished, 1);
        assert!(progress.percent_mode);

        // Second open finds it up to date, so there is nothing to report.
        let mut progress = Recorder::default();
        drop(open_corpus_with_progress(&settings, &mut progress).unwrap());
        assert!(progress.started_with.is_empty());
        assert_eq!(progress.incremented, 0);
        assert_eq!(progress.finished, 0);
    }

    fn lexicon_settings(scratch: &ScratchDir, with_source: bool) -> EweSettings {
        let mut settings = EweSettings::default();
        settings.database = scratch.0.join("wn.db").to_string_lossy().to_string();
        if with_source {
            let source = scratch.0.join("yaml");
            std::fs::create_dir_all(&source).unwrap();
            std::fs::write(source.join("entries-a.yaml"), "{}\n").unwrap();
            settings.wordnet_source = Some(source.to_string_lossy().to_string());
        }
        settings
    }

    #[test]
    fn test_corrupt_database_is_backed_up_and_rebuilt() {
        let scratch = ScratchDir::new("lexicon-corrupt");
        let mut settings = lexicon_settings(&scratch, true);
        settings.disable_auto_reload = true;
        std::fs::write(&settings.database, vec![0xAB; 4096]).unwrap();
        let lexicon = open_lexicon_with_progress(&settings, &mut Recorder::default()).unwrap();
        assert_eq!(lexicon.n_entries().unwrap(), 0);
        drop(lexicon);
        assert!(Path::new(&format!("{}.bak", settings.database)).exists());
        // The rebuilt database opens normally
        drop(open_lexicon_with_progress(&settings, &mut Recorder::default()).unwrap());
    }

    #[test]
    fn test_corrupt_database_without_source_is_an_error() {
        let scratch = ScratchDir::new("lexicon-corrupt-nosrc");
        let settings = lexicon_settings(&scratch, false);
        std::fs::write(&settings.database, vec![0xAB; 4096]).unwrap();
        let err = open_lexicon_with_progress(&settings, &mut Recorder::default()).err().unwrap();
        assert!(err.to_string().contains("No wordnet_source"), "{err}");
        assert!(Path::new(&settings.database).exists());
    }

    #[test]
    fn test_locked_database_gives_clear_error() {
        let scratch = ScratchDir::new("lexicon-locked");
        let settings = lexicon_settings(&scratch, true);
        let _held = ReDBLexicon::create(&settings.database, 1024 * 1024).unwrap();
        let mut settings = settings;
        settings.disable_auto_reload = true;
        let err = open_lexicon_with_progress(&settings, &mut Recorder::default()).err().unwrap();
        assert!(err.to_string().contains("in use by another process"), "{err}");
    }

    #[test]
    fn test_corpus_source_directory_without_yaml() {
        let scratch = ScratchDir::new("corpus-empty");
        std::fs::write(scratch.0.join("notes.txt"), "not a corpus file").unwrap();
        assert!(corpus_source_files(&scratch.0.to_string_lossy()).is_err());
    }
}
