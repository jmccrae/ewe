//! WN-LMF XML import.
//!
//! Streams the document with `quick_xml`'s pull parser rather than building a DOM or using
//! `serde` over the whole document - OEWN's real `wn.xml` is ~89MB/107k synsets/136k entries,
//! too large to comfortably hold as a tree.
//!
//! The parse happens in two stages, both driven by a single forward read of the file:
//! 1. Every `LexicalEntry`/`Synset` is built directly into the internal model as it's read.
//!    Forward-direction relations (the ones our own writer emits as the primary direction, e.g.
//!    `hypernym`, `antonym`, `domain_topic`) apply immediately, since they only ever need the
//!    *currently open* entry/synset. Relations that need their *canonical* direction to differ
//!    from how they're written (e.g. a `<SynsetRelation relType="hyponym" .../>` needs to be
//!    stored as `hypernym` on the *other* synset, not on the one it's written on) are deferred
//!    into an in-memory list, since the synset/sense they actually need to be stored on may not
//!    have been parsed yet. This is the common case, not an edge case - our own exporter emits
//!    relations from both ends (`MemberSynset` computes every inverse field), so importing our
//!    own output exercises it constantly.
//!    `Synset/@members` references `LexicalEntry/@id`s, not lemmas, so resolving it requires
//!    every `LexicalEntry` to have already been seen - this assumes (as OEWN's real `wn.xml`
//!    does) that every `LexicalEntry` in the document precedes every `Synset`. A member id not
//!    yet known is dropped with a warning rather than silently producing a wrong member list.
//! 2. Once the whole document is read, the deferred list from step 1 is applied against the
//!    now-complete in-memory entries/synsets, everything is bulk-inserted into `lexicon`, and
//!    `finalize_bulk_load` (shared with YAML's `Lexicon::load`) resolves the remaining
//!    `UnresolvedSenseOrSynsetId` targets (domain_topic/domain_region/exemplifies/other) and
//!    rebuilds the reverse-link indexes - exactly as it does for a freshly YAML-loaded lexicon.
//!
//! `Sense`/`LexicalEntry`/`Synset` ids are decoded via [`super::ids`]; see that module's doc
//! comment for why this is safe for WN-LMF documents that don't use OEWN's particular id scheme.

use super::ids;
use super::{LexiconMetadata, XmlImportError};
use crate::rels::{SenseRelType, SynsetRelType, YamlSynsetRelType};
use crate::wordnet::lexicon::finalize_bulk_load;
use crate::wordnet::ScoredVec;
use crate::wordnet::{
    Entry, Example, Lexicon, PartOfSpeech, PosKey, Pronunciation, Sense, SenseId, SenseOrSynsetId,
    Synset, SynsetId, UnresolvedSenseOrSynsetId, ILIID,
};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Read};

type Result<T> = std::result::Result<T, XmlImportError>;

/// A synset relation collected while parsing whose canonical direction differs from how it was
/// written - not yet applied, since the synset it's stored on may not have been parsed yet.
struct PendingSynsetRel {
    /// The synset the canonical relation is stored *on*.
    apply_to: SynsetId,
    rel: YamlSynsetRelType,
    /// The synset the canonical relation points *at*.
    target: SynsetId,
    confidence: Option<f64>,
}

/// A sense relation collected while parsing whose canonical direction differs from how it was
/// written (`has_domain_topic`/`has_domain_region`/`is_exemplified_by` - see
/// `SenseRelType::to_canonical`) - not yet applied, since the sense it's stored on may not have
/// been parsed yet.
struct PendingSenseRel {
    /// The sense the canonical relation is stored *on* (the written relation's *target*).
    apply_to: SenseId,
    rel: SenseRelType,
    /// The sense the canonical relation points *at* (the written relation's *source*).
    target: SenseId,
    confidence: Option<f64>,
}

/// Everything accumulated during stage 1 that stage 2/3 needs. Bundled into one struct so the
/// parse functions below don't each take a dozen separate `&mut` parameters.
#[derive(Default)]
struct Accumulator {
    entries: Vec<(String, PosKey, Entry)>,
    entry_index: HashMap<(String, PosKey), usize>,
    sense_owner: HashMap<SenseId, (String, PosKey)>,
    entry_id_lookup: HashMap<String, (String, PosKey)>,
    homograph_counts: HashMap<(String, char), u32>,
    /// Lemmas of every sense targeting each synset, in document order - a fallback for
    /// `Synset/@members` on WN-LMF variants that don't use that attribute at all (it's not part
    /// of the schema; membership is always independently derivable from `Sense/@synset`). See
    /// `build_synset`.
    synset_members: HashMap<SynsetId, Vec<String>>,

    synsets: Vec<(String, SynsetId, Synset)>,
    synset_index: HashMap<SynsetId, usize>,

    pending_synset_rels: Vec<PendingSynsetRel>,
    pending_sense_rels: Vec<PendingSenseRel>,

    frames: Vec<(String, String)>,

    warned_rel_types: HashSet<String>,
}

/// Parses a WN-LMF XML document and bulk-populates `lexicon` from it, the same way
/// `Lexicon::load` bulk-populates one from a YAML source tree. Returns the populated lexicon
/// together with the `Lexicon` element's own metadata (id/label/language/...), since a caller
/// re-exporting or otherwise inspecting the imported project needs that alongside the data.
pub fn read_lexicon_xml<L: Lexicon, R: Read>(mut lexicon: L, reader: R) -> Result<(L, LexiconMetadata)> {
    // Deliberately not `trim_text(true)`: that trims *every* text node uniformly, which would
    // silently corrupt genuinely meaningful leading/trailing whitespace inside e.g. a
    // `Pronunciation` value (confirmed present in real OEWN data). Insignificant whitespace-only
    // text nodes between sibling elements are already ignored on their own, since nothing below
    // extracts text except while positioned inside a specific text-bearing element
    // (`read_text_until_end`).
    let mut xml = Reader::from_reader(BufReader::new(reader));
    let mut buf = Vec::new();

    let mut metadata: Option<LexiconMetadata> = None;
    let mut prefix = String::new();
    let mut acc = Accumulator::default();

    loop {
        let event = xml.read_event_into(&mut buf)?;
        match event {
            Event::Eof => break,
            Event::Start(e) if e.name().as_ref() == b"Lexicon" => {
                let m = parse_lexicon_metadata(&e)?;
                prefix = m.id_prefix.clone();
                metadata = Some(m);
            }
            Event::Start(e) if e.name().as_ref() == b"LexicalEntry" => {
                let entry_xml_id = require_attr(&e, "id", "LexicalEntry")?;
                let confidence = confidence_attr(&e)?;
                parse_lexical_entry(&mut xml, &mut buf, &prefix, entry_xml_id, confidence, &mut acc)?;
            }
            Event::Start(e) if e.name().as_ref() == b"Synset" => {
                let (lexname, id, mut synset) = build_synset(&e, &prefix, &acc.entry_id_lookup, &acc.synset_members)?;
                parse_synset_children(&mut xml, &mut buf, &prefix, &id, &mut synset, &mut acc)?;
                ensure_definition(&mut synset);
                acc.synset_index.insert(id.clone(), acc.synsets.len());
                acc.synsets.push((lexname, id, synset));
            }
            Event::Empty(e) if e.name().as_ref() == b"Synset" => {
                let (lexname, id, mut synset) = build_synset(&e, &prefix, &acc.entry_id_lookup, &acc.synset_members)?;
                ensure_definition(&mut synset);
                acc.synset_index.insert(id.clone(), acc.synsets.len());
                acc.synsets.push((lexname, id, synset));
            }
            Event::Empty(e) if e.name().as_ref() == b"SyntacticBehaviour" => {
                let id = require_attr(&e, "id", "SyntacticBehaviour")?;
                let frame = require_attr(&e, "subcategorizationFrame", "SyntacticBehaviour")?;
                acc.frames.push((id, frame));
            }
            _ => {}
        }
        buf.clear();
    }

    let metadata = metadata.ok_or_else(|| XmlImportError::Malformed("missing Lexicon element".to_string()))?;

    // An English lexicon's `ILIDefinition` normally just repeats the synset's own first
    // definition (the real OEWN release does exactly that, and the writer regenerates it), so
    // storing it would add a redundant line to every synset. Only a differing one is kept. For
    // any other language the definition isn't English, so an identical one is still a real value.
    if metadata.language == "en" {
        for (_, _, synset) in acc.synsets.iter_mut() {
            if synset.ili_definition.as_deref() == synset.definition.first().map(|d| d.as_str()) {
                synset.ili_definition = None;
            }
        }
    }

    // Stage 2: apply relations whose canonical direction differs from how they were written,
    // now that every synset/sense exists to apply them to. A target this document never
    // describes is a dangling reference in the source file itself - nothing to apply to, same
    // as `validate()` would report for a YAML source with a broken reference.
    for pending in acc.pending_synset_rels {
        if let Some(&idx) = acc.synset_index.get(&pending.apply_to) {
            acc.synsets[idx].2.insert_rel_scored(&pending.rel, &pending.target, pending.confidence);
        }
    }
    for pending in acc.pending_sense_rels {
        if let Some((lemma, pos)) = acc.sense_owner.get(&pending.apply_to).cloned() {
            if let Some(&idx) = acc.entry_index.get(&(lemma, pos)) {
                if let Some(sense) = acc.entries[idx].2.sense.iter_mut().find(|s| s.id == pending.apply_to) {
                    sense.add_rel(pending.rel.clone(), SenseOrSynsetId::Sense(pending.target.clone()));
                    sense.set_rel_confidence(&pending.rel, pending.target.as_str(), pending.confidence);
                }
            }
        }
    }

    // Stage 3: bulk-insert into the target lexicon (this also indexes sense_id -> (lemma, pos)
    // and the reverse-link maps incrementally; `finalize_bulk_load` below recomputes the
    // reverse-link maps wholesale regardless, so any partial state from these calls is
    // immaterial to the final result).
    for (lemma, pos, entry) in acc.entries {
        lexicon.insert_entry(lemma, pos, entry)?;
    }
    for (lexname, id, synset) in acc.synsets {
        lexicon.insert_synset(lexname, id, synset)?;
    }
    if !acc.frames.is_empty() {
        lexicon.frames_set(acc.frames)?;
    }

    finalize_bulk_load(&mut lexicon)?;

    Ok((lexicon, metadata))
}

fn attr(e: &BytesStart, name: &str) -> Result<Option<String>> {
    match e.try_get_attribute(name)? {
        Some(a) => Ok(Some(a.unescape_value()?.into_owned())),
        None => Ok(None),
    }
}

fn require_attr(e: &BytesStart, name: &str, elem: &str) -> Result<String> {
    attr(e, name)?.ok_or_else(|| XmlImportError::Malformed(format!("<{elem}> missing required @{name}")))
}

/// `@confidenceScore`, if present. A value that isn't a number is a malformed document rather
/// than something to silently drop.
fn confidence_attr(e: &BytesStart) -> Result<Option<f64>> {
    match attr(e, "confidenceScore")? {
        Some(s) => s.trim().parse::<f64>().map(Some).map_err(|_| {
            XmlImportError::Malformed(format!(
                "<{}> has a non-numeric @confidenceScore {s:?}",
                String::from_utf8_lossy(e.name().as_ref())
            ))
        }),
        None => Ok(None),
    }
}

fn parse_lexicon_metadata(e: &BytesStart) -> Result<LexiconMetadata> {
    Ok(LexiconMetadata {
        id_prefix: require_attr(e, "id", "Lexicon")?,
        label: attr(e, "label")?.unwrap_or_default(),
        language: attr(e, "language")?.unwrap_or_default(),
        email: attr(e, "email")?.filter(|s| !s.is_empty()),
        license: attr(e, "license")?.unwrap_or_default(),
        version: attr(e, "version")?.unwrap_or_default(),
        url: attr(e, "url")?.filter(|s| !s.is_empty()),
        citation: attr(e, "citation")?.filter(|s| !s.is_empty()),
        description: attr(e, "dc:description")?.filter(|s| !s.is_empty()),
        confidence: confidence_attr(e)?,
        lmf_version: Default::default(),
    })
}

/// The deprecated `t` is stored as `z`; other letters are kept as they are
fn canonical_pos_letter(c: char) -> char {
    PartOfSpeech::from_letter(c).map_or(c, |pos| pos.value().chars().next().unwrap_or(c))
}

/// `Synset/@lexfile` is an OEWN/ewe convention (used to split `entries.yaml` files by
/// lexicographer file), not something the WN-LMF schema itself requires - so a synset without
/// one is still a valid document. When it's missing, fall back to one lexfile per part of
/// speech rather than failing the import.
/// A `Synset` with zero definitions can't round-trip through YAML: `Synset::save` only emits
/// the `definition:` key when the list is non-empty, but the field has no `#[serde(default)]`,
/// so re-loading it fails with "missing field `definition`". A single empty string is already
/// the codebase's recognized way to represent "no definition yet" (see
/// `ValidationError::Definition`, which flags exactly this for a lexicographer to fill in), so
/// default to that instead of leaving synsets from `<Synset>` elements with no `<Definition>`
/// children (some WN-LMF resources - e.g. the Irish wordnet/LSG - have plenty of these)
/// unloadable.
fn ensure_definition(synset: &mut Synset) {
    if synset.definition.is_empty() {
        synset.definition.push(String::new());
    }
}

fn warn_once(warned: &mut HashSet<String>, message: String) {
    if warned.insert(message.clone()) {
        eprintln!("{message} (further occurrences of this message are suppressed)");
    }
}

fn parse_lexical_entry<R: Read>(
    xml: &mut Reader<BufReader<R>>,
    buf: &mut Vec<u8>,
    prefix: &str,
    entry_xml_id: String,
    confidence: Option<f64>,
    acc: &mut Accumulator,
) -> Result<()> {
    let mut lemma: Option<String> = None;
    let mut pos_letter: Option<char> = None;
    let mut reconstructed = false;
    let mut forms: Vec<String> = Vec::new();
    let mut pronunciations: Vec<Pronunciation> = Vec::new();
    let mut senses: Vec<Sense> = Vec::new();

    loop {
        match xml.read_event_into(buf)? {
            Event::End(e) if e.name().as_ref() == b"LexicalEntry" => break,
            Event::Eof => return Err(XmlImportError::Malformed("unexpected EOF inside <LexicalEntry>".to_string())),
            Event::Start(e) if e.name().as_ref() == b"Lemma" => {
                lemma = Some(require_attr(&e, "writtenForm", "Lemma")?);
                pos_letter = require_attr(&e, "partOfSpeech", "Lemma")?.chars().next().map(canonical_pos_letter);
                reconstructed = is_true(attr(&e, "reconstructed")?.as_deref());
                pronunciations = parse_pronunciations(xml, buf)?;
            }
            Event::Empty(e) if e.name().as_ref() == b"Lemma" => {
                lemma = Some(require_attr(&e, "writtenForm", "Lemma")?);
                pos_letter = require_attr(&e, "partOfSpeech", "Lemma")?.chars().next().map(canonical_pos_letter);
                reconstructed = is_true(attr(&e, "reconstructed")?.as_deref());
            }
            Event::Empty(e) if e.name().as_ref() == b"Form" => {
                forms.push(require_attr(&e, "writtenForm", "Form")?);
            }
            Event::Start(e) if e.name().as_ref() == b"Sense" => {
                let mut sense = build_sense(&e, prefix)?;
                parse_sense_relations(xml, buf, prefix, sense.id.clone(), &mut sense, acc)?;
                senses.push(sense);
            }
            Event::Empty(e) if e.name().as_ref() == b"Sense" => {
                senses.push(build_sense(&e, prefix)?);
            }
            _ => {}
        }
        buf.clear();
    }

    let lemma = lemma.ok_or_else(|| XmlImportError::Malformed("<LexicalEntry> missing <Lemma>".to_string()))?;
    let pos_letter = pos_letter.ok_or_else(|| XmlImportError::Malformed("<Lemma> missing @partOfSpeech".to_string()))?;

    // Successive LexicalEntry elements for the same (lemma, pos) are homographs - disambiguate
    // with a trailing counter ("n", "n2", "n3", ...), matching the convention YAML entries files
    // already use for this.
    let count = acc.homograph_counts.entry((lemma.clone(), pos_letter)).or_insert(0);
    let poskey = if *count == 0 {
        PosKey::new(pos_letter.to_string())
    } else {
        PosKey::new(format!("{}{}", pos_letter, *count + 1))
    };
    *count += 1;

    acc.entry_id_lookup.insert(entry_xml_id, (lemma.clone(), poskey.clone()));
    for sense in &senses {
        acc.sense_owner.insert(sense.id.clone(), (lemma.clone(), poskey.clone()));
        let members = acc.synset_members.entry(sense.synset.clone()).or_default();
        if !members.contains(&lemma) {
            members.push(lemma.clone());
        }
    }

    let entry = Entry {
        sense: senses,
        form: forms,
        pronunciation: pronunciations,
        confidence,
        reconstructed,
    };
    acc.entry_index.insert((lemma.clone(), poskey.clone()), acc.entries.len());
    acc.entries.push((lemma, poskey, entry));

    Ok(())
}

/// WN-LMF boolean attribute (`reconstructed="true"`).
fn is_true(v: Option<&str>) -> bool {
    matches!(v.map(|s| s.trim().to_ascii_lowercase()).as_deref(), Some("true") | Some("1"))
}

fn parse_pronunciations<R: Read>(xml: &mut Reader<BufReader<R>>, buf: &mut Vec<u8>) -> Result<Vec<Pronunciation>> {
    let mut out = Vec::new();
    loop {
        match xml.read_event_into(buf)? {
            Event::End(e) if e.name().as_ref() == b"Lemma" => break,
            Event::Eof => return Err(XmlImportError::Malformed("unexpected EOF inside <Lemma>".to_string())),
            Event::Start(e) if e.name().as_ref() == b"Pronunciation" => {
                let variety = attr(&e, "variety")?;
                let text = read_text_until_end(xml, buf, b"Pronunciation")?;
                out.push(Pronunciation { value: text, variety });
            }
            Event::Empty(e) if e.name().as_ref() == b"Pronunciation" => {
                let variety = attr(&e, "variety")?;
                out.push(Pronunciation {
                    value: String::new(),
                    variety,
                });
            }
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

fn build_sense(e: &BytesStart, prefix: &str) -> Result<Sense> {
    let sense_xml_id = require_attr(e, "id", "Sense")?;
    let synset_attr = require_attr(e, "synset", "Sense")?;
    let sense_id = SenseId::new(ids::unmap_sense_key(&sense_xml_id, prefix));
    let synset_id = SynsetId::new_owned(ids::strip_prefix_id(prefix, &synset_attr));
    let mut sense = Sense::new(sense_id, synset_id);
    if let Some(subcat) = attr(e, "subcat")? {
        sense.subcat = subcat.split_whitespace().map(str::to_string).collect();
    }
    sense.adjposition = attr(e, "adjposition")?;
    sense.confidence = confidence_attr(e)?;
    Ok(sense)
}

fn parse_sense_relations<R: Read>(
    xml: &mut Reader<BufReader<R>>,
    buf: &mut Vec<u8>,
    prefix: &str,
    own_sense_id: SenseId,
    sense: &mut Sense,
    acc: &mut Accumulator,
) -> Result<()> {
    loop {
        match xml.read_event_into(buf)? {
            Event::End(e) if e.name().as_ref() == b"Sense" => break,
            Event::Eof => return Err(XmlImportError::Malformed("unexpected EOF inside <Sense>".to_string())),
            Event::Empty(e) if e.name().as_ref() == b"SenseRelation" => {
                let rel_type_str = require_attr(&e, "relType", "SenseRelation")?;
                let target_attr = require_attr(&e, "target", "SenseRelation")?;
                let Some(rel) = SenseRelType::from(&rel_type_str) else {
                    warn_once(&mut acc.warned_rel_types, format!("Unrecognized SenseRelation relType {rel_type_str:?}"));
                    buf.clear();
                    continue;
                };
                let target_raw = ids::unmap_sense_key(&target_attr, prefix);
                let confidence = confidence_attr(&e)?;
                let allows_synset_target = rel.allows_synset_target();
                let (canonical_direction, canonical_rel) = rel.to_canonical();
                if canonical_direction {
                    if allows_synset_target {
                        add_ambiguous_sense_rel(sense, canonical_rel, target_raw, confidence);
                    } else {
                        sense.add_rel(canonical_rel.clone(), SenseOrSynsetId::Sense(SenseId::new(target_raw.clone())));
                        sense.set_rel_confidence(&canonical_rel, &target_raw, confidence);
                    }
                } else {
                    // The written relation's target becomes the canonical relation's source -
                    // that source may not have been parsed yet, so defer.
                    acc.pending_sense_rels.push(PendingSenseRel {
                        apply_to: SenseId::new(target_raw),
                        rel: canonical_rel,
                        target: own_sense_id.clone(),
                        confidence,
                    });
                }
            }
            _ => {}
        }
        buf.clear();
    }
    Ok(())
}

/// `domain_topic`/`domain_region`/`exemplifies`/`other` may target either a sense or a bare
/// synset - store as `Unresolved` exactly like a YAML-sourced sense does, so
/// `finalize_bulk_load`'s existing resolution pass classifies it against the fully-loaded
/// lexicon.
fn add_ambiguous_sense_rel(sense: &mut Sense, rel: SenseRelType, target_raw: String, confidence: Option<f64>) {
    let target = UnresolvedSenseOrSynsetId::Unresolved(target_raw);
    match rel {
        SenseRelType::DomainTopic => push_unique(&mut sense.domain_topic, target, confidence),
        SenseRelType::DomainRegion => push_unique(&mut sense.domain_region, target, confidence),
        SenseRelType::Exemplifies => push_unique(&mut sense.exemplifies, target, confidence),
        _ => push_unique(&mut sense.other, target, confidence),
    }
}

fn push_unique<T: PartialEq + AsRef<str>>(v: &mut ScoredVec<T>, item: T, confidence: Option<f64>) {
    if v.contains(&item) {
        v.set_confidence(item.as_ref(), confidence);
    } else {
        v.push_scored(item, confidence);
    }
}

fn build_synset(
    e: &BytesStart,
    prefix: &str,
    entry_id_lookup: &HashMap<String, (String, PosKey)>,
    synset_members: &HashMap<SynsetId, Vec<String>>,
) -> Result<(String, SynsetId, Synset)> {
    let id_attr = require_attr(e, "id", "Synset")?;
    let id = SynsetId::new_owned(ids::strip_prefix_id(prefix, &id_attr));
    let pos_attr = require_attr(e, "partOfSpeech", "Synset")?;
    let pos = PartOfSpeech::from_code(&pos_attr)
        .ok_or_else(|| XmlImportError::Malformed(format!("Synset {id_attr}: unrecognized partOfSpeech {pos_attr:?}")))?;
    let lexname = attr(e, "lexfile")?.unwrap_or_else(|| pos.default_lexname());

    let mut synset = Synset::new(pos);
    if let Some(ili) = attr(e, "ili")? {
        if ili != "in" {
            synset.ili = Some(ILIID::new(&ili));
        }
    }
    if let Some(members) = attr(e, "members")? {
        for member_id in members.split_whitespace() {
            match entry_id_lookup.get(member_id) {
                Some((lemma, _pos)) => synset.members.push(lemma.clone()),
                None => eprintln!(
                    "Synset {id_attr}: member {member_id:?} doesn't match any LexicalEntry seen so far - dropped \
                     (WN-LMF import assumes every LexicalEntry precedes every Synset in the document)"
                ),
            }
        }
    }
    // `@members` isn't part of the WN-LMF schema (some resources - e.g. the Irish
    // wordnet/LSG - never emit it at all), and even when a document does emit it, resolution
    // above can end up empty (e.g. every referenced id failed to match). Either way, synset
    // membership is always independently recoverable from which senses target this synset -
    // fall back to that rather than leaving `members` empty.
    if synset.members.is_empty() {
        if let Some(fallback) = synset_members.get(&id) {
            synset.members = fallback.clone();
        }
    }
    synset.source = attr(e, "dc:source")?;
    synset.confidence = confidence_attr(e)?;
    Ok((lexname, id, synset))
}

fn parse_synset_children<R: Read>(
    xml: &mut Reader<BufReader<R>>,
    buf: &mut Vec<u8>,
    prefix: &str,
    own_id: &SynsetId,
    synset: &mut Synset,
    acc: &mut Accumulator,
) -> Result<()> {
    loop {
        match xml.read_event_into(buf)? {
            Event::End(e) if e.name().as_ref() == b"Synset" => break,
            Event::Eof => return Err(XmlImportError::Malformed("unexpected EOF inside <Synset>".to_string())),
            Event::Start(e) if e.name().as_ref() == b"Definition" => {
                let confidence = confidence_attr(&e)?;
                let text = read_text_until_end(xml, buf, b"Definition")?;
                synset.definition.push_scored(text, confidence);
            }
            Event::Start(e) if e.name().as_ref() == b"ILIDefinition" => {
                let text = read_text_until_end(xml, buf, b"ILIDefinition")?;
                if !text.trim().is_empty() {
                    synset.ili_definition = Some(text);
                }
            }
            Event::Start(e) if e.name().as_ref() == b"Example" => {
                let source = attr(&e, "dc:source")?;
                let confidence = confidence_attr(&e)?;
                let offsets = attr(&e, "offsets")?;
                let text = read_text_until_end(xml, buf, b"Example")?;
                let mut example = Example::new(text, source);
                example.confidence = confidence;
                example.offsets = offsets;
                synset.example.push(example);
            }
            Event::Empty(e) if e.name().as_ref() == b"SynsetRelation" => {
                let rel_type_str = require_attr(&e, "relType", "SynsetRelation")?;
                let target_attr = require_attr(&e, "target", "SynsetRelation")?;
                let Some(rel) = SynsetRelType::from(&rel_type_str) else {
                    warn_once(&mut acc.warned_rel_types, format!("Unrecognized SynsetRelation relType {rel_type_str:?}"));
                    buf.clear();
                    continue;
                };
                let target_id = SynsetId::new_owned(ids::strip_prefix_id(prefix, &target_attr));
                let confidence = confidence_attr(&e)?;
                let (canonical_direction, canonical_rel) = rel.to_yaml();
                if canonical_direction {
                    synset.insert_rel_scored(&canonical_rel, &target_id, confidence);
                } else {
                    acc.pending_synset_rels.push(PendingSynsetRel {
                        apply_to: target_id,
                        rel: canonical_rel,
                        target: own_id.clone(),
                        confidence,
                    });
                }
            }
            _ => {}
        }
        buf.clear();
    }
    Ok(())
}

fn read_text_until_end<R: Read>(xml: &mut Reader<BufReader<R>>, buf: &mut Vec<u8>, end_tag: &[u8]) -> Result<String> {
    let mut text = String::new();
    loop {
        match xml.read_event_into(buf)? {
            Event::End(e) if e.name().as_ref() == end_tag => break,
            Event::Eof => return Err(XmlImportError::Malformed("unexpected EOF reading element text".to_string())),
            Event::Text(t) => text.push_str(&t.unescape()?),
            _ => {}
        }
        buf.clear();
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::writer::write_lexicon_xml;
    use crate::wordnet::entry::Entries;
    use crate::wordnet::synset::Synsets;
    use crate::wordnet::{LexiconHashMapBackend, UnresolvedSenseOrSynsetId};

    fn entry_for<L: Lexicon>(wn: &L, lemma: &str, pos: &PosKey) -> Entry {
        wn.entry_by_lemma_with_pos(lemma)
            .unwrap()
            .into_iter()
            .find(|(p, _)| p == pos)
            .unwrap_or_else(|| panic!("no entry for {lemma}/{pos}"))
            .1
            .into_owned()
    }

    /// WN-LMF has no equivalent of EWE's homograph `PosKey` suffix (`n`, `n-1`, `n2`, ...) - a
    /// `LexicalEntry` is just "this lemma, this part of speech", repeated as many times as there
    /// are homographs. So a re-imported document renumbers homograph entries from scratch in
    /// whatever order it encounters them, rather than preserving the original suffix strings
    /// (confirmed against the real source: e.g. "Re" is filed under `n-1`, not `n`/`n2`). The
    /// *grouping* of which senses belong to the same homograph entry is preserved exactly
    /// though, so match entries up by their sense id set instead of by the literal `PosKey`.
    fn entry_matching_senses<L: Lexicon>(wn: &L, lemma: &str, expected: &Entry) -> Entry {
        let expected_ids: std::collections::HashSet<&SenseId> =
            expected.sense.iter().map(|s| &s.id).collect();
        wn.entry_by_lemma_with_pos(lemma)
            .unwrap()
            .into_iter()
            .map(|(_, e)| e.into_owned())
            .find(|e| e.sense.iter().map(|s| &s.id).collect::<std::collections::HashSet<_>>() == expected_ids)
            .unwrap_or_else(|| panic!("no entry for {lemma} with matching senses {expected_ids:?}"))
    }

    /// A small hand-written WN-LMF document exercising: entries before synsets, a forward sense
    /// relation (antonym), an inverse synset relation (`hyponym`, written on the synset that
    /// comes *first* in the document, targeting one that's only defined *later* - so applying it
    /// genuinely needs the stage-2 deferred pass, not just in-place mutation), and a
    /// sense-or-synset-ambiguous relation (`domain_topic`) whose target is a bare synset id.
    const FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE LexicalResource SYSTEM "http://globalwordnet.github.io/schemas/WN-LMF-1.4.dtd">
<LexicalResource xmlns:dc="https://globalwordnet.github.io/schemas/dc/">
  <Lexicon id="test" label="Test Wordnet" language="en" email="test@example.com" license="https://creativecommons.org/licenses/by/4.0" version="1" url="https://example.com">
    <LexicalEntry id="test-dog-n">
      <Lemma writtenForm="dog" partOfSpeech="n"/>
      <Sense id="test-dog__1.05.00.." synset="test-00001740-n">
        <SenseRelation relType="antonym" target="test-cat__1.05.00.."/>
        <SenseRelation relType="domain_topic" target="test-00001741-n"/>
      </Sense>
    </LexicalEntry>
    <LexicalEntry id="test-cat-n">
      <Lemma writtenForm="cat" partOfSpeech="n"/>
      <Sense id="test-cat__1.05.00.." synset="test-00001741-n"/>
    </LexicalEntry>
    <Synset id="test-00001741-n" ili="in" partOfSpeech="n" members="test-cat-n" lexfile="noun.animal">
      <Definition language="en">a domestic feline</Definition>
      <SynsetRelation relType="hyponym" target="test-00001740-n"/>
    </Synset>
    <Synset id="test-00001740-n" ili="in" partOfSpeech="n" members="test-dog-n" lexfile="noun.animal">
      <Definition language="en">a domestic canine</Definition>
    </Synset>
  </Lexicon>
</LexicalResource>
"#;

    #[test]
    fn test_read_lexicon_xml_fixture() {
        let (wn, metadata) = read_lexicon_xml(LexiconHashMapBackend::new(), FIXTURE.as_bytes()).unwrap();

        assert_eq!(metadata.id_prefix, "test");
        assert_eq!(metadata.label, "Test Wordnet");
        assert_eq!(metadata.email.as_deref(), Some("test@example.com"));

        let dog_ss = wn.synset_by_id(&SynsetId::new("00001740-n")).unwrap().unwrap();
        assert_eq!(dog_ss.definition, vec!["a domestic canine".to_string()]);
        assert_eq!(dog_ss.members, vec!["dog".to_string()]);
        // The hyponym relation was written on 00001741 (parsed first) targeting 00001740
        // (parsed second) - its canonical form (hypernym, stored on the target) only lands here
        // via the stage-2 deferred pass.
        assert_eq!(dog_ss.hypernym, vec![SynsetId::new("00001741-n")]);

        let cat_ss = wn.synset_by_id(&SynsetId::new("00001741-n")).unwrap().unwrap();
        assert!(cat_ss.hypernym.is_empty());

        let dog_entry = entry_for(&wn, "dog", &PosKey::new("n"));
        let dog_sense = &dog_entry.sense[0];
        assert_eq!(dog_sense.id, SenseId::new("dog%1:05:00::"));
        assert_eq!(dog_sense.antonym, vec![SenseId::new("cat%1:05:00::")]);
        // Resolved by `finalize_bulk_load` from the raw "00001741-n" string into a definite
        // Synset variant, since that string names a real synset (not a sense) in this document.
        assert_eq!(
            dog_sense.domain_topic,
            vec![UnresolvedSenseOrSynsetId::Synset(SynsetId::new("00001741-n"))]
        );
    }

    /// `Synset/@lexfile` isn't part of the WN-LMF schema itself (see `PartOfSpeech::default_lexname`), so a
    /// document that omits it must still import cleanly, landing each synset in a fallback
    /// lexfile keyed by part of speech (including the noun/adjective-satellite split).
    const FIXTURE_NO_LEXFILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE LexicalResource SYSTEM "http://globalwordnet.github.io/schemas/WN-LMF-1.4.dtd">
<LexicalResource xmlns:dc="https://globalwordnet.github.io/schemas/dc/">
  <Lexicon id="test" label="Test Wordnet" language="en" email="test@example.com" license="https://creativecommons.org/licenses/by/4.0" version="1" url="https://example.com">
    <LexicalEntry id="test-dog-n">
      <Lemma writtenForm="dog" partOfSpeech="n"/>
      <Sense id="test-dog__1.05.00.." synset="test-00001740-n"/>
    </LexicalEntry>
    <LexicalEntry id="test-run-v">
      <Lemma writtenForm="run" partOfSpeech="v"/>
      <Sense id="test-run__2.38.00.." synset="test-00001741-v"/>
    </LexicalEntry>
    <LexicalEntry id="test-warm-s">
      <Lemma writtenForm="warm" partOfSpeech="s"/>
      <Sense id="test-warm__5.00.00.." synset="test-00001742-s"/>
    </LexicalEntry>
    <Synset id="test-00001740-n" ili="in" partOfSpeech="n" members="test-dog-n">
      <Definition language="en">a domestic canine</Definition>
    </Synset>
    <Synset id="test-00001741-v" ili="in" partOfSpeech="v" members="test-run-v">
      <Definition language="en">move fast</Definition>
    </Synset>
    <Synset id="test-00001742-s" ili="in" partOfSpeech="s" members="test-warm-s">
      <Definition language="en">not cold</Definition>
    </Synset>
  </Lexicon>
</LexicalResource>
"#;

    fn ili_definition_fixture(language: &str, ili_definition: &str) -> String {
        format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<LexicalResource xmlns:dc="https://globalwordnet.github.io/schemas/dc/">
  <Lexicon id="test" label="Test" language="{language}" email="a@b.c" license="https://creativecommons.org/licenses/by/4.0" version="1" url="https://example.com">
    <LexicalEntry id="test-dog-n">
      <Lemma writtenForm="dog" partOfSpeech="n"/>
      <Sense id="test-dog-n-1" synset="test-00001740-n"/>
    </LexicalEntry>
    <Synset id="test-00001740-n" ili="in" partOfSpeech="n" members="test-dog-n" lexfile="noun.animal">
      <Definition>a domestic canine</Definition>
      <ILIDefinition>{ili_definition}</ILIDefinition>
    </Synset>
  </Lexicon>
</LexicalResource>"#)
    }

    #[test]
    fn test_read_lexicon_xml_keeps_only_ili_definition_that_differs_in_english() {
        let id = SynsetId::new("00001740-n");
        let (wn, _) = read_lexicon_xml(LexiconHashMapBackend::new(),
            ili_definition_fixture("en", "a domestic canine").as_bytes()).unwrap();
        assert_eq!(wn.synset_by_id(&id).unwrap().unwrap().ili_definition, None);

        let (wn, _) = read_lexicon_xml(LexiconHashMapBackend::new(),
            ili_definition_fixture("en", "a tame dog").as_bytes()).unwrap();
        assert_eq!(wn.synset_by_id(&id).unwrap().unwrap().ili_definition.as_deref(), Some("a tame dog"));

        // Not English: an identical ILIDefinition is still the only English gloss there is.
        let (wn, _) = read_lexicon_xml(LexiconHashMapBackend::new(),
            ili_definition_fixture("fr", "a domestic canine").as_bytes()).unwrap();
        assert_eq!(wn.synset_by_id(&id).unwrap().unwrap().ili_definition.as_deref(), Some("a domestic canine"));
    }

    #[test]
    fn test_read_lexicon_xml_defaults_lexfile_by_part_of_speech_when_missing() {
        let (wn, _) = read_lexicon_xml(LexiconHashMapBackend::new(), FIXTURE_NO_LEXFILE.as_bytes()).unwrap();

        assert_eq!(
            wn.lex_name_for(&SynsetId::new("00001740-n")).unwrap().as_deref(),
            Some("noun.all")
        );
        assert_eq!(
            wn.lex_name_for(&SynsetId::new("00001741-v")).unwrap().as_deref(),
            Some("verb.all")
        );
        assert_eq!(
            wn.lex_name_for(&SynsetId::new("00001742-s")).unwrap().as_deref(),
            Some("adj.all")
        );
    }

    /// Some WN-LMF resources (e.g. the Irish wordnet/LSG) never emit `Synset/@members` or
    /// `<Definition>` at all - neither is required by the schema, membership is always
    /// independently derivable from `Sense/@synset`, and a missing definition is already the
    /// codebase's recognized "not filled in yet" state (see `ensure_definition`).
    const FIXTURE_NO_MEMBERS_OR_DEFINITION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE LexicalResource SYSTEM "http://globalwordnet.github.io/schemas/WN-LMF-1.4.dtd">
<LexicalResource xmlns:dc="https://globalwordnet.github.io/schemas/dc/">
  <Lexicon id="test" label="Test Wordnet" language="en" email="test@example.com" license="https://creativecommons.org/licenses/by/4.0" version="1" url="https://example.com">
    <LexicalEntry id="test-dog-n">
      <Lemma writtenForm="dog" partOfSpeech="n"/>
      <Sense id="test-dog__1.05.00.." synset="test-00001740-n"/>
    </LexicalEntry>
    <LexicalEntry id="test-hound-n">
      <Lemma writtenForm="hound" partOfSpeech="n"/>
      <Sense id="test-hound__1.05.00.." synset="test-00001740-n"/>
    </LexicalEntry>
    <Synset id="test-00001740-n" ili="in" partOfSpeech="n" lexfile="noun.animal"/>
  </Lexicon>
</LexicalResource>
"#;

    #[test]
    fn test_read_lexicon_xml_derives_members_from_senses_when_members_attr_missing() {
        let (wn, _) = read_lexicon_xml(LexiconHashMapBackend::new(), FIXTURE_NO_MEMBERS_OR_DEFINITION.as_bytes()).unwrap();

        let synset = wn.synset_by_id(&SynsetId::new("00001740-n")).unwrap().unwrap();
        assert_eq!(synset.members, vec!["dog".to_string(), "hound".to_string()]);
    }

    #[test]
    fn test_read_lexicon_xml_defaults_definition_to_empty_string_when_missing() {
        let (wn, _) = read_lexicon_xml(LexiconHashMapBackend::new(), FIXTURE_NO_MEMBERS_OR_DEFINITION.as_bytes()).unwrap();

        let synset = wn.synset_by_id(&SynsetId::new("00001740-n")).unwrap().unwrap();
        assert_eq!(synset.definition, vec!["".to_string()]);

        // The actual bug report: a synset with zero definitions couldn't be saved and reloaded
        // (`Synset::save` only emits the `definition:` key when non-empty, but the field has no
        // `#[serde(default)]`) - so round-trip it through a real save+load to confirm the fix
        // holds, not just that the in-memory value looks right.
        let dir = std::env::temp_dir().join(format!(
            "ewe_test_xml_import_empty_definition_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut bar = crate::progress::NullProgress;
        wn.save(&dir, &mut bar).unwrap();
        let reloaded = LexiconHashMapBackend::new().load(&dir, &mut bar).unwrap();
        let reloaded_synset = reloaded.synset_by_id(&SynsetId::new("00001740-n")).unwrap().unwrap();
        assert_eq!(reloaded_synset.definition, vec!["".to_string()]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_new_parts_of_speech_round_trip_in_lmf_1_5_and_fall_back_in_1_4() {
        use crate::wordnet::{Entry, LexiconMetadata as Meta, PartOfSpeech, Sense};
        use crate::wordnet::xml::{write_lexicon_xml_report, LmfVersion};

        let mut wn = LexiconHashMapBackend::new();
        let mut paris = Synset::new(PartOfSpeech::e);
        paris.definition.push("the capital of France".to_string());
        paris.members.push("Paris".to_string());
        wn.insert_synset("name.location".to_string(), SynsetId::new("00001740-e"), paris).unwrap();
        let mut entry = Entry::new();
        entry.sense.push(Sense::new(SenseId::new("paris%1:15:00::"), SynsetId::new("00001740-e")));
        wn.insert_entry("Paris".to_string(), PosKey::new("e"), entry).unwrap();

        let metadata = |lmf_version| Meta {
            lmf_version,
            confidence: None,
            id_prefix: "test".to_string(),
            label: "Test".to_string(),
            language: "en".to_string(),
            email: None,
            license: "https://creativecommons.org/licenses/by/4.0".to_string(),
            version: "1".to_string(),
            url: None,
            citation: None,
            description: None,
        };

        let xml = write_lexicon_xml(&wn, &metadata(LmfVersion::V1_5)).unwrap();
        let text = String::from_utf8(xml.clone()).unwrap();
        assert!(text.contains("partOfSpeech=\"e\""));
        let (reimported, _) = read_lexicon_xml(LexiconHashMapBackend::new(), xml.as_slice()).unwrap();
        let ss = reimported.synset_by_id(&SynsetId::new("00001740-e")).unwrap().unwrap();
        assert_eq!(ss.part_of_speech, PartOfSpeech::e);
        assert_eq!(entry_for(&reimported, "Paris", &PosKey::new("e")).sense.len(), 1);

        // WN-LMF 1.4 has no `e`: names are written as nouns, with a warning
        let out = write_lexicon_xml_report(&wn, &metadata(LmfVersion::V1_4)).unwrap();
        let text = String::from_utf8(out.bytes).unwrap();
        assert!(!text.contains("partOfSpeech=\"e\""));
        assert!(out.warnings.iter().any(|w| w.contains("1.5")));
    }

    #[test]
    fn test_write_then_read_round_trips_relations() {
        use crate::wordnet::{Entry, LexiconMetadata as Meta, PartOfSpeech, Sense};

        let mut wn = LexiconHashMapBackend::new();
        let mut dog = Synset::new(PartOfSpeech::n);
        dog.definition.push("a domestic canine".to_string());
        dog.members.push("dog".to_string());
        dog.hypernym.push(SynsetId::new("00001741-n"));
        wn.insert_synset("noun.animal".to_string(), SynsetId::new("00001740-n"), dog).unwrap();
        let mut animal = Synset::new(PartOfSpeech::n);
        animal.definition.push("a living creature".to_string());
        animal.members.push("animal".to_string());
        wn.insert_synset("noun.animal".to_string(), SynsetId::new("00001741-n"), animal).unwrap();
        let mut cat_ss = Synset::new(PartOfSpeech::n);
        cat_ss.definition.push("a domestic feline".to_string());
        cat_ss.members.push("cat".to_string());
        wn.insert_synset("noun.animal".to_string(), SynsetId::new("00001742-n"), cat_ss).unwrap();

        let mut dog_entry = Entry::new();
        let mut dog_sense = Sense::new(SenseId::new("dog%1:05:00::"), SynsetId::new("00001740-n"));
        dog_sense.antonym.push(SenseId::new("cat%1:05:00::"));
        dog_entry.sense.push(dog_sense);
        wn.insert_entry("dog".to_string(), PosKey::new("n"), dog_entry).unwrap();
        let mut cat_entry = Entry::new();
        cat_entry.sense.push(Sense::new(SenseId::new("cat%1:05:00::"), SynsetId::new("00001742-n")));
        wn.insert_entry("cat".to_string(), PosKey::new("n"), cat_entry).unwrap();
        let mut animal_entry = Entry::new();
        animal_entry.sense.push(Sense::new(SenseId::new("animal%1:03:00::"), SynsetId::new("00001741-n")));
        wn.insert_entry("animal".to_string(), PosKey::new("n"), animal_entry).unwrap();

        let metadata = Meta {
            lmf_version: Default::default(),
            confidence: None,
            id_prefix: "test".to_string(),
            label: "Test".to_string(),
            language: "en".to_string(),
            email: None,
            license: "https://creativecommons.org/licenses/by/4.0".to_string(),
            version: "1".to_string(),
            url: None,
            citation: None,
            description: None,
        };
        let xml = write_lexicon_xml(&wn, &metadata).unwrap();

        let (reimported, _) = read_lexicon_xml(LexiconHashMapBackend::new(), xml.as_slice()).unwrap();

        let dog_ss = reimported.synset_by_id(&SynsetId::new("00001740-n")).unwrap().unwrap();
        assert_eq!(dog_ss.hypernym, vec![SynsetId::new("00001741-n")]);
        let animal_ss = reimported.synset_by_id(&SynsetId::new("00001741-n")).unwrap().unwrap();
        // hyponym is the inverse of hypernym - our own writer emits it (computed via the
        // reverse-index), and re-importing it must land back on the *original* (00001740's
        // hypernym), not create a spurious extra one on 00001741 itself.
        assert!(animal_ss.hypernym.is_empty());

        let dog_entry = entry_for(&reimported, "dog", &PosKey::new("n"));
        assert_eq!(dog_entry.sense[0].antonym, vec![SenseId::new("cat%1:05:00::")]);
        // Unlike hypernym/hyponym, `MemberSynset` doesn't compute a reverse-index view for
        // antonym - the writer only ever emits what's literally stored on `Sense.antonym`, and
        // this fixture only set it on dog's sense. Cat legitimately has none, both before and
        // after the round trip.
        let cat_entry = entry_for(&reimported, "cat", &PosKey::new("n"));
        assert!(cat_entry.sense[0].antonym.is_empty());
    }

    /// A lexicon with a confidence on every element type that carries one, for the round-trip
    /// tests below.
    fn confidence_lexicon() -> LexiconHashMapBackend {
        use crate::wordnet::{Entry, Example, PartOfSpeech, Sense};

        let mut wn = LexiconHashMapBackend::new();
        let mut dog = Synset::new(PartOfSpeech::n);
        dog.confidence = Some(0.7);
        dog.definition.push_scored("a domestic canine".to_string(), Some(0.6));
        let mut example = Example::new("the dog barked".to_string(), Some("src".to_string()));
        example.confidence = Some(0.5);
        dog.example.push(example);
        dog.members.push("dog".to_string());
        dog.hypernym.push_scored(SynsetId::new("00001741-n"), Some(0.4));
        wn.insert_synset("noun.animal".to_string(), SynsetId::new("00001740-n"), dog).unwrap();
        let mut animal = Synset::new(PartOfSpeech::n);
        animal.definition.push("a living creature".to_string());
        animal.members.push("animal".to_string());
        wn.insert_synset("noun.animal".to_string(), SynsetId::new("00001741-n"), animal).unwrap();
        let mut cat_ss = Synset::new(PartOfSpeech::n);
        cat_ss.definition.push("a domestic feline".to_string());
        cat_ss.members.push("cat".to_string());
        wn.insert_synset("noun.animal".to_string(), SynsetId::new("00001742-n"), cat_ss).unwrap();

        let mut dog_entry = Entry::new();
        dog_entry.confidence = Some(0.9);
        let mut dog_sense = Sense::new(SenseId::new("dog%1:05:00::"), SynsetId::new("00001740-n"));
        dog_sense.confidence = Some(0.8);
        dog_sense.antonym.push_scored(SenseId::new("cat%1:05:00::"), Some(0.3));
        dog_entry.sense.push(dog_sense);
        wn.insert_entry("dog".to_string(), PosKey::new("n"), dog_entry).unwrap();
        let mut cat_entry = Entry::new();
        cat_entry.sense.push(Sense::new(SenseId::new("cat%1:05:00::"), SynsetId::new("00001742-n")));
        wn.insert_entry("cat".to_string(), PosKey::new("n"), cat_entry).unwrap();
        let mut animal_entry = Entry::new();
        animal_entry.sense.push(Sense::new(SenseId::new("animal%1:03:00::"), SynsetId::new("00001741-n")));
        wn.insert_entry("animal".to_string(), PosKey::new("n"), animal_entry).unwrap();
        crate::wordnet::lexicon::finalize_bulk_load(&mut wn).unwrap();
        wn
    }

    fn assert_confidences<L: Lexicon>(wn: &L) {
        let dog_ss = wn.synset_by_id(&SynsetId::new("00001740-n")).unwrap().unwrap();
        assert_eq!(dog_ss.confidence, Some(0.7));
        assert_eq!(dog_ss.definition.confidence("a domestic canine"), Some(0.6));
        assert_eq!(dog_ss.example[0].confidence, Some(0.5));
        assert_eq!(dog_ss.example[0].source.as_deref(), Some("src"));
        assert_eq!(dog_ss.hypernym.confidence("00001741-n"), Some(0.4));
        let dog_entry = entry_for(wn, "dog", &PosKey::new("n"));
        assert_eq!(dog_entry.confidence, Some(0.9));
        assert_eq!(dog_entry.sense[0].confidence, Some(0.8));
        assert_eq!(dog_entry.sense[0].antonym.confidence("cat%1:05:00::"), Some(0.3));
        // Unscored things stay unscored.
        let animal_ss = wn.synset_by_id(&SynsetId::new("00001741-n")).unwrap().unwrap();
        assert_eq!(animal_ss.confidence, None);
        assert_eq!(animal_ss.definition.confidence("a living creature"), None);
        assert_eq!(entry_for(wn, "cat", &PosKey::new("n")).confidence, None);
    }

    #[test]
    fn test_confidence_round_trips_through_xml() {
        use crate::wordnet::LexiconMetadata as Meta;

        let wn = confidence_lexicon();
        assert_confidences(&wn);
        let metadata = Meta {
            lmf_version: Default::default(),
            id_prefix: "test".to_string(),
            label: "Test".to_string(),
            language: "en".to_string(),
            email: None,
            license: "https://creativecommons.org/licenses/by/4.0".to_string(),
            version: "1".to_string(),
            url: None,
            citation: None,
            description: None,
            confidence: Some(0.95),
        };
        let xml = String::from_utf8(write_lexicon_xml(&wn, &metadata).unwrap()).unwrap();
        for attr in ["0.95", "0.9", "0.8", "0.7", "0.6", "0.5", "0.4", "0.3"] {
            assert!(xml.contains(&format!(r#"confidenceScore="{attr}""#)), "{attr} missing from:\n{xml}");
        }
        // The exported inverse (hyponym) carries the score of the hypernym it's derived from.
        assert!(xml.contains(r#"relType="hyponym" target="test-00001740-n" confidenceScore="0.4""#), "{xml}");

        let (reimported, reimported_metadata) =
            read_lexicon_xml(LexiconHashMapBackend::new(), xml.as_bytes()).unwrap();
        assert_eq!(reimported_metadata.confidence, Some(0.95));
        assert_confidences(&reimported);
    }

    #[test]
    fn test_confidence_round_trips_through_yaml() {
        let wn = confidence_lexicon();
        let dir = std::env::temp_dir().join(format!(
            "ewe_test_confidence_yaml_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut bar = crate::progress::NullProgress;
        wn.save(&dir, &mut bar).unwrap();
        let synsets_yaml = std::fs::read_to_string(dir.join("noun.animal.yaml")).unwrap();
        assert!(synsets_yaml.contains("  confidence: 0.7\n  definition:\n  - confidence: 0.6\n    text: a domestic canine"),
            "{synsets_yaml}");
        assert!(synsets_yaml.contains("  hypernym:\n  - confidence: 0.4\n    target: 00001741-n"), "{synsets_yaml}");
        let reloaded = LexiconHashMapBackend::new().load(&dir, &mut bar).unwrap();
        assert_confidences(&reloaded);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(feature = "redb")]
    #[test]
    fn test_confidence_round_trips_through_redb() {
        use crate::wordnet::ReDBLexicon;

        let wn = confidence_lexicon();
        let dir = std::env::temp_dir().join(format!(
            "ewe_test_confidence_redb_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut bar = crate::progress::NullProgress;
        wn.save(&dir, &mut bar).unwrap();
        let db_path = dir.join("test.redb");
        {
            let db = ReDBLexicon::create(&db_path, 1024 * 1024).unwrap();
            let db = db.load(&dir, &mut bar).unwrap();
            assert_confidences(&db);
        }
        let reopened = ReDBLexicon::open(&db_path, 1024 * 1024).unwrap();
        assert_confidences(&reopened);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Imports the real, locally-decompressed OEWN release XML and sanity-checks the result -
    /// well-formed data, counts in the right ballpark, and a spot-checked known entry. Needs
    /// `globalwordnet/english-wordnet` checked out with `english-wordnet-2025.xml.gz` gunzipped
    /// to a sibling `english-wordnet-2025.xml` (`gunzip -k english-wordnet-2025.xml.gz`, per
    /// that repo's own `RELEASING.md`); `#[ignore]`d since CI won't have that checkout.
    #[test]
    #[ignore]
    fn test_read_lexicon_xml_against_real_oewn_release() {
        use std::fs::File;

        let path = "/home/jmccrae/projects/globalwordnet/english-wordnet/english-wordnet-2025.xml";
        let file = File::open(path).unwrap();
        let (wn, metadata) = read_lexicon_xml(LexiconHashMapBackend::new(), file).unwrap();

        assert_eq!(metadata.id_prefix, "oewn");
        assert_eq!(metadata.version, "2025");

        let n_entries = wn.n_entries().unwrap();
        let n_synsets = wn.n_synsets().unwrap();
        assert!(n_entries > 100_000, "expected >100k entries, got {n_entries}");
        assert!(n_synsets > 90_000, "expected >90k synsets, got {n_synsets}");

        // Spot-check a known entry: exact sense key recovery proves `ids::unmap_sense_key`
        // correctly inverts the real OEWN escaping, not just the synthetic cases above.
        let entry = entry_for(&wn, ".22-caliber", &PosKey::new("a"));
        assert_eq!(entry.sense[0].id, SenseId::new(".22-caliber%3:01:00::"));

        let dog_ss = wn.synset_by_id(&SynsetId::new("02086723-n")).unwrap();
        assert!(dog_ss.is_some(), "expected the canonical dog synset to be present");
    }

    /// Exports the real, locally-decompressed OEWN release XML via YAML load, then round-trips
    /// it: import -> export -> re-import, asserting the twice-imported model matches the
    /// once-imported one. This validates `ids.rs`'s encode/decode pair is a true inverse and
    /// that the writer/reader's canonical-direction handling agree with each other, without
    /// needing to match OEWN's own writer byte-for-byte.
    #[test]
    #[ignore]
    fn test_export_then_reimport_matches_original_import() {
        use std::fs::File;

        let path = "/home/jmccrae/projects/globalwordnet/english-wordnet/english-wordnet-2025.xml";
        let file = File::open(path).unwrap();
        let (wn, metadata) = read_lexicon_xml(LexiconHashMapBackend::new(), file).unwrap();

        let xml = write_lexicon_xml(&wn, &metadata).unwrap();
        let (reimported, _) = read_lexicon_xml(LexiconHashMapBackend::new(), xml.as_slice()).unwrap();

        assert_eq!(wn.n_entries().unwrap(), reimported.n_entries().unwrap());
        assert_eq!(wn.n_synsets().unwrap(), reimported.n_synsets().unwrap());
        assert_eq!(wn.n_senses().unwrap(), reimported.n_senses().unwrap());

        let dog_ss_before = wn.synset_by_id(&SynsetId::new("02086723-n")).unwrap().unwrap();
        let dog_ss_after = reimported.synset_by_id(&SynsetId::new("02086723-n")).unwrap().unwrap();
        assert_eq!(dog_ss_before.definition, dog_ss_after.definition);
        assert_eq!(dog_ss_before.members, dog_ss_after.members);
        assert_eq!(dog_ss_before.hypernym, dog_ss_after.hypernym);
        assert_eq!(dog_ss_before.meronym, dog_ss_after.meronym);
        // hyponym is inverse-only (computed, not a `Synset` field) - compare it via the
        // resolved `MemberSynset` view instead, which is where the writer itself reads it from.
        let dog_ms_before = wn.get_member_synset(&SynsetId::new("02086723-n")).unwrap();
        let dog_ms_after = reimported.get_member_synset(&SynsetId::new("02086723-n")).unwrap();
        assert_eq!(dog_ms_before.hyponym.len(), dog_ms_after.hyponym.len());
    }

    /// Compares every field the XML writer actually emits for one synset. `wikidata`/`source`
    /// aren't part of WN-LMF's core schema and were never emitted by the exporter this was moved
    /// from (a pre-existing gap, not something introduced by this module) - blanked out here
    /// rather than compared.
    fn assert_synset_round_trips(id: &SynsetId, ground_truth: &Synset, reimported: &Synset) {
        let mut normalized_truth = ground_truth.clone();
        // wikidata isn't part of WN-LMF's core schema and was never emitted by the exporter
        // this was moved from (a pre-existing gap, not something introduced by this module).
        normalized_truth.wikidata = Vec::new();
        assert_eq!(&normalized_truth, reimported, "synset {id} mismatch after XML round trip");
    }

    /// Compares every `Sense` field the XML writer actually emits a `SenseRelation`/attribute
    /// for. `domain_topic`/`domain_region`/`other` are real fields on `Sense` but
    /// `writer.rs`'s `sense_relations_xml` never emits them at the sense level (only at the
    /// synset level, under different field names) - a pre-existing gap carried over unchanged
    /// from the original exporter. `sent` is a YAML-only extension with no WN-LMF equivalent at
    /// all; `subcat`/`adjposition`/`also`/`similar`/`exemplifies` *are* covered.
    fn assert_sense_round_trips(entry_lemma: &str, ground_truth: &Sense, reimported: &Sense) {
        macro_rules! field {
            ($f:ident) => {
                assert_eq!(
                    ground_truth.$f,
                    reimported.$f,
                    "{entry_lemma}: sense {} field `{}` mismatch after XML round trip",
                    ground_truth.id,
                    stringify!($f)
                );
            };
        }
        field!(id);
        field!(synset);
        field!(subcat);
        field!(adjposition);
        field!(antonym);
        field!(also);
        field!(similar);
        field!(participle);
        field!(pertainym);
        field!(derivation);
        field!(exemplifies);
        field!(agent);
        field!(material);
        field!(event);
        field!(instrument);
        field!(location);
        field!(by_means_of);
        field!(undergoer);
        field!(property);
        field!(result);
        field!(state);
        field!(uses);
        field!(destination);
        field!(body_part);
        field!(vehicle);
    }

    /// The strongest validation available: load the real OEWN YAML source directly (the ground
    /// truth `Lexicon::load` already has its own extensive test coverage against), export it to
    /// XML, and re-import that XML - then compare *every* synset and *every* sense against the
    /// YAML-loaded original, not just against another XML import. This is what actually proves
    /// XML import/export preserves the source data, rather than just proving the two directions
    /// are self-consistent with each other (which a shared bug in both could still pass).
    #[test]
    fn test_citation_and_description_round_trip() {
        use crate::wordnet::LexiconMetadata as Meta;

        let mut metadata = Meta {
            id_prefix: "test".to_string(),
            label: "Test".to_string(),
            language: "en".to_string(),
            email: None,
            license: "https://creativecommons.org/licenses/by/4.0".to_string(),
            version: "1".to_string(),
            url: None,
            citation: Some("A. Author & B. Author (2019). \"A Title\" <https://example.com>".to_string()),
            description: Some("A wordnet for testing".to_string()),
            confidence: None,
            lmf_version: Default::default(),
        };
        let wn = LexiconHashMapBackend::new();
        let xml = write_lexicon_xml(&wn, &metadata).unwrap();
        let (_, read) = read_lexicon_xml(LexiconHashMapBackend::new(), xml.as_slice()).unwrap();
        assert_eq!(read.citation, metadata.citation);
        assert_eq!(read.description, metadata.description);

        // Neither attribute is written when it is not given
        metadata.citation = None;
        metadata.description = None;
        let xml = String::from_utf8(write_lexicon_xml(&wn, &metadata).unwrap()).unwrap();
        assert!(!xml.contains("citation="), "{xml}");
        assert!(!xml.contains("dc:description="), "{xml}");
    }

    /// Needs the same local OEWN checkout as the other real-data tests in this module.
    #[test]
    #[ignore]
    fn test_yaml_ground_truth_matches_xml_round_trip() {
        use crate::progress::NullProgress;

        let yaml_path = "/home/jmccrae/projects/globalwordnet/english-wordnet/src/yaml/";
        let ground_truth = LexiconHashMapBackend::new().load(yaml_path, &mut NullProgress).unwrap();

        let metadata = LexiconMetadata {
            confidence: None,
            lmf_version: Default::default(),
            id_prefix: "oewn".to_string(),
            label: "Open English Wordnet".to_string(),
            language: "en".to_string(),
            email: None,
            license: "https://creativecommons.org/licenses/by/4.0".to_string(),
            version: "2025".to_string(),
            url: None,
            citation: None,
            description: None,
        };
        let xml = write_lexicon_xml(&ground_truth, &metadata).unwrap();
        let (reimported, _) = read_lexicon_xml(LexiconHashMapBackend::new(), xml.as_slice()).unwrap();

        assert_eq!(ground_truth.n_entries().unwrap(), reimported.n_entries().unwrap());
        assert_eq!(ground_truth.n_synsets().unwrap(), reimported.n_synsets().unwrap());
        assert_eq!(ground_truth.n_senses().unwrap(), reimported.n_senses().unwrap());
        assert_eq!(
            ground_truth.frames_get().unwrap().into_owned(),
            reimported.frames_get().unwrap().into_owned(),
            "subcategorization frame table mismatch after XML round trip"
        );

        let mut synsets_compared = 0usize;
        for lexfile in ground_truth.synsets_iter().unwrap() {
            let (lexname, synsets) = lexfile.unwrap();
            for entry in synsets.iter().unwrap() {
                let (id, synset) = entry.unwrap();
                let reimported_synset = reimported
                    .synset_by_id(&id)
                    .unwrap()
                    .unwrap_or_else(|| panic!("synset {id} missing after XML round trip"));
                assert_synset_round_trips(&id, &synset, &reimported_synset);
                assert_eq!(
                    reimported.lex_name_for(&id).unwrap().as_deref(),
                    Some(lexname.as_str()),
                    "lexfile mismatch for synset {id}"
                );
                synsets_compared += 1;
            }
        }
        assert_eq!(synsets_compared, ground_truth.n_synsets().unwrap());

        let mut entries_compared = 0usize;
        for bucket in ground_truth.entries_iter().unwrap() {
            let (_, entries) = bucket.unwrap();
            for entry in entries.entries().unwrap() {
                let (lemma, pos, ground_entry) = entry.unwrap();
                let reimported_entry = entry_matching_senses(&reimported, &lemma, &ground_entry);
                assert_eq!(
                    ground_entry.form, reimported_entry.form,
                    "{lemma}/{pos}: form mismatch after XML round trip"
                );
                assert_eq!(
                    ground_entry.pronunciation, reimported_entry.pronunciation,
                    "{lemma}/{pos}: pronunciation mismatch after XML round trip"
                );
                assert_eq!(
                    ground_entry.sense.len(), reimported_entry.sense.len(),
                    "{lemma}/{pos}: sense count mismatch after XML round trip"
                );
                let mut reimported_by_id: HashMap<SenseId, Sense> = reimported_entry
                    .sense
                    .into_iter()
                    .map(|s| (s.id.clone(), s))
                    .collect();
                for ground_sense in &ground_entry.sense {
                    let reimported_sense = reimported_by_id.remove(&ground_sense.id).unwrap_or_else(|| {
                        panic!("{lemma}/{pos}: sense {} missing after XML round trip", ground_sense.id)
                    });
                    assert_sense_round_trips(&lemma, ground_sense, &reimported_sense);
                }
                entries_compared += 1;
            }
        }
        assert_eq!(entries_compared, ground_truth.n_entries().unwrap());
    }

    #[test]
    fn test_reconstructed_round_trip() {
        use super::super::{LmfVersion, writer::write_lexicon_xml_report};
        use crate::wordnet::{Entry, LexiconMetadata as Meta, PartOfSpeech, Sense};
        let mut wn = LexiconHashMapBackend::new();
        let mut synset = Synset::new(PartOfSpeech::n);
        synset.members.push("dog".to_string());
        synset.definition.push("d".to_string());
        wn.insert_synset("noun.animal".to_string(), SynsetId::new("00001740-n"), synset).unwrap();
        let mut entry = Entry::new();
        entry.reconstructed = true;
        entry.sense.push(Sense::new(SenseId::new("dog%1:05:00::"), SynsetId::new("00001740-n")));
        wn.insert_entry("dog".to_string(), PosKey::new("n"), entry).unwrap();
        let metadata = Meta {
            lmf_version: LmfVersion::V1_5,
            confidence: None,
            id_prefix: "test".to_string(),
            label: "Test".to_string(),
            language: "en".to_string(),
            email: None,
            license: "l".to_string(),
            version: "1".to_string(),
            url: None,
            citation: None,
            description: None,
        };
        let xml = write_lexicon_xml_report(&wn, &metadata).unwrap().bytes;
        let (back, _) = read_lexicon_xml(LexiconHashMapBackend::new(), xml.as_slice()).unwrap();
        let e = back.entry_by_lemma_with_pos("dog").unwrap();
        assert!(e[0].1.reconstructed);
    }
}
