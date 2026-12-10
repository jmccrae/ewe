//! WN-LMF XML export.
//!
//! [`write_lexicon_xml`] produces a whole-lexicon, self-contained document: every relation
//! target is itself a synset/sense described in the same document, so it validates against
//! strict `IDREF` typing. [`write_lexicon_xml_subset`] is the lower-level building block it's
//! implemented on top of, and is also exposed directly for callers (e.g. `ewe_dioxus`'s
//! per-synset/per-lemma web routes) that intentionally export less than the whole lexicon; such
//! a subset is *not* guaranteed self-contained (a relation may point at a synset/sense outside
//! the subset), so `SenseRelation` targets outside the given synsets are silently omitted (there
//! is no way to construct a target's `Sense/@id` - it's derived from the target's real sense key,
//! not just its lemma/pos/synset - without the target's `MemberSynset` in hand), while
//! `SynsetRelation` targets are always emitted regardless (a `Synset/@id` is just `{prefix}-{id}`,
//! so it doesn't need the target to be present to be constructed - this mirrors how the RDF
//! export links to synsets it doesn't itself describe).
//!
//! `LexicalEntry` and `Synset` elements are sorted by their own `@id` string, and
//! `SyntacticBehaviour` elements (the subcategorization-frame table) come last - matching the
//! real OEWN release's layout, confirmed by inspecting it directly, rather than following
//! whatever order a `Lexicon` backend happens to iterate synsets/entries in (a `HashMap`-backed
//! one has no defined order at all).

use super::ids;
use super::{LexiconMetadata, LmfVersion, XmlExportError, XmlOutput};
use crate::wordnet::util::format_confidence;
use crate::wordnet::entry::Entries;
use crate::wordnet::synset_members::Member;
use crate::wordnet::{Lexicon, MemberSynset, PosKey, Pronunciation, SenseId, SynsetId, Synsets};
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::Writer;
use std::collections::{BTreeMap, HashMap};

type Result<T> = std::result::Result<T, XmlExportError>;

/// Key identifying a sense within a synset by (lemma, pos, synset) - the information a
/// `SenseRelation`'s target carries - so an actual target sense id can be looked up.
type SenseKeyLookup = HashMap<(String, PosKey, SynsetId), SenseId>;

/// Finds the id of the sense of `lemma` (with part of speech `pos`) in `synset`, if the export
/// contains it - the information a `SenseRelation` target carries.
trait SenseIdLookup {
    fn sense_id(&self, lemma: &str, pos: &PosKey, synset: &SynsetId) -> Result<Option<SenseId>>;
}

impl SenseIdLookup for SenseKeyLookup {
    fn sense_id(&self, lemma: &str, pos: &PosKey, synset: &SynsetId) -> Result<Option<SenseId>> {
        Ok(self.get(&(lemma.to_string(), pos.clone(), synset.clone())).cloned())
    }
}

/// Looks senses up in the lexicon itself, so no table of every sense has to be built
struct LexiconSenseLookup<'a, L: Lexicon>(&'a L);

impl<L: Lexicon> SenseIdLookup for LexiconSenseLookup<'_, L> {
    fn sense_id(&self, lemma: &str, pos: &PosKey, synset: &SynsetId) -> Result<Option<SenseId>> {
        // As in the whole-lexicon table: the synset has to list the lemma as a member
        match self.0.synset_by_id(synset)? {
            Some(ss) if ss.members.iter().any(|m| m == lemma) => {}
            _ => return Ok(None),
        }
        for (entry_pos, entry) in self.0.entries_for_synset(lemma, synset)? {
            if &entry_pos == pos {
                return Ok(entry.sense.iter().rev().find(|s| &s.synset == synset).map(|s| s.id.clone()));
            }
        }
        Ok(None)
    }
}

/// Export every synset in `wn` as a single self-contained WN-LMF document.
pub fn write_lexicon_xml<L: Lexicon>(wn: &L, metadata: &LexiconMetadata) -> Result<Vec<u8>> {
    Ok(write_lexicon_xml_report(wn, metadata)?.bytes)
}

/// As [`write_lexicon_xml`], also returning warnings about data the target
/// [`LexiconMetadata::lmf_version`] could not represent.
pub fn write_lexicon_xml_report<L: Lexicon>(wn: &L, metadata: &LexiconMetadata) -> Result<XmlOutput> {
    let mut synsets = Vec::new();
    for lexfile in wn.synsets_iter()? {
        let (_, syns) = lexfile?;
        for entry in syns.iter()? {
            let (id, synset) = entry?;
            synsets.push(MemberSynset::from_synset(&id, synset.into_owned(), wn)?);
        }
    }
    let frames = wn.frames_get()?;

    // The order senses appear within one LexicalEntry is semantically meaningful (roughly
    // frequency/primacy rank) and is carried entirely by each `Entry.sense` Vec's own order -
    // confirmed against the real release, whose Sense-element order matches the source YAML's
    // declaration order exactly. `MemberSynset`-based reconstruction below has no way to see
    // that (it only knows, per synset, which senses belong to it), so record each sense's rank
    // within its own entry up front and use it to sort at write time.
    let mut sense_rank: HashMap<SenseId, usize> = HashMap::new();
    for bucket in wn.entries_iter()? {
        let (_, entries) = bucket?;
        for entry in entries.entries()? {
            let (_, _, entry) = entry?;
            for (rank, sense) in entry.sense.iter().enumerate() {
                sense_rank.insert(sense.id.clone(), rank);
            }
        }
    }

    write_lexicon_xml_subset_report(&synsets, metadata, &frames, &sense_rank)
}

struct EntryAcc<'a> {
    representative: &'a Member,
    senses: Vec<(&'a MemberSynset, &'a Member)>,
}

/// Export every synset in `wn` as a single self-contained WN-LMF document, straight to `out`,
/// returning the warnings (see [`write_lexicon_xml_report`]). The document is the same, but
/// nothing proportional to the size of the lexicon is held except the sorted ids of its entries
/// and synsets: each element is built from the lexicon, written, and dropped. Use this for
/// lexicons too large for [`write_lexicon_xml_report`].
/// The order [`write_lexicon_xml_to`] writes the entries and synsets in
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlOrder {
    /// Sorted by `@id`, as [`write_lexicon_xml_report`] does. Holds every id in memory.
    ById,
    /// As they are stored (entries by lemma, synsets by lexfile and then id). Holds nothing, so
    /// it is the one to use for a lexicon too big for memory.
    Storage,
}

pub fn write_lexicon_xml_to<L: Lexicon, W: std::io::Write>(
    wn: &L,
    metadata: &LexiconMetadata,
    out: W,
    order: XmlOrder,
) -> Result<Vec<String>> {
    let version = metadata.lmf_version;
    let prefix = metadata.id_prefix.as_str();
    let frames = wn.frames_get()?;

    // `ById`: entries and synsets are written sorted by their own `@id` (see the module doc
    // comment), which needs all of those ids in memory (tens of millions for a big names set).
    let mut entry_keys: Vec<(String, String, PosKey)> = Vec::new();
    let mut synset_ids: Vec<SynsetId> = Vec::new();
    if order == XmlOrder::ById {
        for bucket in wn.entries_iter()? {
            let (_, bucket) = bucket?;
            for e in bucket.entries()? {
                let (lemma, pos, entry) = e?;
                if !entry.sense.is_empty() {
                    entry_keys.push((ids::entry_xml_id(prefix, &lemma, &pos), lemma, pos));
                }
            }
        }
        entry_keys.sort_by(|a, b| a.0.cmp(&b.0));
        for lexfile in wn.synsets_iter()? {
            let (_, syns) = lexfile?;
            for s in syns.iter()? {
                synset_ids.push(s?.0);
            }
        }
        synset_ids.sort();
    }

    let mut writer = Writer::new_with_indent(out, b' ', 2);
    write_document_start(&mut writer, metadata)?;

    let lookup = LexiconSenseLookup(wn);
    let mut n_reconstructed = 0usize;
    let mut n_collocations = 0usize;
    // Writes one lexical entry; false if it has no sense that belongs to it
    let mut write_entry = |writer: &mut Writer<W>, lemma: &str, pos: &PosKey, entry: &crate::wordnet::Entry| -> Result<bool> {
        // A sense is part of the entry if its synset lists the lemma as a member
        let mut synsets: Vec<MemberSynset> = Vec::new();
        let mut member_index: Vec<usize> = Vec::new();
        for sense in entry.sense.iter() {
            let Some(synset) = wn.synset_by_id(&sense.synset)? else { continue };
            let member_synset = MemberSynset::for_sense(
                &sense.synset, synset.into_owned(), wn, lemma, pos, entry, sense,
            )?;
            if let Some(i) = member_synset.members.iter().position(|m| m.sense.id == sense.id) {
                synsets.push(member_synset);
                member_index.push(i);
            }
        }
        let Some(first) = synsets.first() else { return Ok(false) };
        let representative = &first.members[member_index[0]];
        n_collocations += synsets.iter().map(|s| s.collocation.len()).sum::<usize>();
        if representative.reconstructed {
            n_reconstructed += 1;
        }
        let acc = EntryAcc {
            representative,
            senses: synsets.iter().zip(&member_index).map(|(s, i)| (s, &s.members[*i])).collect(),
        };
        write_lexical_entry(writer, prefix, lemma, pos, &acc, &lookup, version)?;
        Ok(true)
    };
    match order {
        XmlOrder::ById => {
            for (_, lemma, pos) in &entry_keys {
                let entries = wn.entry_by_lemma_with_pos(lemma)?;
                let Some((_, entry)) = entries.iter().find(|(p, _)| p == pos) else { continue };
                write_entry(&mut writer, lemma, pos, entry)?;
            }
        }
        XmlOrder::Storage => {
            // The sections in key order, so the output does not depend on how they are kept
            let mut keys: Vec<char> = Vec::new();
            for bucket in wn.entries_iter()? {
                keys.push(bucket?.0);
            }
            keys.sort();
            for key in keys {
                let Some(bucket) = wn.entries_get(key)? else { continue };
                for e in bucket.entries()? {
                    let (lemma, pos, entry) = e?;
                    write_entry(&mut writer, &lemma, &pos, &entry)?;
                }
            }
        }
    }

    let mut n_new_pos = 0usize;
    let mut n_offsets = 0usize;
    let mut write_one_synset = |writer: &mut Writer<W>, id: &SynsetId, synset: crate::wordnet::Synset| -> Result<()> {
        let member_synset = MemberSynset::from_synset(id, synset, wn)?;
        if member_synset.part_of_speech.is_new_in_lmf_1_5() {
            n_new_pos += 1;
        }
        n_offsets += count_offsets(&member_synset);
        write_synset(writer, prefix, &member_synset, &metadata.language, version)
    };
    match order {
        XmlOrder::ById => {
            for id in &synset_ids {
                let Some(synset) = wn.synset_by_id(id)? else { continue };
                write_one_synset(&mut writer, id, synset.into_owned())?;
            }
        }
        XmlOrder::Storage => {
            // The lexfiles in name order, so the output does not depend on how they are kept
            let mut lexfiles: Vec<String> = Vec::new();
            for lexfile in wn.synsets_iter()? {
                lexfiles.push(lexfile?.0.clone());
            }
            lexfiles.sort();
            for lexfile in lexfiles {
                let Some(syns) = wn.synsets_get(&lexfile)? else { continue };
                for s in syns.iter()? {
                    let (id, synset) = s?;
                    write_one_synset(&mut writer, &id, synset.into_owned())?;
                }
            }
        }
    }
    write_document_end(&mut writer, &frames)?;
    writer.into_inner().flush().map_err(quick_xml::Error::from)?;

    let mut warnings = Vec::new();
    if version < LmfVersion::V1_5 && n_new_pos > 0 {
        warnings.push(new_pos_warning(n_new_pos, version));
    }
    if !version.supports_reconstructed() && n_reconstructed > 0 {
        warnings.push(reconstructed_warning(n_reconstructed, version));
    }
    if !version.supports_collocation() && n_collocations > 0 {
        warnings.push(collocation_warning(n_collocations, version));
    }
    if !version.supports_example_offsets() && n_offsets > 0 {
        warnings.push(offsets_warning(n_offsets, version));
    }
    Ok(warnings)
}

fn new_pos_warning(n: usize, version: LmfVersion) -> String {
    format!(
        "{n} synset(s) with a part of speech introduced in WN-LMF 1.5 (e.g. names, `e`) \
         were exported with the closest WN-LMF {} value (use WN-LMF 1.5 to keep them)",
        version.as_str()
    )
}

fn reconstructed_warning(n: usize, version: LmfVersion) -> String {
    format!(
        "{n} reconstructed lemma(s) were exported without the `reconstructed` flag: \
         WN-LMF {} has no such attribute (use WN-LMF 1.5 to keep it)",
        version.as_str()
    )
}

fn collocation_warning(n: usize, version: LmfVersion) -> String {
    format!(
        "{n} `collocation` sense relation(s) were left out: WN-LMF {} has no such relation \
         (use WN-LMF 1.5 to keep them)",
        version.as_str()
    )
}

fn offsets_warning(n: usize, version: LmfVersion) -> String {
    format!(
        "{n} example(s) were exported without their `offsets`: WN-LMF {} has no such \
         attribute (use WN-LMF 1.5 to keep them)",
        version.as_str()
    )
}

fn count_offsets(synset: &MemberSynset) -> usize {
    synset.example.iter().filter(|e| e.offsets.is_some()).count()
}

/// Export exactly the given synsets (see the module doc comment for the self-containment
/// caveat this implies). `frames` is the subcategorization-frame table (`Lexicon::frames_get`)
/// written out as `SyntacticBehaviour` elements at the end of the document, in the order given -
/// pass `&[]` if the caller has no frame table (e.g. a fragment export with no notion of one).
/// `sense_rank` orders the `Sense` elements within each `LexicalEntry` (see
/// [`write_lexicon_xml`]'s doc comment) - pass `&HashMap::new()` if unavailable, which falls
/// back to whatever order the given `synsets` happen to be in (harmless for a single-synset
/// fragment, since there's at most one sense per entry to order in that case).
pub fn write_lexicon_xml_subset(
    synsets: &[MemberSynset],
    metadata: &LexiconMetadata,
    frames: &[(String, String)],
    sense_rank: &HashMap<SenseId, usize>,
) -> Result<Vec<u8>> {
    Ok(write_lexicon_xml_subset_report(synsets, metadata, frames, sense_rank)?.bytes)
}

/// As [`write_lexicon_xml_subset`], also returning data-loss warnings.
pub fn write_lexicon_xml_subset_report(
    synsets: &[MemberSynset],
    metadata: &LexiconMetadata,
    frames: &[(String, String)],
    sense_rank: &HashMap<SenseId, usize>,
) -> Result<XmlOutput> {
    let version = metadata.lmf_version;
    let mut warnings = Vec::new();
    let prefix = metadata.id_prefix.as_str();

    let mut entries: BTreeMap<(String, PosKey), EntryAcc> = BTreeMap::new();
    let mut sense_id_lookup: SenseKeyLookup = HashMap::new();
    for synset in synsets {
        for member in &synset.members {
            entries
                .entry((member.lemma.clone(), member.poskey.clone()))
                .or_insert_with(|| EntryAcc {
                    representative: member,
                    senses: Vec::new(),
                })
                .senses
                .push((synset, member));
            sense_id_lookup.insert(
                (member.lemma.clone(), member.poskey.clone(), synset.id.clone()),
                member.sense.id.clone(),
            );
        }
    }
    for acc in entries.values_mut() {
        acc.senses
            .sort_by_key(|(_, member)| sense_rank.get(&member.sense.id).copied().unwrap_or(usize::MAX));
    }

    // Match the real OEWN release's element order: both `LexicalEntry` and `Synset` are sorted
    // by their own `@id` string (not by insertion/iteration order, which for a whole-lexicon
    // export starting from a HashMap-backed `Lexicon` is otherwise unspecified) - confirmed by
    // inspecting the real file directly, e.g. entries interleave punctuation/digits/letters in
    // plain byte order ("'hood" < ".22-caliber" < "0-a" < "1-a"...), and synsets are one flat
    // sequence by id across the whole lexicon, not grouped by lexfile.
    let mut entries_sorted: Vec<(String, &(String, PosKey), &EntryAcc)> = entries
        .iter()
        .map(|(key, acc)| (ids::entry_xml_id(prefix, &key.0, &key.1), key, acc))
        .collect();
    entries_sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut synsets_sorted: Vec<&MemberSynset> = synsets.iter().collect();
    synsets_sorted.sort_by(|a, b| a.id.cmp(&b.id));

    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 2);
    write_document_start(&mut writer, metadata)?;

    for (_, (lemma, poskey), acc) in &entries_sorted {
        write_lexical_entry(&mut writer, prefix, lemma, poskey, acc, &sense_id_lookup, version)?;
    }

    for synset in &synsets_sorted {
        write_synset(&mut writer, prefix, synset, &metadata.language, version)?;
    }

    write_document_end(&mut writer, frames)?;

    if version < LmfVersion::V1_5 {
        let n = synsets.iter().filter(|s| s.part_of_speech.is_new_in_lmf_1_5()).count();
        if n > 0 {
            warnings.push(new_pos_warning(n, version));
        }
    }
    if !version.supports_reconstructed() {
        let n = entries.values().filter(|a| a.representative.reconstructed).count();
        if n > 0 {
            warnings.push(reconstructed_warning(n, version));
        }
    }
    if !version.supports_collocation() {
        let n = synsets.iter().map(|s| s.collocation.len()).sum::<usize>();
        if n > 0 {
            warnings.push(collocation_warning(n, version));
        }
    }
    if !version.supports_example_offsets() {
        let n = synsets.iter().map(count_offsets).sum::<usize>();
        if n > 0 {
            warnings.push(offsets_warning(n, version));
        }
    }
    Ok(XmlOutput { bytes: writer.into_inner(), warnings })
}

fn write_document_start<W: std::io::Write>(writer: &mut Writer<W>, metadata: &LexiconMetadata) -> Result<()> {
    let version = metadata.lmf_version;
    let prefix = metadata.id_prefix.as_str();
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    writer.write_event(Event::DocType(BytesText::from_escaped(version.doctype())))?;

    let mut lexical_resource = BytesStart::new("LexicalResource");
    lexical_resource.push_attribute(("xmlns:dc", "https://globalwordnet.github.io/schemas/dc/"));
    writer.write_event(Event::Start(lexical_resource))?;

    let mut lexicon = BytesStart::new("Lexicon");
    lexicon.push_attribute(("id", prefix));
    lexicon.push_attribute(("label", metadata.label.as_str()));
    lexicon.push_attribute(("language", metadata.language.as_str()));
    lexicon.push_attribute(("email", metadata.email.as_deref().unwrap_or("")));
    lexicon.push_attribute(("license", metadata.license.as_str()));
    lexicon.push_attribute(("version", metadata.version.as_str()));
    lexicon.push_attribute(("url", metadata.url.as_deref().unwrap_or("")));
    if let Some(citation) = &metadata.citation {
        lexicon.push_attribute(("citation", citation.as_str()));
    }
    if let Some(description) = &metadata.description {
        lexicon.push_attribute(("dc:description", description.as_str()));
    }
    push_confidence(&mut lexicon, metadata.confidence);
    writer.write_event(Event::Start(lexicon))?;
    Ok(())
}

fn write_document_end<W: std::io::Write>(writer: &mut Writer<W>, frames: &[(String, String)]) -> Result<()> {
    for (id, subcategorization_frame) in frames {
        let mut el = BytesStart::new("SyntacticBehaviour");
        el.push_attribute(("id", id.as_str()));
        el.push_attribute(("subcategorizationFrame", subcategorization_frame.as_str()));
        writer.write_event(Event::Empty(el))?;
    }

    writer.write_event(Event::End(BytesEnd::new("Lexicon")))?;
    writer.write_event(Event::End(BytesEnd::new("LexicalResource")))?;
    Ok(())
}

fn write_lexical_entry<W: std::io::Write>(
    writer: &mut Writer<W>,
    prefix: &str,
    lemma: &str,
    poskey: &PosKey,
    acc: &EntryAcc,
    sense_id_lookup: &impl SenseIdLookup,
    version: LmfVersion,
) -> Result<()> {
    let mut entry = BytesStart::new("LexicalEntry");
    entry.push_attribute(("id", ids::entry_xml_id(prefix, lemma, poskey).as_str()));
    push_confidence(&mut entry, acc.representative.entry_confidence);
    writer.write_event(Event::Start(entry))?;

    let pos = poskey.to_part_of_speech().map(|pos| version.pos_code(pos)).unwrap_or("n");
    let mut lemma_el = BytesStart::new("Lemma");
    lemma_el.push_attribute(("writtenForm", lemma));
    lemma_el.push_attribute(("partOfSpeech", pos));
    if acc.representative.reconstructed && version.supports_reconstructed() {
        lemma_el.push_attribute(("reconstructed", "true"));
    }
    if acc.representative.pronunciation.is_empty() {
        writer.write_event(Event::Empty(lemma_el))?;
    } else {
        writer.write_event(Event::Start(lemma_el))?;
        for pron in &acc.representative.pronunciation {
            write_pronunciation(writer, pron)?;
        }
        writer.write_event(Event::End(BytesEnd::new("Lemma")))?;
    }

    for form in &acc.representative.form {
        let mut form_el = BytesStart::new("Form");
        form_el.push_attribute(("writtenForm", form.as_str()));
        writer.write_event(Event::Empty(form_el))?;
    }

    for (synset, member) in &acc.senses {
        write_sense(writer, prefix, member, synset, sense_id_lookup, version)?;
    }

    writer.write_event(Event::End(BytesEnd::new("LexicalEntry")))?;
    Ok(())
}

fn write_pronunciation<W: std::io::Write>(writer: &mut Writer<W>, pron: &Pronunciation) -> Result<()> {
    let mut el = BytesStart::new("Pronunciation");
    if let Some(variety) = &pron.variety {
        el.push_attribute(("variety", variety.as_str()));
    }
    writer.write_event(Event::Start(el))?;
    writer.write_event(Event::Text(BytesText::new(&pron.value)))?;
    writer.write_event(Event::End(BytesEnd::new("Pronunciation")))?;
    Ok(())
}

fn write_sense<W: std::io::Write>(
    writer: &mut Writer<W>,
    prefix: &str,
    member: &Member,
    synset: &MemberSynset,
    sense_id_lookup: &impl SenseIdLookup,
    version: LmfVersion,
) -> Result<()> {
    let mut sense = BytesStart::new("Sense");
    sense.push_attribute(("id", ids::sense_xml_id(prefix, &member.sense.id).as_str()));
    if let Some(adjposition) = &member.sense.adjposition {
        sense.push_attribute(("adjposition", adjposition.as_str()));
    }
    let subcat = member.sense.subcat.join(" ");
    if !subcat.is_empty() {
        sense.push_attribute(("subcat", subcat.as_str()));
    }
    sense.push_attribute(("synset", ids::synset_xml_id(prefix, &synset.id).as_str()));
    push_confidence(&mut sense, member.sense.confidence);

    let relations = sense_relations_xml(prefix, synset, &member.lemma, sense_id_lookup, version)?;
    if relations.is_empty() {
        writer.write_event(Event::Empty(sense))?;
    } else {
        writer.write_event(Event::Start(sense))?;
        for (rel_type, target, confidence) in relations {
            let mut rel_el = BytesStart::new("SenseRelation");
            rel_el.push_attribute(("relType", rel_type));
            rel_el.push_attribute(("target", target.as_str()));
            push_confidence(&mut rel_el, confidence);
            writer.write_event(Event::Empty(rel_el))?;
        }
        writer.write_event(Event::End(BytesEnd::new("Sense")))?;
    }
    Ok(())
}

/// Only relation types that appear in the WN-LMF `SenseRelation` DTD enum are emitted here. The
/// inverse "is_X_of" semantic-role relations our internal model tracks (is_agent_of,
/// is_material_of, etc.) have no corresponding relType in the DTD - they're meant to be derived
/// by reversing the forward relation, not stored - so they're intentionally skipped.
fn sense_relations_xml(
    prefix: &str,
    synset: &MemberSynset,
    lemma: &str,
    sense_id_lookup: &impl SenseIdLookup,
    version: LmfVersion,
) -> Result<Vec<(&'static str, String, Option<f64>)>> {
    let mut out = Vec::new();
    macro_rules! rel {
        ($field:ident, $rel_type:expr) => {
            for rel in &synset.$field {
                if rel.source_lemma != lemma {
                    continue;
                }
                // A `None` target_lemma/target_poskey means the target is a bare synset
                // (domain_topic/domain_region/exemplifies/other can point at one instead of a
                // specific sense). A SenseRelation/@target may reference a synset, so emit the
                // synset's own XML id; no lookup is needed (and the synset need not be in the
                // export, same as for SynsetRelation targets).
                let (Some(target_lemma), Some(target_poskey)) = (&rel.target_lemma, &rel.target_poskey) else {
                    out.push(($rel_type, ids::synset_xml_id(prefix, &rel.target_synset), rel.confidence));
                    continue;
                };
                // A target outside this export's synsets has no known real sense key to build
                // its `Sense/@id` from (see the module doc comment) - skip it rather than emit
                // an unresolvable IDREF.
                if let Some(target_sense_id) = sense_id_lookup.sense_id(target_lemma, target_poskey, &rel.target_synset)? {
                    out.push(($rel_type, ids::sense_xml_id(prefix, &target_sense_id), rel.confidence));
                }
            }
        };
    }

    rel!(antonym, "antonym");
    rel!(also_sense, "also");
    rel!(similar_sense, "similar");
    if version.supports_collocation() {
        rel!(collocation, "collocation");
    }
    rel!(participle, "participle");
    rel!(pertainym, "pertainym");
    rel!(derivation, "derivation");
    rel!(exemplifies_sense, "exemplifies");
    rel!(is_exemplified_by_sense, "is_exemplified_by");
    rel!(agent, "agent");
    rel!(material, "material");
    rel!(event, "event");
    rel!(instrument, "instrument");
    rel!(location, "location");
    rel!(by_means_of, "by_means_of");
    rel!(undergoer, "undergoer");
    rel!(property, "property");
    rel!(result, "result");
    rel!(state, "state");
    rel!(uses, "uses");
    rel!(destination, "destination");
    rel!(body_part, "body_part");
    rel!(vehicle, "vehicle");

    Ok(out)
}

fn write_synset<W: std::io::Write>(
    writer: &mut Writer<W>,
    prefix: &str,
    synset: &MemberSynset,
    language: &str,
    version: LmfVersion,
) -> Result<()> {
    let mut el = BytesStart::new("Synset");
    el.push_attribute(("id", ids::synset_xml_id(prefix, &synset.id).as_str()));
    let ili = synset
        .ili
        .as_ref()
        .map(|i| i.as_str().to_string())
        // `ili=""` (an empty ILI) is kept as-is: the WN-LMF way to say "deliberately no ILI".
        .unwrap_or_else(|| "in".to_string());
    el.push_attribute(("ili", ili.as_str()));
    let members = synset
        .members
        .iter()
        .map(|m| ids::entry_xml_id(prefix, &m.lemma, &m.poskey))
        .collect::<Vec<_>>()
        .join(" ");
    if !members.is_empty() {
        el.push_attribute(("members", members.as_str()));
    }
    el.push_attribute(("partOfSpeech", version.pos_code(synset.part_of_speech)));
    el.push_attribute(("lexfile", synset.lexname.as_str()));
    if let Some(source) = &synset.source {
        el.push_attribute(("dc:source", source.as_str()));
    }
    push_confidence(&mut el, synset.confidence);
    writer.write_event(Event::Start(el))?;

    for (defn, confidence) in synset.definition.iter_scored() {
        // No `language` attribute: it's inherited from `Lexicon/@language` when absent (the
        // real release never sets it explicitly either).
        let mut def_el = BytesStart::new("Definition");
        push_confidence(&mut def_el, confidence);
        writer.write_event(Event::Start(def_el))?;
        writer.write_event(Event::Text(BytesText::new(defn)))?;
        writer.write_event(Event::End(BytesEnd::new("Definition")))?;
    }

    // A synset with no ILI of its own (`ili="in"`, "included") needs an `ILIDefinition` - a
    // standalone English-language gloss for the concept, since the ILI registry itself is
    // English-language-only. Use the synset's `ili_definition` when it has one. Otherwise an
    // English lexicon reuses its own first Definition (as the real release does); for any other
    // language that definition isn't English, so reusing it would mislabel it - that's an error.
    // (An empty `ili` opts out of both.) An explicit `ili_definition` is also written for a
    // synset that has a real ILI, since English lexicons may give one.
    let needs_ili_definition = synset.ili.is_none();
    let ili_definition = synset
        .ili_definition
        .as_deref()
        .filter(|d| !d.trim().is_empty())
        .or_else(|| {
            if needs_ili_definition && language == "en" {
                synset.definition.first().map(|d| d.as_str())
            } else {
                None
            }
        });
    if needs_ili_definition && ili_definition.is_none() && language != "en" {
        return Err(XmlExportError::MissingIliDefinition {
            synset: synset.id.to_string(),
            language: language.to_string(),
        });
    }
    if let Some(defn) = ili_definition {
        let ili_def_el = BytesStart::new("ILIDefinition");
        writer.write_event(Event::Start(ili_def_el))?;
        writer.write_event(Event::Text(BytesText::new(defn)))?;
        writer.write_event(Event::End(BytesEnd::new("ILIDefinition")))?;
    }

    for (rel_type, target, confidence) in synset_relations_xml(prefix, synset) {
        let mut rel_el = BytesStart::new("SynsetRelation");
        rel_el.push_attribute(("relType", rel_type));
        rel_el.push_attribute(("target", target.as_str()));
        push_confidence(&mut rel_el, confidence);
        writer.write_event(Event::Empty(rel_el))?;
    }

    for example in &synset.example {
        // No `language` attribute here either - see the Definition loop above.
        let mut ex_el = BytesStart::new("Example");
        if let Some(source) = &example.source {
            ex_el.push_attribute(("dc:source", source.as_str()));
        }
        if let Some(offsets) = example.offsets.as_deref().filter(|_| version.supports_example_offsets()) {
            ex_el.push_attribute(("offsets", offsets));
        }
        push_confidence(&mut ex_el, example.confidence);
        writer.write_event(Event::Start(ex_el))?;
        writer.write_event(Event::Text(BytesText::new(&example.text)))?;
        writer.write_event(Event::End(BytesEnd::new("Example")))?;
    }

    writer.write_event(Event::End(BytesEnd::new("Synset")))?;
    Ok(())
}

/// `@confidenceScore`, written only when the model actually carries a score.
fn push_confidence(el: &mut BytesStart, confidence: Option<f64>) {
    if let Some(c) = confidence {
        el.push_attribute(("confidenceScore", format_confidence(c).as_str()));
    }
}

fn synset_relations_xml(prefix: &str, synset: &MemberSynset) -> Vec<(&'static str, String, Option<f64>)> {
    let mut out = Vec::new();
    macro_rules! rel {
        ($field:ident, $rel_type:expr) => {
            for (target, confidence) in synset.$field.iter_scored() {
                out.push(($rel_type, ids::synset_xml_id(prefix, target), confidence));
            }
        };
    }

    rel!(also, "also");
    rel!(attribute, "attribute");
    rel!(causes, "causes");
    rel!(domain_region, "domain_region");
    rel!(domain_topic, "domain_topic");
    rel!(exemplifies, "exemplifies");
    rel!(entails, "entails");
    rel!(hypernym, "hypernym");
    rel!(instance_hypernym, "instance_hypernym");
    rel!(mero_location, "mero_location");
    rel!(mero_member, "mero_member");
    rel!(mero_part, "mero_part");
    rel!(mero_portion, "mero_portion");
    rel!(mero_substance, "mero_substance");
    rel!(meronym, "meronym");
    rel!(similar, "similar");
    rel!(feminine, "feminine");
    rel!(masculine, "masculine");
    rel!(other, "other");
    rel!(hyponym, "hyponym");
    rel!(is_caused_by, "is_caused_by");
    rel!(has_domain_region, "has_domain_region");
    rel!(has_domain_topic, "has_domain_topic");
    rel!(is_exemplified_by, "is_exemplified_by");
    rel!(is_entailed_by, "is_entailed_by");
    rel!(instance_hyponym, "instance_hyponym");
    rel!(holo_location, "holo_location");
    rel!(holo_member, "holo_member");
    rel!(holo_part, "holo_part");
    rel!(holo_portion, "holo_portion");
    rel!(holo_substance, "holo_substance");
    rel!(holonym, "holonym");

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wordnet::{Entry, LexiconHashMapBackend, PartOfSpeech, Sense, SenseId as SId, Synset, SynsetId as SsId};

    fn simple_lexicon() -> LexiconHashMapBackend {
        let mut wn = LexiconHashMapBackend::new();
        let mut synset = Synset::new(PartOfSpeech::n);
        synset.definition.push("a domestic canine".to_string());
        synset.members.push("dog".to_string());
        wn.insert_synset("noun.animal".to_string(), SsId::new("00001740-n"), synset)
            .unwrap();
        let mut entry = Entry::new();
        entry
            .sense
            .push(Sense::new(SId::new("dog%1:05:00::"), SsId::new("00001740-n")));
        wn.insert_entry("dog".to_string(), PosKey::new("n"), entry).unwrap();
        wn
    }

    fn metadata() -> LexiconMetadata {
        LexiconMetadata {
            confidence: None,
            lmf_version: Default::default(),
            id_prefix: "oewn".to_string(),
            label: "Test Wordnet".to_string(),
            language: "en".to_string(),
            email: Some("test@example.com".to_string()),
            license: "https://creativecommons.org/licenses/by/4.0".to_string(),
            version: "2025".to_string(),
            url: Some("https://example.com".to_string()),
            citation: None,
            description: None,
        }
    }

    #[test]
    fn test_write_lexicon_xml_is_valid_utf8_and_contains_expected_elements() {
        let wn = simple_lexicon();
        let xml = write_lexicon_xml(&wn, &metadata()).unwrap();
        let xml = String::from_utf8(xml).unwrap();
        assert!(xml.contains("WN-LMF-1.5.dtd"));
        assert!(xml.contains(r#"<LexicalEntry id="oewn-dog-n">"#));
        assert!(xml.contains(r#"<Lemma writtenForm="dog" partOfSpeech="n"/>"#));
        assert!(xml.contains(r#"<Sense id="oewn-dog__1.05.00.." synset="oewn-00001740-n"/>"#));
        assert!(xml.contains(r#"<Synset id="oewn-00001740-n" ili="in" members="oewn-dog-n" partOfSpeech="n" lexfile="noun.animal">"#));
        assert!(xml.contains("a domestic canine"));
        // ili="in" ("included", i.e. no ILI of its own) needs an ILIDefinition - a standalone
        // English gloss, reusing the synset's own Definition since the lexicon is English.
        assert!(xml.contains("<ILIDefinition>a domestic canine</ILIDefinition>"));
    }

    #[test]
    fn test_write_lexicon_xml_omits_ili_definition_when_synset_has_a_real_ili() {
        let mut wn = LexiconHashMapBackend::new();
        let mut synset = Synset::new(PartOfSpeech::n);
        synset.definition.push("a domestic canine".to_string());
        synset.members.push("dog".to_string());
        synset.ili = Some(crate::wordnet::ILIID::new("i12345"));
        wn.insert_synset("noun.animal".to_string(), SsId::new("00001740-n"), synset)
            .unwrap();

        let xml = write_lexicon_xml(&wn, &metadata()).unwrap();
        let xml = String::from_utf8(xml).unwrap();
        assert!(xml.contains(r#"ili="i12345""#));
        assert!(!xml.contains("ILIDefinition"), "a synset with a real ILI needs no ILIDefinition");
    }

    fn reconstructed_lexicon() -> LexiconHashMapBackend {
        let mut wn = simple_lexicon();
        wn.update_entry("dog", &PosKey::new("n"), |e| e.reconstructed = true).unwrap();
        wn
    }

    #[test]
    fn test_reconstructed_written_in_1_5() {
        let mut m = metadata();
        m.lmf_version = LmfVersion::V1_5;
        let out = write_lexicon_xml_report(&reconstructed_lexicon(), &m).unwrap();
        let xml = String::from_utf8(out.bytes).unwrap();
        assert!(xml.contains("WN-LMF-1.5.dtd"));
        assert!(xml.contains(r#"<Lemma writtenForm="dog" partOfSpeech="n" reconstructed="true"/>"#), "{xml}");
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn test_reconstructed_dropped_with_warning_in_1_4() {
        let metadata = LexiconMetadata { lmf_version: LmfVersion::V1_4, ..metadata() };
        let out = write_lexicon_xml_report(&reconstructed_lexicon(), &metadata).unwrap();
        let xml = String::from_utf8(out.bytes).unwrap();
        assert!(xml.contains("WN-LMF-1.4.dtd"));
        assert!(!xml.contains("reconstructed"));
        assert_eq!(out.warnings.len(), 1);
        assert!(out.warnings[0].starts_with("1 reconstructed lemma"), "{:?}", out.warnings);
    }

    fn offsets_and_collocation_lexicon() -> LexiconHashMapBackend {
        let mut wn = simple_lexicon();
        let id = SsId::new("00001740-n");
        wn.update_synset(&id, |ss| {
            let mut example = crate::wordnet::Example::new("the dog saw a dog".to_string(), None);
            example.offsets = Some("4:7 14:17".to_string());
            ss.example.push(example);
        }).unwrap();
        wn.update_entry("dog", &PosKey::new("n"), |e| {
            // a relation to itself is enough to see it written and read
            let id = e.sense[0].id.clone();
            e.sense[0].collocation.push(id);
        }).unwrap();
        wn
    }

    #[test]
    fn test_offsets_and_collocation_round_trip_in_1_5() {
        let wn = offsets_and_collocation_lexicon();
        let out = write_lexicon_xml_report(&wn, &LexiconMetadata { lmf_version: LmfVersion::V1_5, ..metadata() }).unwrap();
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let xml = String::from_utf8(out.bytes.clone()).unwrap();
        assert!(xml.contains(r#"<Example offsets="4:7 14:17">the dog saw a dog</Example>"#), "{xml}");
        assert!(xml.contains(r#"<SenseRelation relType="collocation""#), "{xml}");

        let (read, _) = crate::wordnet::xml::read_lexicon_xml(LexiconHashMapBackend::new(), out.bytes.as_slice()).unwrap();
        let ss = read.synset_by_id(&SsId::new("00001740-n")).unwrap().unwrap();
        assert_eq!(ss.example[0].offsets.as_deref(), Some("4:7 14:17"));
        let entries = read.entry_by_lemma_with_pos("dog").unwrap();
        assert_eq!(entries[0].1.sense[0].collocation.len(), 1);
    }

    #[test]
    fn test_offsets_and_collocation_dropped_with_warning_in_1_4() {
        let wn = offsets_and_collocation_lexicon();
        let metadata = LexiconMetadata { lmf_version: LmfVersion::V1_4, ..metadata() };
        let subset = write_lexicon_xml_report(&wn, &metadata).unwrap();
        let mut streamed = Vec::new();
        let streamed_warnings = write_lexicon_xml_to(&wn, &metadata, &mut streamed, XmlOrder::ById).unwrap();
        for (bytes, warnings) in [(subset.bytes, subset.warnings), (streamed, streamed_warnings)] {
            let xml = String::from_utf8(bytes).unwrap();
            assert!(!xml.contains("offsets=") && !xml.contains("collocation"), "{xml}");
            assert_eq!(warnings.len(), 2, "{warnings:?}");
            assert!(warnings[0].starts_with("1 `collocation`"), "{warnings:?}");
            assert!(warnings[1].starts_with("1 example(s)"), "{warnings:?}");
        }
    }

    #[test]
    fn test_no_warning_without_reconstructed_entries() {
        let out = write_lexicon_xml_report(&simple_lexicon(), &metadata()).unwrap();
        assert!(out.warnings.is_empty());
    }

    fn dog_lexicon(ili: Option<&str>, ili_definition: Option<&str>) -> LexiconHashMapBackend {
        let mut wn = LexiconHashMapBackend::new();
        let mut synset = Synset::new(PartOfSpeech::n);
        synset.definition.push("un animal domestique".to_string());
        synset.members.push("chien".to_string());
        synset.ili = ili.map(crate::wordnet::ILIID::new);
        synset.ili_definition = ili_definition.map(|d| d.to_string());
        wn.insert_synset("noun.animal".to_string(), SsId::new("00001740-n"), synset).unwrap();
        wn
    }

    fn french() -> LexiconMetadata {
        let mut m = metadata();
        m.language = "fr".to_string();
        m
    }

    #[test]
    fn test_write_lexicon_xml_errors_for_ili_in_synset_without_ili_definition_in_non_english_lexicon() {
        let err = write_lexicon_xml(&dog_lexicon(None, None), &french()).unwrap_err();
        assert!(matches!(err, XmlExportError::MissingIliDefinition { .. }), "{err}");
    }

    #[test]
    fn test_write_lexicon_xml_uses_ili_definition_for_non_english_lexicon() {
        let xml = write_lexicon_xml(&dog_lexicon(None, Some("a domestic animal")), &french()).unwrap();
        let xml = String::from_utf8(xml).unwrap();
        assert!(xml.contains(r#"ili="in""#));
        assert!(xml.contains("<ILIDefinition>a domestic animal</ILIDefinition>"));
        assert!(!xml.contains("<ILIDefinition>un animal domestique"));
    }

    #[test]
    fn test_write_lexicon_xml_prefers_ili_definition_in_english_lexicon() {
        let xml = write_lexicon_xml(&dog_lexicon(None, Some("a domestic canine")), &metadata()).unwrap();
        let xml = String::from_utf8(xml).unwrap();
        assert!(xml.contains("<ILIDefinition>a domestic canine</ILIDefinition>"));
        assert!(!xml.contains("<ILIDefinition>un animal domestique"));
    }

    #[test]
    fn test_write_lexicon_xml_writes_explicit_ili_definition_for_synset_with_ili() {
        let xml = write_lexicon_xml(&dog_lexicon(Some("i12345"), Some("a domestic canine")), &metadata()).unwrap();
        let xml = String::from_utf8(xml).unwrap();
        assert!(xml.contains("<ILIDefinition>a domestic canine</ILIDefinition>"));
    }

    #[test]
    fn test_write_lexicon_xml_empty_ili_opts_out_of_ili_definition() {
        let xml = write_lexicon_xml(&dog_lexicon(Some(""), None), &french()).unwrap();
        let xml = String::from_utf8(xml).unwrap();
        assert!(xml.contains(r#"ili="""#));
        assert!(!xml.contains("ILIDefinition"));
    }

    #[test]
    fn test_write_lexicon_xml_orders_entries_and_synsets_by_id_and_emits_frames() {
        // Deliberately inserted in the "wrong" order (synset id descending, entries not
        // alphabetical) - the real OEWN release sorts LexicalEntry/Synset by their own @id
        // string regardless of insertion order, so the writer must too.
        let mut wn = LexiconHashMapBackend::new();
        let mut zebra_ss = Synset::new(PartOfSpeech::n);
        zebra_ss.definition.push("a striped animal".to_string());
        zebra_ss.members.push("zebra".to_string());
        wn.insert_synset("noun.animal".to_string(), SsId::new("00002000-n"), zebra_ss)
            .unwrap();
        let mut ant_ss = Synset::new(PartOfSpeech::n);
        ant_ss.definition.push("a small insect".to_string());
        ant_ss.members.push("ant".to_string());
        wn.insert_synset("noun.animal".to_string(), SsId::new("00001000-n"), ant_ss)
            .unwrap();

        let mut zebra_entry = Entry::new();
        zebra_entry
            .sense
            .push(Sense::new(SId::new("zebra%1:05:00::"), SsId::new("00002000-n")));
        wn.insert_entry("zebra".to_string(), PosKey::new("n"), zebra_entry).unwrap();
        let mut ant_entry = Entry::new();
        let mut ant_sense = Sense::new(SId::new("ant%1:05:00::"), SsId::new("00001000-n"));
        ant_sense.subcat = vec!["vii".to_string()];
        ant_entry.sense.push(ant_sense);
        wn.insert_entry("ant".to_string(), PosKey::new("n"), ant_entry).unwrap();

        wn.frames_set(vec![("vii".to_string(), "Something ----s".to_string())]).unwrap();

        let xml = write_lexicon_xml(&wn, &metadata()).unwrap();
        let xml = String::from_utf8(xml).unwrap();

        let ant_entry_pos = xml.find(r#"<LexicalEntry id="oewn-ant-n">"#).unwrap();
        let zebra_entry_pos = xml.find(r#"<LexicalEntry id="oewn-zebra-n">"#).unwrap();
        assert!(ant_entry_pos < zebra_entry_pos, "entries must be sorted by id, ant before zebra");

        let ant_synset_pos = xml.find(r#"<Synset id="oewn-00001000-n""#).unwrap();
        let zebra_synset_pos = xml.find(r#"<Synset id="oewn-00002000-n""#).unwrap();
        assert!(ant_synset_pos < zebra_synset_pos, "synsets must be sorted by id, 00001000 before 00002000");

        assert!(xml.contains(r#"subcat="vii""#));
        assert!(xml.contains(r#"<SyntacticBehaviour id="vii" subcategorizationFrame="Something ----s"/>"#));
        // SyntacticBehaviour comes after every Synset, matching the real release's layout.
        assert!(xml.find("SyntacticBehaviour").unwrap() > zebra_synset_pos);
    }

    #[test]
    fn test_write_lexicon_xml_emits_sense_also_adjposition_and_synset_source() {
        // Modeled on the real "abound"/"abound in" entries, which have an explicit sense-level
        // `also` relation between them - previously dropped entirely, since MemberSynset had no
        // field to carry it and the writer had no relType for it.
        let mut wn = LexiconHashMapBackend::new();
        let mut abound_ss = Synset::new(PartOfSpeech::v);
        abound_ss.definition.push("be abundant".to_string());
        abound_ss.members.push("abound".to_string());
        abound_ss.source = Some("Colloquial WordNet".to_string());
        wn.insert_synset("verb.stative".to_string(), SsId::new("00001000-v"), abound_ss)
            .unwrap();
        let mut abound_in_ss = Synset::new(PartOfSpeech::v);
        abound_in_ss.definition.push("be abundant in".to_string());
        abound_in_ss.members.push("abound in".to_string());
        wn.insert_synset("verb.stative".to_string(), SsId::new("00002000-v"), abound_in_ss)
            .unwrap();

        let mut abound_entry = Entry::new();
        let mut abound_sense = Sense::new(SId::new("abound%2:42:00::"), SsId::new("00001000-v"));
        abound_sense.also.push(SId::new("abound_in%2:42:00::"));
        abound_entry.sense.push(abound_sense);
        wn.insert_entry("abound".to_string(), PosKey::new("v"), abound_entry).unwrap();
        let mut abound_in_entry = Entry::new();
        let mut abound_in_sense = Sense::new(SId::new("abound_in%2:42:00::"), SsId::new("00002000-v"));
        abound_in_sense.also.push(SId::new("abound%2:42:00::"));
        abound_in_entry.sense.push(abound_in_sense);
        wn.insert_entry("abound in".to_string(), PosKey::new("v"), abound_in_entry).unwrap();

        let mut fahrenheit_ss = Synset::new(PartOfSpeech::s);
        fahrenheit_ss.definition.push("measured on the Fahrenheit scale".to_string());
        fahrenheit_ss.members.push("fahrenheit".to_string());
        wn.insert_synset("adj.pert".to_string(), SsId::new("00003000-s"), fahrenheit_ss)
            .unwrap();
        let mut fahrenheit_entry = Entry::new();
        let mut fahrenheit_sense = Sense::new(SId::new("fahrenheit%3:01:00::"), SsId::new("00003000-s"));
        fahrenheit_sense.adjposition = Some("ip".to_string());
        fahrenheit_entry.sense.push(fahrenheit_sense);
        wn.insert_entry("fahrenheit".to_string(), PosKey::new("s"), fahrenheit_entry).unwrap();

        let xml = write_lexicon_xml(&wn, &metadata()).unwrap();
        let xml = String::from_utf8(xml).unwrap();

        assert!(
            xml.contains(r#"relType="also" target="oewn-abound_in__2.42.00.."#),
            "abound's sense must carry an also relation to abound_in: {xml}"
        );
        assert!(
            xml.contains(r#"relType="also" target="oewn-abound__2.42.00.."#),
            "abound_in's sense must carry an also relation back to abound"
        );
        assert!(xml.contains(r#"adjposition="ip""#));
        assert!(xml.contains(r#"dc:source="Colloquial WordNet""#));
    }

    #[test]
    fn test_write_lexicon_xml_emits_sense_to_synset_relation_with_synset_id_target() {
        // A sense-to-synset `exemplifies` (e.g. "Agene" exemplifies "trade name") is written as
        // a SenseRelation whose target is the synset's own XML id.
        let mut wn = simple_lexicon();
        let mut target_ss = Synset::new(PartOfSpeech::n);
        target_ss.definition.push("a name given to a product".to_string());
        target_ss.members.push("trade name".to_string());
        wn.insert_synset("noun.communication".to_string(), SsId::new("06858649-n"), target_ss)
            .unwrap();
        let mut target_entry = Entry::new();
        target_entry.sense.push(Sense::new(SId::new("trade_name%1:10:00::"), SsId::new("06858649-n")));
        wn.insert_entry("trade name".to_string(), PosKey::new("n"), target_entry).unwrap();
        let mut entry = Entry::new();
        let mut sense = Sense::new(SId::new("dog%1:05:00::"), SsId::new("00001740-n"));
        sense.exemplifies.push(crate::wordnet::UnresolvedSenseOrSynsetId::Synset(SsId::new("06858649-n")));
        entry.sense.push(sense);
        wn.insert_entry("dog".to_string(), PosKey::new("n"), entry).unwrap();

        let xml = String::from_utf8(write_lexicon_xml(&wn, &metadata()).unwrap()).unwrap();
        assert!(
            xml.contains(r#"<SenseRelation relType="exemplifies" target="oewn-06858649-n"/>"#),
            "sense-to-synset exemplifies must be emitted with the synset id as target: {xml}"
        );
        // No synset-level backlink (its target would have to be a sense id).
        assert!(!xml.contains("is_exemplified_by"));
    }

    #[test]
    fn test_write_lexicon_xml_subset_skips_unresolvable_sense_relation_target() {
        // hypernym/hyponym-style synset relations always resolve since they're pure id
        // formatting, but a sense relation pointing outside the given subset can't be
        // constructed and must be dropped rather than emit a broken target.
        let wn = simple_lexicon();
        let member_synset = wn.get_member_synset(&SsId::new("00001740-n")).unwrap();
        let xml = write_lexicon_xml_subset(std::slice::from_ref(&member_synset), &metadata(), &[], &HashMap::new()).unwrap();
        let xml = String::from_utf8(xml).unwrap();
        assert!(!xml.contains("SenseRelation"));
    }

    /// Exports the real, locally-checked-out OEWN YAML source and sanity-checks the result -
    /// well-formed, and element counts match what `Lexicon` itself reports. Needs
    /// `globalwordnet/english-wordnet` checked out as a sibling of this repo's parent
    /// (`/home/jmccrae/projects/globalwordnet/english-wordnet`); `#[ignore]`d since CI won't
    /// have that checkout.
    #[test]
    #[ignore]
    fn test_write_lexicon_xml_against_real_oewn_yaml() {
        use crate::progress::NullProgress;

        let path = "/home/jmccrae/projects/globalwordnet/english-wordnet/src/yaml/";
        let wn = LexiconHashMapBackend::new().load(path, &mut NullProgress).unwrap();
        let n_entries = wn.n_entries().unwrap();
        let n_synsets = wn.n_synsets().unwrap();
        assert!(n_entries > 100_000, "expected >100k entries, got {n_entries}");
        assert!(n_synsets > 90_000, "expected >90k synsets, got {n_synsets}");

        let xml = write_lexicon_xml(&wn, &metadata()).unwrap();
        let xml_str = String::from_utf8(xml.clone()).unwrap();
        assert!(xml_str.starts_with("<?xml"));
        assert!(xml_str.contains("WN-LMF-1.4.dtd"));

        // Well-formedness: a full quick_xml pull-parse over the whole document without error.
        let mut reader = quick_xml::Reader::from_reader(xml.as_slice());
        let mut buf = Vec::new();
        let mut lexical_entry_count = 0usize;
        let mut synset_count = 0usize;
        loop {
            match reader.read_event_into(&mut buf).unwrap() {
                quick_xml::events::Event::Start(e) | quick_xml::events::Event::Empty(e) => {
                    match e.name().as_ref() {
                        b"LexicalEntry" => lexical_entry_count += 1,
                        b"Synset" => synset_count += 1,
                        _ => {}
                    }
                }
                quick_xml::events::Event::Eof => break,
                _ => {}
            }
            buf.clear();
        }
        assert_eq!(lexical_entry_count, n_entries);
        assert_eq!(synset_count, n_synsets);
    }
}
