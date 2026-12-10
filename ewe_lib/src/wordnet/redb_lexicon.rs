#![allow(unused_variables)]
use ouroboros::self_referencing;
use redb::{
    Database, TableDefinition, TableError, ReadableTable, ReadOnlyTable, Range,
    ReadTransaction, ReadableTableMetadata,
};
use crate::wordnet::*;
use crate::wordnet::transaction_manager::TransactionManager;
use std::sync::{Arc, Mutex};
use crate::wordnet::entry::BTEntries;
use crate::wordnet::synset::BTSynsets;
use std::collections::HashMap;
use std::collections::BTreeMap;
use crate::rels::{SenseRelType, SynsetRelType};
use std::borrow::Cow;
use std::path::Path;
use speedy::{Readable, Writable};
use std::result;

const INITIAL_CHARS : [char;27] = ['0', 'a','b', 'c','d','e','f','g','h','i','j','k','l','m','n','o','p','q','r','s','t','u','v','w','x','y','z'];
/// (initial character, lemma) -> BTreeMap<PosKey, Entry>
const ENTRIES_TABLE: TableDefinition<(char, String), Vec<u8>> = TableDefinition::new("entries");
const LOWERCASE_ENTRIES_TABLE: TableDefinition<String, Vec<String>> = TableDefinition::new("lowercase_entries");
/// (lexname, synset_id) -> Synset
const SYNSETS_TABLE: TableDefinition<(String, String), Vec<u8>> = TableDefinition::new("synsets");
/// (synset_id) -> lexfile
const SYNSET_ID_TO_LEXFILE: TableDefinition<String, String> = TableDefinition::new("synset_id_to_lexfile");
/// (sense_id) -> Vec<(SenseRelType, SenseId)>
const SENSE_LINKS: TableDefinition<String, Vec<u8>> = TableDefinition::new("sense_links");
/// (synset_id) -> Vec<(SynsetRelType, SynsetId)>
const LINKS_TO: TableDefinition<String, Vec<u8>> = TableDefinition::new("links_to");
/// (sense_id) -> (lemma, pos)
const SENSE_ID_TO_LEMMA_POS: TableDefinition<String, (String, String)> = TableDefinition::new("sense_id_to_lemma_pos");
/// DEPRECATION_KEY -> Vec<DeprecationRecord>
const DEPRECATIONS: TableDefinition<&'static str, Vec<u8>> = TableDefinition::new("deprecations");
const DEPRECATION_KEY:&'static str = "deprecations";
/// FRAMES_KEY -> Vec<(frame key, human-readable description)>, loaded from `frames.yaml`
const FRAMES: TableDefinition<&'static str, Vec<u8>> = TableDefinition::new("frames");
const FRAMES_KEY:&'static str = "frames";
/// (id, auto-incrementing) -> a YAML-serialized `automaton::ChangeLogEntry`. An append-only log
/// of every batch of actions ever applied - values are stored as plain `String` (unlike the
/// speedy-encoded tables above) since this table has no dependency on `automaton::Action`, it
/// just stores whatever blob `Lexicon::changelog_append`'s caller already serialized.
const CHANGE_LOG: TableDefinition<u64, String> = TableDefinition::new("change_log");
/// SAVE_STATE_KEY -> the change log id as of the last successful save-to-YAML.
const SAVE_STATE: TableDefinition<&'static str, u64> = TableDefinition::new("save_state");
const LAST_SAVED_CHANGELOG_ID_KEY: &'static str = "last_saved_changelog_id";
/// (ili) -> synset_id. Maintained incrementally wherever a synset is written,
/// so `ili_by_prefix` can do a direct sorted-range scan instead of building
/// an in-memory index by scanning (and fully deserializing) every synset.
const ILI_TO_SYNSET_ID: TableDefinition<String, String> = TableDefinition::new("ili_to_synset_id");
/// SCHEMA_VERSION_KEY -> the `SCHEMA_VERSION` the database was created with.
const SCHEMA: TableDefinition<&'static str, u32> = TableDefinition::new("schema");
const SCHEMA_VERSION_KEY: &'static str = "version";
/// The on-disk layout version. The speedy encoding of `Entry`/`Sense`/`Synset`/... has no
/// notion of optional or added fields, so a database written before a change to any
/// speedy-encoded struct can't be decoded after it: **bump this whenever such a struct
/// changes**, so `open` reports a clear "rebuild" error rather than garbled data.
///
/// History: 0 = unversioned (anything before this table existed); 1 = confidence scores (#48);
/// 2 = `Synset::ili_definition` (#33); 3 = script-aware entry sections (#34), which changes
/// which section a lemma is filed under; 4 = `Entry::reconstructed`, `Member::reconstructed` (#54);
/// 5 = `Sense::collocation`, `Example::offsets` (#118).
pub const SCHEMA_VERSION: u32 = 5;

/// The entry of a lemma (one per part of speech), from the read cache if it is on
fn load_entry(manager : &mut TransactionManager, key : char, lemma : &str)
    -> Result<std::sync::Arc<Vec<(PosKey, Entry)>>> {
    if let Some(cached) = manager.cached_entry(key, lemma) {
        return Ok(cached);
    }
    let txn = manager.begin_read()?;
    let table = txn.open_table(ENTRIES_TABLE)?;
    let found = match table.get((key, lemma.to_string()))? {
        Some(entry_str) => deserialize_entry(entry_str.value())?.into_iter().collect::<Vec<_>>(),
        None => Vec::new(),
    };
    drop(table);
    drop(txn);
    let found = std::sync::Arc::new(found);
    manager.cache_entry(key, lemma, &found);
    Ok(found)
}

pub struct ReDBLexicon {
    txn_manager: Arc<Mutex<TransactionManager>>,
    entries: HashMap<char, ReDBEntries>,
    synsets: HashMap<String, ReDBSynsets>,
    lemma_index: crate::wordnet::lemma_index::LemmaIndexCache,
}

impl ReDBLexicon {
    /// Load an existing database from disk. `cache_size_bytes` bounds redb's
    /// in-memory page cache, which otherwise defaults to 1GiB regardless of
    /// how large the database file actually is.
    /// Cache what is read from the database, for a pass that only reads it (see
    /// [`crate::wordnet::transaction_manager::ReadCache`]). Writing still works, and empties
    /// the cache.
    pub fn enable_read_cache(&self) {
        self.txn_manager.lock().unwrap().enable_read_cache();
    }

    pub fn open<P: AsRef<Path>>(path : P, cache_size_bytes: usize) -> Result<ReDBLexicon> {
        // create database
        //
        let db = Arc::new(
            Database::builder()
                .set_cache_size(cache_size_bytes)
                .open(path.as_ref())?,
        );
        let txn_manager = Arc::new(Mutex::new(TransactionManager::new(db.clone())));
        {
            let mut manager = txn_manager.lock().unwrap();
            let txn = manager.begin_read()?;
            let found = match txn.open_table(SCHEMA) {
                Ok(table) => table.get(SCHEMA_VERSION_KEY)?.map(|v| v.value()).unwrap_or(0),
                Err(TableError::TableDoesNotExist(_)) => 0,
                Err(e) => return Err(e.into()),
            };
            if found != SCHEMA_VERSION {
                return Err(LexiconError::SchemaVersionMismatch {
                    path: path.as_ref().display().to_string(),
                    found,
                    expected: SCHEMA_VERSION,
                });
            }
        }
        // Intialize entries as '0' and 'a'..'z', plus any other section already in the database
        // (non-Latin scripts, see `section::entry_key`)
        //
        let mut entries = HashMap::new();
        for c in INITIAL_CHARS.iter() {
            //
            // Create an entries for each initial character
            //
            entries.insert(*c, ReDBEntries::new(txn_manager.clone(), *c));
        }
        {
            let mut manager = txn_manager.lock().unwrap();
            let txn = manager.begin_read()?;
            let table = txn.open_table(ENTRIES_TABLE)?;
            let mut next = '\0';
            loop {
                let first = table.range((next, String::new())..)?.next();
                let section = match first {
                    Some(kv) => kv?.0.value().0,
                    None => break,
                };
                entries
                    .entry(section)
                    .or_insert_with(|| ReDBEntries::new(txn_manager.clone(), section));
                next = match section as u32 {
                    0xD7FF => '\u{E000}',
                    0x10FFFF => break,
                    n => char::from_u32(n + 1).unwrap(),
                };
            }
        }
        // Read all the lexnames from the DB
        //
        let mut synsets = HashMap::new();
        {
            // Any outstanding writes should be committed before we read.
            let mut manager = txn_manager.lock().unwrap();
            let txn = manager.begin_read()?;
            let table = txn.open_table(SYNSETS_TABLE)?;
            for kv in table.iter()? {
                let (lexname, _) = kv?.0.value();
                synsets.entry(lexname.clone()).or_insert_with(|| {
                    ReDBSynsets::new(txn_manager.clone(), lexname.clone())
                });
            }
        }

        Ok(ReDBLexicon {
            txn_manager,
            entries,
            synsets,
            lemma_index: Default::default(),
        })
    }

    /// Trade durability for speed while loading a database that is rebuilt from source if the
    /// load does not complete (see `TransactionManager::set_bulk_load`). `set_bulk_load(false)`
    /// syncs everything written since.
    pub fn set_bulk_load(&self, on: bool) -> Result<()> {
        self.txn_manager.lock().unwrap().set_bulk_load(on)
    }

    /// Create a new database, deleting the existing file if necessary.
    /// See [`ReDBLexicon::open`] for `cache_size_bytes`.
    pub fn create<P: AsRef<Path>>(path : P, cache_size_bytes: usize) -> Result<ReDBLexicon> {
        // `redb::Builder::create` opens with `.truncate(false)`, so it happily reopens an
        // existing file's tables as-is rather than starting fresh - despite this method's
        // doc comment (and every caller's intent: `open_lexicon_with_progress`'s stale-source
        // rebuild and `revert_lexicon` both want a truly clean database). Left alone, a rebuild
        // over an already-populated file merges with the old contents instead of replacing them;
        // for `entries`/`synsets` that's silently masked because those are keyed upserts, but
        // `deprecations_push` just appends, so every deprecation record gets duplicated on each
        // such rebuild. Remove any existing file first so `create` always starts from empty.
        if path.as_ref().exists() {
            std::fs::remove_file(path.as_ref())
                .map_err(|e| LexiconError::GenericError(format!(
                    "Could not remove existing database file {}: {}", path.as_ref().display(), e
                )))?;
        }
        let db = Arc::new(
            Database::builder()
                .set_cache_size(cache_size_bytes)
                .create(path)?,
        );
        let txn_manager = Arc::new(Mutex::new(TransactionManager::new(db.clone())));
        // Intialize entries as '0' and 'a'..'z'
        let mut entries = HashMap::new();
        for c in INITIAL_CHARS.iter() {
            //
            // Create an entries for each initial character
            //
            entries.insert(*c, ReDBEntries::new(txn_manager.clone(), *c));
        }
        // Create the tables as empty tables
        {
            let mut manager = txn_manager.lock().unwrap();
            let txn = manager.begin_write()?;
            txn.open_table(ENTRIES_TABLE)?;
            txn.open_table(LOWERCASE_ENTRIES_TABLE)?;
            txn.open_table(SYNSETS_TABLE)?;
            txn.open_table(SYNSET_ID_TO_LEXFILE)?;
            txn.open_table(SENSE_LINKS)?;
            txn.open_table(LINKS_TO)?;
            txn.open_table(SENSE_ID_TO_LEMMA_POS)?;
            txn.open_table(DEPRECATIONS)?;
            txn.open_table(ILI_TO_SYNSET_ID)?;
            txn.open_table(FRAMES)?;
            txn.open_table(CHANGE_LOG)?;
            txn.open_table(SAVE_STATE)?;
            txn.open_table(SCHEMA)?.insert(SCHEMA_VERSION_KEY, SCHEMA_VERSION)?;
        }



        Ok(ReDBLexicon {
            txn_manager,
            entries,
            synsets: HashMap::new(),
            lemma_index: Default::default(),
        })
    }
}

impl Lexicon for ReDBLexicon {
    type E = ReDBEntries;
    type S = ReDBSynsets;
    // Data access methods
    fn entries_get<'a>(&'a self, key : char) -> Result<Option<Cow<'a, ReDBEntries>>> {
        Ok(self.entries.get(&key).map(|x| Cow::Borrowed(x)))
    }
    fn lemma_index_cache(&self) -> &crate::wordnet::lemma_index::LemmaIndexCache {
        &self.lemma_index
    }
    fn entries_insert(&mut self, key : char, entries : BTEntries) -> Result<()> {
        self.lemma_index.invalidate();
        for entry in entries.into_entries()? {
            let (lemma, pos, entry) = entry?;
            if !self.entries.contains_key(&key) {
                self.entries.insert(key, ReDBEntries::new(self.txn_manager.clone(), key));
            }
            if let Some(e) = self.entries.get_mut(&key) {
                e.insert_entry(lemma, pos, entry)?;
            }
        }
        Ok(())
    }
    fn entries_iter<'a>(&'a self) -> Result<impl Iterator<Item=Result<(char, Cow<'a, ReDBEntries>)>>> {
        Ok(self.entries.iter().map(|(k, v)| Ok((*k, Cow::Borrowed(v)))))
    }
    fn entries_update<X>(&mut self, key : char, f : impl FnOnce(&mut Self::E) -> X) -> Result<X> {
        self.lemma_index.invalidate();
        if let Some(e) = self.entries.get_mut(&key) {
            Ok(f(e))
        } else {
            let mut e = ReDBEntries::new(self.txn_manager.clone(), key);
            let res = f(&mut e);
            self.entries.insert(key, e);
            Ok(res)
        }
    }
    fn synsets_get<'a>(&'a self, lexname : &str) -> Result<Option<Cow<'a, Self::S>>> {
        Ok(self.synsets.get(lexname).map(Cow::Borrowed))
    }
    fn synsets_insert(&mut self, lexname : String, synsets : BTSynsets) -> Result<()> {
        // Writes the whole batch (synsets + their lexfile mapping) under a
        // single lock/table-open rather than one lock+open_table per record,
        // since `load` may call this once per bounded batch (see
        // `load_synsets_streaming`) rather than once per (potentially huge)
        // file, and per-call overhead would otherwise dominate.
        //
        // Note: unlike `insert_synset`, this does *not* maintain the `links_to`
        // reverse-index incrementally (that would be O(n^2) for any target with
        // many incoming links, e.g. a common hypernym shared by thousands of
        // synsets in one lexfile). `Lexicon::load` rebuilds `links_to` from
        // scratch in one pass after all files are loaded, so incremental
        // maintenance here would just be wasted work. Also mirrors
        // `entries_insert`, which likewise skips per-item link bookkeeping.
        {
            let mut manager = self.txn_manager.lock().unwrap();
            let txn = manager.begin_write()?;
            let mut synsets_table = txn.open_table(SYNSETS_TABLE)?;
            let mut lexfile_table = txn.open_table(SYNSET_ID_TO_LEXFILE)?;
            let mut ili_table = txn.open_table(ILI_TO_SYNSET_ID)?;
            for synset in synsets.into_iter()? {
                let (id, synset) = synset?;
                lexfile_table.insert(id.to_string(), lexname.clone())?;
                if let Some(ili) = synset.ili.as_ref().filter(|i| !i.as_str().is_empty()) {
                    ili_table.insert(ili.as_str().to_string(), id.to_string())?;
                }
                synsets_table.insert((lexname.clone(), id.to_string()), serialize_synset(&synset)?)?;
            }
        }
        self.synsets.entry(lexname.clone())
            .or_insert_with(|| ReDBSynsets::new(self.txn_manager.clone(), lexname.clone()));
        Ok(())
    }
    fn synsets_contains_key(&self, lexname : &str) -> Result<bool> {
        // `self.synsets` (unlike the old dedicated `lexnames` field this replaced) is kept
        // live by `synsets_insert`/`synsets_insert_synset` as new lexfiles are added, not just
        // populated once at `open()` time - a lexfile added during `Lexicon::load` in the
        // current process (e.g. a fresh `create()` + `load()`, as opposed to `open()`-ing an
        // already-built database) used to stay invisible to this check until the process
        // restarted and re-opened the file from disk.
        Ok(self.synsets.contains_key(lexname))
    }
    fn synsets_iter<'a>(&'a self) -> Result<impl Iterator<Item=Result<(&'a String, Cow<'a, Self::S>)>>> {
        Ok(self.synsets.iter().map(|(k, v)| Ok((k, Cow::Borrowed(v)))))
    }
    fn update_synset(&mut self, synset_id : &SynsetId, f : impl FnOnce(&mut Synset)) -> Result<()> {
        // Look up through the write transaction: a read would commit it, once per update
        let lexfile_opt = {
            let mut manager = self.txn_manager.lock().unwrap();
            let txn = manager.begin_write()?;
            let table = txn.open_table(SYNSET_ID_TO_LEXFILE)?;
            let x = table.get(synset_id.to_string())?.map(|l| l.value());
            x
        };
        let res = if let Some(lexfile) = lexfile_opt {
            if let Some(synsets) = self.synsets.get_mut(&lexfile) {
                synsets.update(synset_id, f)?;
                Ok(())
            } else {
                Err(LexiconError::SynsetIdNotFound(synset_id.clone()))
            }
        } else {
            Err(LexiconError::SynsetIdNotFound(synset_id.clone()))
        };
        res
    }
    fn synsets_insert_synset(&mut self, lexname : &str, synset_id : SynsetId, synset : Synset) -> Result<()> {
        self.synsets.entry(lexname.to_owned()).or_insert_with(|| {
            ReDBSynsets::new(self.txn_manager.clone(), lexname.to_owned())
        }).insert(lexname.to_owned(), synset_id.clone(), synset.clone())?;
        Ok(())
    }
    fn synsets_remove_synset(&mut self, lexname : &str,  synset_id : &SynsetId) -> Result<Option<(SynsetId, Synset)>> {
        if let Some(synsets) = self.synsets.get_mut(lexname) {
            return synsets.remove(lexname.to_string(), synset_id.clone());
        }
        Ok(None)
    }

    //fn insert_synset(&mut self, lexname : String, synset_id : SynsetId,
    //                     synset : Synset) -> Result<()> {
    //    add_link_to(self, &synset_id, &synset)?;
    //    self.synset_id_to_lexfile_insert(synset_id.clone(), lexname.clone())?;
    //    let db_clone = self.db.clone();
    //    self.synsets.entry(lexname.clone()).or_insert_with(|| {
    //        ReDBSynsets::new(db_clone, lexname.clone())
    //    }).insert(lexname, synset_id, synset)?;
    //    Ok(())
    //}
    //fn remove_synset(&mut self, synset_id : &SynsetId) -> Result<()> {
    //    let lexfile_opt : Option<String> = self.synset_id_to_lexfile_get(synset_id)?.map(|x| x.into_owned());
    //    if let Some(lexfile) = lexfile_opt {
    //        let res = if let Some(synsets) = self.synsets.get_mut(&lexfile) {
    //            synsets.remove_entry(synset_id)?;
    //            Ok(())
    //        } else {
    //            Err(LexiconError::SynsetIdNotFound(synset_id.clone()))
    //        };
    //        res
    //    } else {
    //        Err(LexiconError::SynsetIdNotFound(synset_id.clone()))
    //    }

    //}

    fn synset_id_to_lexfile_get<'a>(&'a self, synset_id : &SynsetId) -> Result<Option<Cow<'a, String>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        if let Some(cached) = manager.cached_lexfile(synset_id.as_str()) {
            return Ok(Some(Cow::Owned(cached)));
        }
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSET_ID_TO_LEXFILE)?;
        let found = table.get(synset_id.to_string())?.map(|l| l.value());
        drop(table);
        if let Some(lexfile) = &found {
            manager.cache_lexfile(synset_id.as_str(), lexfile);
        }
        Ok(found.map(Cow::Owned))
    }
    fn synset_id_to_lexfile_insert(&mut self, synset_id : SynsetId, lexfile : String) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SYNSET_ID_TO_LEXFILE)?;
        table.insert(synset_id.to_string(), lexfile)?;
        Ok(())
    }
    fn sense_links_to_get<'a>(&'a self, sense_id : &SenseId) -> Result<Option<Cow<'a, Vec<(SenseRelType, SenseId)>>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SENSE_LINKS)?;
        if let Some(links_str) = table.get(sense_id.to_string())? {
            let links = deserialize_sense_links(links_str.value())?;
            Ok(Some(Cow::Owned(links)))
        } else {
            Ok(None)
        }
    }
    fn sense_links_to_get_or(&mut self, sense_id : SenseId, f : impl FnOnce() -> Vec<(SenseRelType, SenseId)>) -> Result<Vec<(SenseRelType, SenseId)>> {
        let mut new_links = None;
        // Scoped so `manager` (and the `txn`/`table` borrowed from it) drop before the `None`
        // arm below takes the lock again - `std::sync::Mutex` isn't reentrant, and without this
        // block the guard from this line is still alive when that second `lock()` runs,
        // deadlocking the thread against itself. Mirrors `links_to_get_or`, which already gets
        // this right.
        let result = {
            let mut manager = self.txn_manager.lock().unwrap();
            let txn = manager.begin_write()?;
            let table = txn.open_table(SENSE_LINKS)?;
            // Bound to `x` rather than left as the block's tail expression: the temporary
            // `AccessGuard` `table.get(...)` returns would otherwise be dropped at the end of
            // this block too, after `table`/`txn`/`manager` - but it borrows from `table`, so
            // it needs to go first. Mirrors `links_to_get_or`'s `let x = ...; x` pattern.
            let x = if let Some(links_str) = table.get(sense_id.to_string())? {
                let links = deserialize_sense_links(links_str.value())?;
                Some(links)
            } else {
                let links = f();
                // We want to do this:
                //table.insert(sense_id.to_string(), serialize_sense_links(links.clone())?)?;
                // but we can't because we are in a read transaction, so we defer the insertion until later
                new_links = Some(links);
                None
            };
            x
        };
        // Now we are outside the read transaction, so we can do the write if necessary
        match result {
            Some(r) => Ok(r),
            None => {
                let mut manager = self.txn_manager.lock().unwrap();
                let txn = manager.begin_write()?;
                let mut table = txn.open_table(SENSE_LINKS)?;
                if let Some(links) = new_links {
                    table.insert(sense_id.to_string(), serialize_sense_links(links.clone())?)?;
                    Ok(links)
                } else {
                    unreachable!()
                }
            }
        }
    }

    fn sense_links_to_update(&mut self, sense_id : &SenseId, f : impl FnOnce(&mut Vec<(SenseRelType, SenseId)>)) -> Result<()> {
        let mut links = self.sense_links_to_get_or(sense_id.clone(), || Vec::new())?;
        f(&mut links);
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SENSE_LINKS)?;
        table.insert(sense_id.to_string(), serialize_sense_links(links)?)?;
        Ok(())
    }
    fn sense_links_to_push(&mut self, sense_id : SenseId, rel : SenseRelType, target : SenseId) -> Result<()> {
        let mut links = self.sense_links_to_get_or(sense_id.clone(), || Vec::new())?;
        links.push((rel, target));
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SENSE_LINKS)?;
        table.insert(sense_id.to_string(), serialize_sense_links(links)?)?;
        Ok(())
    }
    fn set_sense_links_to(&mut self, links_to : HashMap<SenseId, Vec<(SenseRelType, SenseId)>>) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SENSE_LINKS)?;
        table.retain(|_,_| false)?; // Clear all existing entries
        for (sense_id, links) in links_to {
            table.insert(sense_id.to_string(), serialize_sense_links(links)?)?;
        }
        Ok(())
    }
    fn entries_for_synset(&self, lemma : &str, synset_id : &SynsetId) -> Result<Vec<(PosKey, Entry)>> {
        let found = {
            let mut manager = self.txn_manager.lock().unwrap();
            load_entry(&mut manager, crate::wordnet::section::entry_key(lemma), lemma)?
        };
        let mut out = Vec::new();
        for (pos, entry) in found.iter() {
            if entry.sense.iter().any(|s| &s.synset == synset_id) {
                out.push((pos.clone(), entry.only_synset(synset_id)));
            }
        }
        Ok(out)
    }
    fn get_sense_by_id<'a>(&'a self, sense_id : &SenseId) -> Result<Option<(String, PosKey, Cow<'a, Sense>)>> {
        let Some((lemma, pos)) = self.sense_id_to_lemma_pos_get(sense_id)? else { return Ok(None) };
        let found = {
            let mut manager = self.txn_manager.lock().unwrap();
            load_entry(&mut manager, crate::wordnet::section::entry_key(&lemma), &lemma)?
        };
        for (pos2, entry) in found.iter() {
            if *pos2 == pos {
                if let Some(sense) = entry.sense.iter().find(|s| &s.id == sense_id) {
                    return Ok(Some((lemma, pos, Cow::Owned(sense.clone()))));
                }
            }
        }
        Ok(None)
    }
    fn bulk_load_passes(&self) -> Result<usize> {
        // The reverse indexes are built a few million synsets at a time
        const SYNSETS_PER_PASS: usize = 2_500_000;
        Ok(self.n_synsets()?.div_ceil(SYNSETS_PER_PASS).clamp(1, 32))
    }
    fn extend_sense_links_to(&mut self, links_to : HashMap<SenseId, Vec<(SenseRelType, SenseId)>>) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SENSE_LINKS)?;
        for (sense_id, links) in links_to {
            table.insert(sense_id.to_string(), serialize_sense_links(links)?)?;
        }
        Ok(())
    }
    fn extend_links_to(&mut self, links_to : HashMap<SynsetId, Vec<(SynsetRelType, SynsetId)>>) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(LINKS_TO)?;
        for (synset_id, links) in links_to {
            table.insert(synset_id.to_string(), serialize_links(links)?)?;
        }
        Ok(())
    }
    fn links_to_get<'a>(&'a self, synset_id : &SynsetId) -> Result<Option<Cow<'a, Vec<(SynsetRelType, SynsetId)>>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(LINKS_TO)?;
        if let Some(links_str) = table.get(synset_id.to_string())? {
            let links = deserialize_links(links_str.value())?;
            Ok(Some(Cow::Owned(links)))
        } else {
            Ok(None)
        }
    }
    fn links_to_get_or(&mut self, synset_id : SynsetId, f : impl FnOnce() -> Vec<(SynsetRelType, SynsetId)>) -> Result<Vec<(SynsetRelType, SynsetId)>> {
        let links = {
            let mut manager = self.txn_manager.lock().unwrap();
            let txn = manager.begin_write()?;
            let table = txn.open_table(LINKS_TO)?;
            let x = if let Some(links_str) = table.get(synset_id.to_string())? {
                Some(deserialize_links(links_str.value())?)
            } else {
                None
            };
            x
        };
        // We need to do this is two steps as calling f() with the 
        // manager lock held would cause a deadlock if f() tries to access the DB
        if let Some(links) = links {
            Ok(links)
        } else {
            let links = f();
            let mut manager = self.txn_manager.lock().unwrap();
            let txn = manager.begin_write()?;
            let mut table = txn.open_table(LINKS_TO)?;
            table.insert(synset_id.to_string(), serialize_links(links.clone())?)?;
            Ok(links)
        }
    }
    fn links_to_update(&mut self, synset_id : &SynsetId, f : impl FnOnce(&mut Vec<(SynsetRelType, SynsetId)>)) -> Result<()> {
        let mut links = self.links_to_get_or(synset_id.clone(), || Vec::new())?;
        f(&mut links);
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(LINKS_TO)?;
        table.insert(synset_id.to_string(), serialize_links(links)?)?;
        Ok(())
    }
    fn links_to_push(&mut self, synset_id : SynsetId, rel : SynsetRelType, target : SynsetId) -> Result<()> {
        let mut links = self.links_to_get_or(synset_id.clone(), || Vec::new())?;
        links.push((rel, target));
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(LINKS_TO)?;
        table.insert(synset_id.to_string(), serialize_links(links)?)?;
        Ok(())
    }
    fn set_links_to(&mut self, links_to : HashMap<SynsetId, Vec<(SynsetRelType, SynsetId)>>) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(LINKS_TO)?;
        table.retain(|_,_| false)?; // Clear all existing entries
        for (synset_id, links) in links_to {
            table.insert(synset_id.to_string(), serialize_links(links)?)?;
        }
        Ok(())
    }
    fn sense_id_to_lemma_pos_get(&self, sense_id : &SenseId) -> Result<Option<(String, PosKey)>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SENSE_ID_TO_LEMMA_POS)?;
        if let Some(lemma_pos) = table.get(sense_id.to_string())? {
            let (lemma, pos_str) = lemma_pos.value();
            Ok(Some((lemma.clone(), PosKey::new(pos_str.clone()))))
        } else {
            Ok(None)
        }
    }
    fn sense_id_to_lemma_pos_remove(&mut self, sense_id : &SenseId) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SENSE_ID_TO_LEMMA_POS)?;
        table.remove(sense_id.to_string())?;
        Ok(())
    }
    fn sense_id_to_lemma_pos_insert(&mut self, sense_id : SenseId, lemma_pos : (String, PosKey)) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SENSE_ID_TO_LEMMA_POS)?;
        table.insert(
            sense_id.to_string(),
            (lemma_pos.0, lemma_pos.1.as_str().to_string()),
        )?;
        Ok(())
    }
    fn deprecations_get<'a>(&'a self) -> Result<Cow<'a, Vec<DeprecationRecord>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(DEPRECATIONS)?;
        if let Some(deprecations_str) = table.get(DEPRECATION_KEY)? {
            let deprecations = deserialize_deprecation(deprecations_str.value())?;
            Ok(Cow::Owned(deprecations))
        } else {
            Ok(Cow::Owned(Vec::new()))
        }
    }
    fn deprecations_push(&mut self, record : DeprecationRecord) -> Result<()> {
        let mut deprecations = self.deprecations_get()?.into_owned();
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(DEPRECATIONS)?;
        deprecations.push(record);
        table.insert(DEPRECATION_KEY, serialize_deprecations(deprecations)?)?;
        Ok(())
    }
    fn frames_get<'a>(&'a self) -> Result<Cow<'a, Vec<(String, String)>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        // A database written before `frames.yaml` loading existed won't have this table yet -
        // treat that as "no frames" rather than erroring; a rebuild will populate it.
        let table = match txn.open_table(FRAMES) {
            Ok(table) => table,
            Err(TableError::TableDoesNotExist(_)) => return Ok(Cow::Owned(Vec::new())),
            Err(e) => return Err(e.into()),
        };
        if let Some(frames_str) = table.get(FRAMES_KEY)? {
            let frames = deserialize_frames(frames_str.value())?;
            Ok(Cow::Owned(frames))
        } else {
            Ok(Cow::Owned(Vec::new()))
        }
    }
    fn frames_set(&mut self, frames : Vec<(String, String)>) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(FRAMES)?;
        table.insert(FRAMES_KEY, serialize_frames(frames)?)?;
        Ok(())
    }
    fn changelog_append(&mut self, entry : String) -> Result<u64> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let id = {
            // Write-txn `open_table` auto-creates the table, so a database written before this
            // table existed needs no migration.
            let mut table = txn.open_table(CHANGE_LOG)?;
            let next_id = match table.iter()?.next_back() {
                Some(kv) => kv?.0.value() + 1,
                None => 0,
            };
            table.insert(next_id, entry)?;
            next_id
        };
        Ok(id)
    }
    fn changelog_recent(&self, limit : usize, before : Option<u64>) -> Result<Vec<(u64, String)>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        // A database written before the change log existed won't have this table yet - treat
        // that as "no history" rather than erroring; new entries will populate it from here on.
        let table = match txn.open_table(CHANGE_LOG) {
            Ok(table) => table,
            Err(TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let range = match before {
            Some(b) => table.range::<u64>(..b)?,
            None => table.range::<u64>(..)?,
        };
        let mut out = Vec::with_capacity(limit.min(64));
        for kv in range.rev() {
            let (k, v) = kv?;
            out.push((k.value(), v.value().to_string()));
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }
    fn last_saved_changelog_id_get(&self) -> Result<Option<u64>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = match txn.open_table(SAVE_STATE) {
            Ok(table) => table,
            Err(TableError::TableDoesNotExist(_)) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        Ok(table.get(LAST_SAVED_CHANGELOG_ID_KEY)?.map(|v| v.value()))
    }
    fn last_saved_changelog_id_set(&mut self, id : u64) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SAVE_STATE)?;
        table.insert(LAST_SAVED_CHANGELOG_ID_KEY, id)?;
        Ok(())
    }


    /// Number of entries in the dictionary
    fn n_entries(&self) -> Result<usize> {
        // More efficient implementation
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(ENTRIES_TABLE)?;
        Ok(table.len()? as usize)
    }

    /// Number of synsets in the dictionary
    fn n_synsets(&self) -> Result<usize> {
        // More efficient implementation
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSETS_TABLE)?;
        Ok(table.len()? as usize)
    }

    /// Number of senses in the dictionary. `SENSE_ID_TO_LEMMA_POS` has
    /// exactly one entry per sense, so its length is the answer directly
    /// -- no need for the default trait implementation's full entries scan.
    fn n_senses(&self) -> Result<usize> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SENSE_ID_TO_LEMMA_POS)?;
        Ok(table.len()? as usize)
    }

    /// More efficient implementation: the default trait implementation
    /// deserializes every synset up to the chosen index. `SYNSET_ID_TO_LEXFILE`
    /// is keyed by (and holds an entry for) every synset id, so picking a
    /// random position in it only has to walk plain string keys, not
    /// deserialize `Synset`s.
    fn random_synset_id(&self) -> Result<Option<SynsetId>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSET_ID_TO_LEXFILE)?;
        let n = table.len()? as usize;
        if n == 0 {
            return Ok(None);
        }
        let target = rand::random_range(0..n);
        let nth = table.iter()?.nth(target);
        let result = match nth {
            Some(kv) => {
                let (key, _) = kv?;
                Some(SynsetId::new_owned(key.value()))
            }
            None => None,
        };
        Ok(result)
    }

    /// More efficient implementation: the default trait implementation
    /// re-scans (and deserializes) every synset in every lexfile on every
    /// call. `SYNSET_ID_TO_LEXFILE` is already keyed by (and holds an entry
    /// for) every synset id, so a direct sorted-range scan over it is enough
    /// -- no separate index needed.
    fn ssid_by_prefix(&self, prefix : &str, max_results : Option<usize>) -> Result<Vec<String>> {
        let limit = max_results.unwrap_or(usize::MAX);
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSET_ID_TO_LEXFILE)?;
        let mut results = Vec::new();
        for kv in table.range(prefix.to_string()..)? {
            let (key, _) = kv?;
            let id = key.value();
            if !id.starts_with(prefix) {
                break;
            }
            results.push(id);
            if results.len() >= limit {
                break;
            }
        }
        Ok(results)
    }

    /// More efficient implementation, see `ssid_by_prefix`. Backed by
    /// `ILI_TO_SYNSET_ID`, maintained incrementally wherever a synset is
    /// written. A database written before this index existed won't have the
    /// table yet -- treat that as "no results" rather than erroring; a
    /// reload will populate it.
    fn ili_by_prefix(&self, prefix : &str, max_results : Option<usize>) -> Result<Vec<(String, SynsetId)>> {
        let limit = max_results.unwrap_or(usize::MAX);
        if prefix.is_empty() {
            return Ok(Vec::new());
        }
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = match txn.open_table(ILI_TO_SYNSET_ID) {
            Ok(table) => table,
            Err(TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let mut results = Vec::new();
        for kv in table.range(prefix.to_string()..)? {
            let (key, value) = kv?;
            let ili = key.value();
            if !ili.starts_with(prefix) {
                break;
            }
            results.push((ili, SynsetId::new_owned(value.value())));
            if results.len() >= limit {
                break;
            }
        }
        Ok(results)
    }
}

#[derive(Clone)]
pub struct ReDBEntries {
    txn_manager: Arc<Mutex<TransactionManager>>,
    key : char
}

impl ReDBEntries {
    fn new(txn_manager : Arc<Mutex<TransactionManager>>, key : char) -> ReDBEntries {
        ReDBEntries { txn_manager, key }
    }
    
    /// Add the lowercase form of the lemma to the lowercase index
    fn register_entry(&mut self, lemma : &str) -> Result<()> {
        let lower_lemma = lemma.to_lowercase();
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(LOWERCASE_ENTRIES_TABLE)?;
        let mut lemmas = if let Some(lemmas_str) = table.get(lower_lemma.clone())? {
            lemmas_str.value()
        } else {
            Vec::new()
        };
        if !lemmas.contains(&lemma.to_string()) {
            lemmas.push(lemma.to_string());
            table.insert(lower_lemma, lemmas)?;
        }
        Ok(())
    }
}


impl Entries for ReDBEntries {
    fn entry<'a>(&'a self, lemma : &str, pos_key : &PosKey) -> Result<Option<Cow<'a, Entry>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(ENTRIES_TABLE)?;
        if let Some(entry_str) = table.get((self.key, lemma.to_string()))? {
            let entry_map = deserialize_entry(entry_str.value())?;
            if let Some(entry) = entry_map.get(pos_key) {
                Ok(Some(Cow::Owned(entry.clone())))
            } else {
                Ok(None)
            }
        } else {
            Ok(None)
        }
    }
    fn insert_entry(&mut self, lemma : String, pos : PosKey, entry : Entry) -> Result<()> {
        self.register_entry(&lemma)?;
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(ENTRIES_TABLE)?;
        let mut entry_map = if let Some(entry_str) = table.get((self.key, lemma.clone()))? {
            deserialize_entry(entry_str.value())?
        } else {
            BTreeMap::new()
        };
        entry_map.insert(pos, entry);
        table.insert((self.key, lemma), serialize_entry(&entry_map)?)?;
        Ok(())
    }
    fn update_entry<X>(&mut self, lemma : &str, pos_key : &PosKey,
        f : impl FnOnce(&mut Entry) -> X) -> Result<X> {
        let mut entry_map = {
            let mut manager = self.txn_manager.lock().unwrap();
            let txn = manager.begin_write()?;
            let table = txn.open_table(ENTRIES_TABLE)?;
            let x = if let Some(entry_str) = table.get((self.key, lemma.to_string()))? {
                deserialize_entry(entry_str.value())?
            } else {
                return Err(LexiconError::EntryNotFound(lemma.to_string(), pos_key.clone()));
            };
            x
        };
        if let Some(mut entry) = entry_map.get_mut(pos_key) {
            // Call f without holding the manager lock
            let res = f(&mut entry);
            let mut manager = self.txn_manager.lock().unwrap();
            let txn = manager.begin_write()?;
            let mut table = txn.open_table(ENTRIES_TABLE)?;
            table.insert((self.key, lemma.to_string()), serialize_entry(&entry_map)?)?;
            Ok(res)
        } else {
            return Err(LexiconError::EntryNotFound(lemma.to_string(), pos_key.clone()));
        }
    }

    fn remove_entry(&mut self, lemma : &str, pos_key : &PosKey) -> Result<Option<Entry>> {
        // Note: we don't deregister lemmas, which could lead to some DB bloat over time
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(ENTRIES_TABLE)?;
        let mut entry_map = if let Some(entry_str) = table.get((self.key, lemma.to_string()))? {
            deserialize_entry(entry_str.value())?
        } else {
            return Ok(None);
        };
        let removed_entry = entry_map.remove(pos_key);
        if entry_map.is_empty() {
            table.remove((self.key, lemma.to_string()))?;
        } else {
            table.insert((self.key, lemma.to_string()), serialize_entry(&entry_map)?)?;
        }
        Ok(removed_entry)
    }

    fn entry_by_lemma<'a>(&'a self, lemma : &str) -> Result<Vec<Cow<'a, Entry>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(ENTRIES_TABLE)?;
        if let Some(entry_str) = table.get((self.key, lemma.to_string()))? {
            let entry_map = deserialize_entry(entry_str.value())?;
            Ok(entry_map.into_iter().map(|(_,e)| Cow::Owned(e)).collect())
        } else {
            Ok(Vec::new())
        }
    }
    fn entry_by_lemma_with_pos<'a>(&'a self, lemma : &str) -> Result<Vec<(PosKey, Cow<'a, Entry>)>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let found = load_entry(&mut manager, self.key, lemma)?;
        Ok(found.iter().map(|(p, e)| (p.clone(), Cow::Owned(e.clone()))).collect())
    }
    fn entry_by_lemma_ignore_case<'a>(&'a self, lemma : &str) -> Result<Vec<Cow<'a, Entry>>> {
        let lemmas = {
            let mut manager = self.txn_manager.lock().unwrap();
            let txn = manager.begin_read()?;
            let table = txn.open_table(LOWERCASE_ENTRIES_TABLE)?;
            if let Some(lemmas_str) = table.get(lemma.to_lowercase())? {
                lemmas_str.value()
            } else {
                Vec::new()
            }
        };
        let mut results = Vec::new();
        for l in lemmas {
            let entries = self.entry_by_lemma(&l)?;
            results.extend(entries);
        }
        Ok(results)
    }

    fn entries<'a>(&'a self) -> Result<impl Iterator<Item=Result<(String, PosKey, Cow<'a, Entry>)>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(ENTRIES_TABLE)?;
        Ok(EntryIterator::new(txn, table, |table| {
            let next_char = std::char::from_u32(self.key as u32 + 1).expect("Impossible as we are only using ASCII");
            table.range((self.key,"".to_string())..(next_char,"".to_string()))
                .map_err(|e| e.to_string())
        }).flat_map(|e| {
            let it = match e {
                Ok((l,dict)) => Box::new(dict.into_iter().map(move |(p,e)| {
                    Ok((l.clone(), p, Cow::Owned(e)))
                })),
                Err(err) => Box::new(single_item_iterator(Err(err))) as Box<dyn Iterator<Item=_>>
            };
            it
        }))
    }

    fn into_entries(self) -> Result<impl Iterator<Item=Result<(String, PosKey, Entry)>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(ENTRIES_TABLE)?;
        Ok(EntryIterator::new(txn, table, |table| {
            let next_char = std::char::from_u32(self.key as u32 + 1).expect("Impossible as we are only using ASCII");
            table.range((self.key,"".to_string())..(next_char,"".to_string()))
                .map_err(|e| e.to_string())
        }).flat_map(|e| {
            let it = match e {
                Ok((l,dict)) => Box::new(dict.into_iter().map(move |(p,e)| {
                    Ok((l.clone(), p, e.clone()))
                })),
                Err(err) => Box::new(single_item_iterator(Err(err))) as Box<dyn Iterator<Item=_>>
            };
            it
        }))
    }

    fn n_entries(&self) -> Result<usize> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(ENTRIES_TABLE)?;
        let next_char = std::char::from_u32(self.key as u32 + 1).expect("Impossible as we are only using ASCII");
        Ok(table.range((self.key,"".to_string())..(next_char,"".to_string()))?.count())
    }

    fn lemma_by_prefix(&self, prefix : &str, limit : usize) -> Result<Vec<String>> {
        let prefix = prefix.to_lowercase();
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(LOWERCASE_ENTRIES_TABLE)?;
        let next_prefix = format!("{}{}", prefix, char::MAX);
        let range = table.range(prefix.to_string()..next_prefix)?
            .take(limit);
        let mut results = Vec::new();
        for kv in range {
            results.extend(kv?.1.value());
        }
        Ok(results)
    }
 
}

#[derive(Clone)]
pub struct ReDBSynsets {
    txn_manager: Arc<Mutex<TransactionManager>>,
    lexname : String
}

impl ReDBSynsets {
    pub fn new(txn_manager : Arc<Mutex<TransactionManager>>, lexname : String) -> ReDBSynsets {
        ReDBSynsets { txn_manager, lexname }
    }

    fn insert(&mut self, lexname : String, synset_id : SynsetId,
                         synset : Synset) -> Result<()> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SYNSETS_TABLE)?;
        table.insert((lexname, synset_id.to_string()), serialize_synset(&synset)?)?;
        if let Some(ili) = synset.ili.as_ref().filter(|i| !i.as_str().is_empty()) {
            let mut ili_table = txn.open_table(ILI_TO_SYNSET_ID)?;
            ili_table.insert(ili.as_str().to_string(), synset_id.to_string())?;
        }
        Ok(())
    }

    fn remove(&mut self, lexname : String, synset_id : SynsetId) -> Result<Option<(SynsetId, Synset)>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SYNSETS_TABLE)?;
        let res = if let Some(s) = table.remove((lexname, synset_id.to_string()))? {
            let synset = deserialize_synset(s.value())?;
            if let Some(ili) = synset.ili.as_ref().filter(|i| !i.as_str().is_empty()) {
                let mut ili_table = txn.open_table(ILI_TO_SYNSET_ID)?;
                ili_table.remove(ili.as_str().to_string())?;
            }
            Ok(Some((synset_id, synset)))
        } else {
            Ok(None)
        };
        res
    }

    fn update<X>(&mut self, id : &SynsetId, f : impl FnOnce(&mut Synset) -> X) -> Result<X> {
        // Step 1: read the current synset under the transaction manager lock
        let mut synset = {
            let mut manager = self.txn_manager.lock().unwrap();
            // Read through the write transaction: a read transaction would commit it
            let txn = manager.begin_write()?;
            let table = txn.open_table(SYNSETS_TABLE)?;
            let found = table.get((self.lexname.clone(), id.to_string()))?
                .map(|v| deserialize_synset(v.value()));
            match found {
                Some(x) => x?,
                None => return Err(LexiconError::SynsetIdNotFound(id.clone())),
            }
        };
        let old_ili = synset.ili.as_ref().map(|ili| ili.as_str().to_string()).filter(|i| !i.is_empty());

        // Step 2: run the user callback *without* holding the lock
        let res = f(&mut synset);

        // Step 3: write the updated synset back under a fresh write transaction
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SYNSETS_TABLE)?;
        table.insert(
            (self.lexname.clone(), id.to_string()),
            serialize_synset(&synset)?,
        )?;
        let new_ili = synset.ili.as_ref().map(|ili| ili.as_str().to_string()).filter(|i| !i.is_empty());
        if old_ili != new_ili {
            let mut ili_table = txn.open_table(ILI_TO_SYNSET_ID)?;
            if let Some(old_ili) = old_ili {
                ili_table.remove(old_ili)?;
            }
            if let Some(new_ili) = new_ili {
                ili_table.insert(new_ili, id.to_string())?;
            }
        }
        Ok(res)
    }
 }

impl Synsets for ReDBSynsets {
    fn get<'a>(&'a self, id : &SynsetId) -> Result<Option<Cow<'a, Synset>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        if let Some(cached) = manager.cached_synset(&self.lexname, id.as_str()) {
            return Ok(Some(Cow::Owned(cached)));
        }
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSETS_TABLE)?;
        let found = match table.get((self.lexname.clone(), id.to_string()))? {
            Some(synset_str) => Some(deserialize_synset(synset_str.value())?),
            None => None,
        };
        drop(table);
        if let Some(synset) = &found {
            manager.cache_synset(&self.lexname, id.as_str(), synset);
        }
        Ok(found.map(Cow::Owned))
    }
   fn iter<'a>(&'a self) -> Result<impl Iterator<Item=Result<(SynsetId, Cow<'a, Synset>)>> + 'a> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSETS_TABLE)?;
        Ok(SynsetIterator::new(txn, table, |table| {
            let next_string = format!("{}a", self.lexname);
            table.range((self.lexname.clone(),"".to_string())..(next_string,"".to_string()))
                .map_err(|e| e.to_string())
        }).map(|kv| {
            let (k, v) = kv?;
            Ok((k, Cow::Owned(v)))
        }))
    }
    fn into_iter(self) -> Result<impl Iterator<Item=Result<(SynsetId, Synset)>>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSETS_TABLE)?;
        Ok(SynsetIterator::new(txn, table, |table| {
            table.iter().map_err(|e| e.to_string())
        }).map(|kv| {
            let (k, v) = kv?;
            Ok((k, v))
        }))
    }
    fn len(&self) -> Result<usize> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSETS_TABLE)?;
        let next_string = format!("{}a", self.lexname);
        let range = table.range((self.lexname.clone(),"".to_string())..(next_string,"".to_string()))?;
        Ok(range.count())
    }
    fn remove_entry(&mut self, id : &SynsetId) -> Result<Option<(SynsetId, Synset)>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_write()?;
        let mut table = txn.open_table(SYNSETS_TABLE)?;
        let r = table.remove((self.lexname.clone(), id.to_string()))?;
        if let Some(synset_str) = r {
            let synset = deserialize_synset(synset_str.value())?;
            Ok(Some((id.clone(), synset)))
        } else {
            Ok(None)
        }
    }

    fn ssid_by_prefix(&self, prefix : &str, limit : usize) -> Result<Vec<String>> {
        let mut manager = self.txn_manager.lock().unwrap();
        let txn = manager.begin_read()?;
        let table = txn.open_table(SYNSETS_TABLE)?;
        let next_prefix = format!("{}{}", prefix, char::MAX);
        let range = table.range((self.lexname.clone(), prefix.to_string())..(self.lexname.clone(), next_prefix))?.take(limit);
        let mut results = Vec::new();
        for kv in range {
            let (k, _) = kv?;
            let synset_id_str = k.value().1;
            results.push(synset_id_str);
        }
        Ok(results)
    }
}

#[self_referencing]
pub struct SynsetIterator {
    txn: ReadTransaction,
    table: ReadOnlyTable<(String, String), Vec<u8>>,
    #[borrows(table)]
    #[covariant]
    inner: result::Result<Range<'this, (String, String), Vec<u8>>, String>
}

impl Iterator for SynsetIterator {
    type Item = Result<(SynsetId, Synset)>;

    fn next(&mut self) -> Option<Self::Item> {
        self.with_inner_mut(|inner| {
            match inner {
                Ok(inner) => {
                    inner.next().map(|res| {
                        let (k, v) = res?;
                        Ok((SynsetId::new_owned(k.value().1), deserialize_synset(v.value())?))
                    })
                },
                Err(e) => Some(Err(LexiconError::GenericError(e.clone())))
            }
        })
    }
}


#[self_referencing]
pub struct EntryIterator {
    txn: ReadTransaction,
    table: ReadOnlyTable<(char, String), Vec<u8>>,
    #[borrows(table)]
    #[covariant]
    inner: result::Result<Range<'this, (char, String), Vec<u8>>, String>
}

impl Iterator for EntryIterator {
    type Item = Result<(String, BTreeMap<PosKey, Entry>)>;

    fn next(&mut self) -> Option<Self::Item> {
        self.with_inner_mut(|inner| {
            match inner {
                Ok(inner) => inner.next().map(|res| {
                    let (ks, v) = res?;
                    let (k1, k2) = ks.value();
                    Ok((k2,
                        deserialize_entry(v.value())?))
                }),
                Err(e) => Some(Err(LexiconError::GenericError(e.clone())))
            }
        })
    }
}

fn deserialize_synset(s : Vec<u8>) -> Result<Synset> {
   Ok(Synset::read_from_buffer(&s)?)
}

fn serialize_synset(synset : &Synset) -> Result<Vec<u8>> {
    Ok(synset.write_to_vec()?)
}

fn deserialize_entry(s : Vec<u8>) -> Result<BTreeMap<PosKey, Entry>> {
    Ok(BTreeMap::<PosKey, Entry>::read_from_buffer(&s)?)
}

fn serialize_entry(entry : &BTreeMap<PosKey, Entry>) -> Result<Vec<u8>> {
    Ok(entry.write_to_vec()?)
}

fn single_item_iterator<T>(t : T) -> impl Iterator<Item=T> {
    Some(t).into_iter()
}

fn deserialize_sense_links(s : Vec<u8>) -> Result<Vec<(SenseRelType, SenseId)>> {
    Ok(Vec::read_from_buffer(&s)?)
}

fn serialize_sense_links(links : Vec<(SenseRelType, SenseId)>) -> Result<Vec<u8>> {
    Ok(links.write_to_vec()?)
}

fn deserialize_links(s : Vec<u8>) -> Result<Vec<(SynsetRelType, SynsetId)>> {
    Ok(Vec::read_from_buffer(&s)?)
}

fn serialize_links(links : Vec<(SynsetRelType, SynsetId)>) -> Result<Vec<u8>> {
    Ok(links.write_to_vec()?)
}

fn deserialize_deprecation(s : Vec<u8>) -> Result<Vec<DeprecationRecord>> {
    Ok(Vec::read_from_buffer(&s)?)
}

fn serialize_deprecations(deprecations : Vec<DeprecationRecord>) -> Result<Vec<u8>> {
    Ok(deprecations.write_to_vec()?)
}

fn deserialize_frames(s : Vec<u8>) -> Result<Vec<(String, String)>> {
    Ok(Vec::read_from_buffer(&s)?)
}

fn serialize_frames(frames : Vec<(String, String)>) -> Result<Vec<u8>> {
    Ok(frames.write_to_vec()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wordnet::entry::Entry;

    // Regression test for the "desktop editor scrambles PoS order" bug: entries were
    // previously stored per-lemma as a `HashMap<PosKey, Entry>`, so re-saving a lexicon
    // loaded through the redb backend (as the GUI does) reordered the `n:`/`a:`/... blocks
    // within a lemma essentially at random, producing a huge spurious diff on every edit.
    // Storing them in a `BTreeMap` instead makes the PoS order deterministic (sorted by
    // `PosKey`), matching the order the plain YAML-file backend already produced.
    #[test]
    fn test_entry_pos_order_is_deterministic_regardless_of_insertion_order() {
        let dir = std::env::temp_dir().join(format!(
            "ewe_test_redb_pos_order_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.redb");

        // Insert "s" (adjective satellite) before "a" (adjective) - the reverse of
        // alphabetical order - to make sure the stored order does not just happen to
        // match insertion order.
        let mut lexicon = ReDBLexicon::create(&db_path, 1024 * 1024).unwrap();
        lexicon
            .insert_entry("bendy".to_string(), PosKey::new("s"), Entry::new())
            .unwrap();
        lexicon
            .insert_entry("bendy".to_string(), PosKey::new("a"), Entry::new())
            .unwrap();
        lexicon
            .insert_entry("bendy".to_string(), PosKey::new("n"), Entry::new())
            .unwrap();

        let pos_order: Vec<String> = lexicon
            .entry_by_lemma_with_pos("bendy")
            .unwrap()
            .into_iter()
            .map(|(pos, _)| pos.as_str().to_string())
            .collect();
        assert_eq!(pos_order, vec!["a".to_string(), "n".to_string(), "s".to_string()]);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_sense_id_to_lemma_pos_remove() {
        let dir = std::env::temp_dir().join(format!("ewe_test_redb_sense_remove_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut lexicon = ReDBLexicon::create(&dir.join("test.redb"), 1024 * 1024).unwrap();
        let id = SenseId::new("cat%1:05:00::");
        lexicon.sense_id_to_lemma_pos_insert(id.clone(), ("cat".to_string(), PosKey::new("n"))).unwrap();
        assert!(lexicon.has_sense(&id).unwrap());
        lexicon.sense_id_to_lemma_pos_remove(&id).unwrap();
        assert!(!lexicon.has_sense(&id).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_open_finds_non_latin_sections() {
        let dir = std::env::temp_dir().join(format!("ewe_test_redb_sections_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.redb");
        let mut lexicon = ReDBLexicon::create(&db_path, 1024 * 1024).unwrap();
        lexicon.insert_entry("σοφία".to_string(), PosKey::new("n".to_string()), Entry::new()).unwrap();
        lexicon.insert_entry("漢字".to_string(), PosKey::new("n".to_string()), Entry::new()).unwrap();
        drop(lexicon);
        let lexicon = ReDBLexicon::open(&db_path, 1024 * 1024).unwrap();
        assert_eq!(lexicon.n_entries().unwrap(), 2);
        assert_eq!(lexicon.entry_by_lemma("σοφία").unwrap().len(), 1);
        assert_eq!(lexicon.entry_by_lemma("漢字").unwrap().len(), 1);
        drop(lexicon);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_open_rejects_other_schema_versions() {
        let dir = std::env::temp_dir().join(format!(
            "ewe_test_redb_schema_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.redb");

        drop(ReDBLexicon::create(&db_path, 1024 * 1024).unwrap());
        drop(ReDBLexicon::open(&db_path, 1024 * 1024).unwrap());

        // Simulate a database from before versioning existed: no `schema` table at all.
        {
            let db = Database::create(&db_path).unwrap();
            let txn = db.begin_write().unwrap();
            txn.delete_table(SCHEMA).unwrap();
            txn.commit().unwrap();
        }
        match ReDBLexicon::open(&db_path, 1024 * 1024) {
            Err(LexiconError::SchemaVersionMismatch { found: 0, expected: SCHEMA_VERSION, .. }) => {}
            Err(e) => panic!("unexpected error {e}"),
            Ok(_) => panic!("opened a database with no schema version"),
        }

        std::fs::remove_dir_all(&dir).unwrap();
    }

    // Regression test for the "deprecations.csv doubles on every rebuild" bug:
    // `redb::Builder::create` opens with `.truncate(false)`, so calling `ReDBLexicon::create`
    // again on a path that already holds a populated database reused its existing tables
    // instead of starting empty. `entries`/`synsets` are keyed upserts so that was masked
    // there, but `deprecations_push` just appends records with no dedup, so
    // `open_lexicon_with_progress`'s stale-source rebuild (which calls `create` in place on the
    // real database file, not a fresh temp path) re-imported every `deprecations.csv` row on
    // top of what was already stored, doubling (tripling, ...) them on each rebuild.
    #[test]
    fn test_create_on_existing_populated_file_starts_empty() {
        let dir = std::env::temp_dir().join(format!(
            "ewe_test_redb_recreate_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.redb");

        {
            let mut lexicon = ReDBLexicon::create(&db_path, 1024 * 1024).unwrap();
            lexicon
                .deprecations_push(DeprecationRecord(
                    "ewn-1".to_string(),
                    "i1".to_string(),
                    "ewn-2".to_string(),
                    "i2".to_string(),
                    "reason".to_string(),
                ))
                .unwrap();
            assert_eq!(lexicon.deprecations_get().unwrap().len(), 1);
        }

        // Simulate a later "source is newer than the database" rebuild, which calls `create`
        // again on the same real database path rather than a fresh temp path.
        let mut rebuilt = ReDBLexicon::create(&db_path, 1024 * 1024).unwrap();
        assert_eq!(rebuilt.deprecations_get().unwrap().len(), 0);
        rebuilt
            .deprecations_push(DeprecationRecord(
                "ewn-1".to_string(),
                "i1".to_string(),
                "ewn-2".to_string(),
                "i2".to_string(),
                "reason".to_string(),
            ))
            .unwrap();
        assert_eq!(rebuilt.deprecations_get().unwrap().len(), 1);

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
