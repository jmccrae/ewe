use crate::wordnet::Result;
use crate::wordnet::LexiconError;
use crate::wordnet::{Lexicon, PartOfSpeech, Sense, SenseId, Synset, SynsetId};
use lazy_static::lazy_static;
use regex::Regex;
use std::borrow::Cow;
use std::cmp::max;
use std::collections::HashMap;

const ADV_LEXFILES: [&str; 9] = [
    "adv.manner",
    "adv.speaker_oriented",
    "adv.frequency",
    "adv.temporal",
    "adv.spatial",
    "adv.degree",
    "adv.domain",
    "adv.focus",
    "adv.contrast",
];

lazy_static! {
    pub(crate) static ref LEX_FILENUMS: HashMap<&'static str, usize> = {
        let mut map = HashMap::new();
        map.insert("adj.all", 0);
        map.insert("adj.pert", 1);
        map.insert("adv.all", 2);
        // The adverb lexfiles introduced by english-wordnet#1411 all keep `adv.all`'s file
        // number so that no sense keys change.
        for name in ADV_LEXFILES {
            map.insert(name, 2);
        }
        map.insert("noun.Tops", 3);
        map.insert("noun.act", 4);
        map.insert("noun.animal", 5);
        map.insert("noun.artifact", 6);
        map.insert("noun.attribute", 7);
        map.insert("noun.body", 8);
        map.insert("noun.cognition", 9);
        map.insert("noun.communication", 10);
        map.insert("noun.event", 11);
        map.insert("noun.feeling", 12);
        map.insert("noun.food", 13);
        map.insert("noun.group", 14);
        map.insert("noun.location", 15);
        map.insert("noun.motive", 16);
        map.insert("noun.object", 17);
        map.insert("noun.person", 18);
        map.insert("noun.phenomenon", 19);
        map.insert("noun.plant", 20);
        map.insert("noun.possession", 21);
        map.insert("noun.process", 22);
        map.insert("noun.quantity", 23);
        map.insert("noun.relation", 24);
        map.insert("noun.shape", 25);
        map.insert("noun.state", 26);
        map.insert("noun.substance", 27);
        map.insert("noun.time", 28);
        map.insert("verb.body", 29);
        map.insert("verb.change", 30);
        map.insert("verb.cognition", 31);
        map.insert("verb.communication", 32);
        map.insert("verb.competition", 33);
        map.insert("verb.consumption", 34);
        map.insert("verb.contact", 35);
        map.insert("verb.creation", 36);
        map.insert("verb.emotion", 37);
        map.insert("verb.motion", 38);
        map.insert("verb.perception", 39);
        map.insert("verb.possession", 40);
        map.insert("verb.social", 41);
        map.insert("verb.stative", 42);
        map.insert("verb.weather", 43);
        map.insert("adj.ppl", 44);
        // Names use the number of the noun file of the same name
        map.insert("name.act", 4);
        map.insert("name.animal", 5);
        map.insert("name.artifact", 6);
        map.insert("name.cognition", 9);
        map.insert("name.communication", 10);
        map.insert("name.event", 11);
        map.insert("name.group", 14);
        map.insert("name.location", 15);
        map.insert("name.object", 17);
        map.insert("name.person", 18);
        map.insert("name.plant", 20);
        map.insert("name.possession", 21);
        map.insert("name.state", 26);
        map.insert("name.time", 28);
        map.insert("contrib.colloq", 50);
        map.insert("contrib.plwn", 51);
        map
    };
}

lazy_static! {
    // The lex id is padded to two digits, but a very common name can need more
    static ref SENSE_ID_LEX_ID: Regex = Regex::new("^.*%\\d:\\d\\d:(\\d{2,}):.*$").unwrap();
}

pub(crate) fn gen_lex_id<L: Lexicon>(wn: &L, lemma: &str) -> Result<i32> {
    let mut max_id = -1;
    for e in wn.entry_by_lemma_ignore_case(lemma)? {
        for s2 in e.sense.iter() {
            for m in SENSE_ID_LEX_ID.captures_iter(s2.id.as_str()) {
                match m[1].parse() {
                    Ok(id2) => {
                        max_id = max(max_id, id2);
                    }
                    Err(_) => {
                        eprintln!("cannot parse sense id {}", s2.id.as_str());
                    }
                }
            }
        }
    }
    Ok(max_id + 1)
}

pub(crate) fn extract_lex_id(sense_key: &SenseId) -> i32 {
    for m in SENSE_ID_LEX_ID.captures_iter(sense_key.as_str()) {
        match m[1].parse() {
            Ok(id2) => {
                return id2;
            }
            Err(_) => {}
        }
    }
    0
}

fn sense_for_entry_synset_id<'a, L: Lexicon>(
    wn: &'a L,
    ss_id: &SynsetId,
    lemma: &str,
) -> Result<Vec<Cow<'a, Sense>>> {
    let mut senses = Vec::new();
    for entry in wn.entry_by_lemma(lemma)? {
        match entry {
            Cow::Borrowed(entry) => {
                for sense in entry.sense.iter() {
                    if sense.synset == *ss_id {
                        senses.push(Cow::Borrowed(sense));
                    }
                }
            }
            Cow::Owned(entry) => {
                for sense in entry.sense.iter() {
                    if sense.synset == *ss_id {
                        senses.push(Cow::Owned(sense.to_owned()));
                    }
                }
            }
        }
    }
    Ok(senses)
}

fn get_head_word<L: Lexicon>(wn: &L, ss: &Synset) -> Result<(String, String)> {
    // The hack here is we don't care about satellites in non-Princeton sets
    let mut srs: Vec<&SynsetId> = ss
        .similar
        .iter()
        .filter(|target_id| {
            !target_id.as_str().starts_with("8") && !target_id.as_str().starts_with("9")
        })
        .collect();

    if srs.len() != 1 {
        Ok(("???".to_string(), "00".to_string()))
    } else {
        let tss = srs.pop().unwrap();
        match wn
            .members_by_id(tss)?
            .iter()
            .flat_map(|m| sense_for_entry_synset_id(wn, tss, m).unwrap())
            .next()
        {
            Some(s2) => {
                let (entry_id, _) = s2
                    .id
                    .as_str()
                    .split_at(s2.id.as_str().find("%").unwrap_or(0));
                Ok((
                    entry_id.to_string(),
                    format!("{:02}", extract_lex_id(&s2.id)),
                ))
            }
            None => Ok(("???".to_string(), "00".to_string())),
        }
    }
}

pub fn get_sense_key2<L: Lexicon>(
    wn: &L,
    lemma: &str,
    sense_key: Option<&SenseId>,
    synset_id: &SynsetId,
) -> Result<Option<SenseId>> {
    match wn.synset_by_id(synset_id)? {
        Some(synset) => {
            for entry in wn.entry_by_lemma(lemma)? {
                if entry.sense.iter().any(|sense| sense.synset == *synset_id) {
                    return Ok(Some(get_sense_key(
                        wn, lemma, sense_key, &synset, synset_id,
                    )?));
                }
            }
        }
        None => {}
    }
    Ok(None)
}

/// Calculate the sense key of an entry
/// Pass `None` for `sense_key` for new senses
pub fn get_sense_key<L: Lexicon>(
    wn: &L,
    lemma: &str,
    sense_key: Option<&SenseId>,
    synset: &Synset,
    synset_id: &SynsetId,
) -> Result<SenseId> {
    let ss_type = synset
        .part_of_speech
        .ss_type()
        .ok_or_else(|| LexiconError::NoSenseKeyType(synset.part_of_speech.value().to_string()))?;
    let lex_filenum = wn
        .lex_name_for(synset_id)?
        .and_then(|lex_name| LEX_FILENUMS.get(lex_name.as_str()))
        .map(|x| *x)
        .unwrap_or(99);
    let lex_id = match sense_key {
        Some(sense_key) => extract_lex_id(sense_key),
        None => gen_lex_id(wn, &lemma)?,
    };
    sense_key_with_lex_id(wn, lemma, lex_id, ss_type, lex_filenum, synset)
}

/// The sense key for a given lex id (see [`get_sense_key`], which works that out)
pub(crate) fn get_sense_key_with_lex_id<L: Lexicon>(
    wn: &L,
    lemma: &str,
    lex_id: i32,
    synset: &Synset,
    synset_id: &SynsetId,
) -> Result<SenseId> {
    let ss_type = synset
        .part_of_speech
        .ss_type()
        .ok_or_else(|| LexiconError::NoSenseKeyType(synset.part_of_speech.value().to_string()))?;
    let lex_filenum = wn
        .lex_name_for(synset_id)?
        .and_then(|lex_name| LEX_FILENUMS.get(lex_name.as_str()))
        .map(|x| *x)
        .unwrap_or(99);
    sense_key_with_lex_id(wn, lemma, lex_id, ss_type, lex_filenum, synset)
}

fn sense_key_with_lex_id<L: Lexicon>(
    wn: &L,
    lemma: &str,
    lex_id: i32,
    ss_type: u32,
    lex_filenum: usize,
    synset: &Synset,
) -> Result<SenseId> {
    // Escape literal underscores first so they can't collide with the "_" used below for spaces.
    let lemma = lemma.replace("_", "-lowbar-").replace(" ", "_").replace("&apos", "'").to_lowercase();
    let (head_word, head_id) = if synset.part_of_speech == PartOfSpeech::s {
        get_head_word(wn, synset)?
    } else {
        (String::new(), String::new())
    };
    Ok(SenseId::new(format!(
        "{}%{}:{:02}:{:02}:{}:{}",
        lemma, ss_type, lex_filenum, lex_id, head_word, head_id
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change_manager::{add_entry, ChangeList};
    use crate::wordnet::{Entry, LexiconHashMapBackend, PosKey};

    #[test]
    fn test_lex_id_above_99() {
        assert_eq!(
            extract_lex_id(&SenseId::new("bin_wang%1:99:101::".to_owned())),
            101
        );
    }

    #[test]
    fn test_sense_key_1() {
        let mut lexicon = LexiconHashMapBackend::new();
        let synset = Synset::new(PartOfSpeech::n);
        let entry = Entry::new();
        lexicon
            .insert_entry(
                "foot".to_string(),
                PosKey::new("n".to_string()),
                entry.clone(),
            )
            .unwrap();
        lexicon
            .insert_synset(
                "noun.body".to_string(),
                SynsetId::new("00001740-n"),
                synset.clone(),
            )
            .unwrap();
        assert_eq!(
            SenseId::new("foot%1:08:00::".to_owned()),
            get_sense_key(
                &lexicon,
                "foot",
                None,
                &synset,
                &SynsetId::new("00001740-n")
            )
            .unwrap()
        );
    }

    #[test]
    fn test_adverb_lexfiles_share_file_number_02() {
        assert_eq!(LEX_FILENUMS.get("adv.all"), Some(&2));
        for name in ADV_LEXFILES {
            assert_eq!(LEX_FILENUMS.get(name), Some(&2), "{name}");
        }
        for name in ADV_LEXFILES {
            let mut lexicon = LexiconHashMapBackend::new();
            let synset = Synset::new(PartOfSpeech::r);
            lexicon
                .insert_entry(
                    "zestily".to_string(),
                    PosKey::new("r".to_string()),
                    Entry::new(),
                )
                .unwrap();
            lexicon
                .insert_synset(name.to_string(), SynsetId::new("00001740-r"), synset.clone())
                .unwrap();
            assert_eq!(
                SenseId::new("zestily%4:02:00::".to_owned()),
                get_sense_key(&lexicon, "zestily", None, &synset, &SynsetId::new("00001740-r"))
                    .unwrap(),
                "{name}"
            );
        }
    }

    #[test]
    fn test_sense_key_2() {
        let mut lexicon = LexiconHashMapBackend::new();
        let synset = Synset::new(PartOfSpeech::n);
        let mut entry = Entry::new();
        entry.sense.push(Sense::new(
            SenseId::new("foot%1:08:01::".to_owned()),
            SynsetId::new("00001750-n"),
        ));
        lexicon
            .insert_entry(
                "foot".to_string(),
                PosKey::new("n".to_string()),
                entry.clone(),
            )
            .unwrap();
        lexicon
            .insert_synset(
                "noun.body".to_string(),
                SynsetId::new("00001740-n"),
                synset.clone(),
            )
            .unwrap();
        assert_eq!(
            SenseId::new("foot%1:08:02::".to_owned()),
            get_sense_key(
                &lexicon,
                "foot",
                None,
                &synset,
                &SynsetId::new("00001740-n")
            )
            .unwrap()
        );
    }

    #[test]
    fn test_sense_key_3() {
        let mut lexicon = LexiconHashMapBackend::new();
        let mut synset1 = Synset::new(PartOfSpeech::a);
        synset1.members.push("hot".to_string());
        let mut synset2 = Synset::new(PartOfSpeech::s);
        synset2.similar.push(SynsetId::new("00000001-a"));
        synset1.members.push("scorching".to_string());
        let mut entry1 = Entry::new();
        entry1.sense.push(Sense::new(
            SenseId::new("hot%3:00:01::".to_owned()),
            SynsetId::new("00000001-a"),
        ));
        let mut entry2 = Entry::new();
        entry2.sense.push(Sense::new(
            SenseId::new("scorching%5:00:01:???:".to_owned()),
            SynsetId::new("00000002-s"),
        ));
        lexicon
            .insert_entry(
                "hot".to_string(),
                PosKey::new("a".to_string()),
                entry1.clone(),
            )
            .unwrap();
        lexicon
            .insert_entry(
                "scorching".to_string(),
                PosKey::new("s".to_string()),
                entry2.clone(),
            )
            .unwrap();
        lexicon
            .insert_synset(
                "adj.all".to_string(),
                SynsetId::new("00000001-a"),
                synset1.clone(),
            )
            .unwrap();
        lexicon
            .insert_synset(
                "adj.all".to_string(),
                SynsetId::new("00000002-s"),
                synset2.clone(),
            )
            .unwrap();
        assert_eq!(
            SenseId::new("scorching%5:00:01:hot:01".to_owned()),
            get_sense_key(
                &lexicon,
                "scorching",
                Some(&SenseId::new("scorching%5:00:01:???:".to_owned())),
                &synset2,
                &SynsetId::new("00000002-s")
            )
            .unwrap()
        );
    }

    #[test]
    fn test_sense_key_underscore_space_no_collision() {
        let mut lexicon = LexiconHashMapBackend::new();
        let synset1 = Synset::new(PartOfSpeech::n);
        let synset2 = Synset::new(PartOfSpeech::n);
        let ssid1 = SynsetId::new("00000001-n");
        let ssid2 = SynsetId::new("00000002-n");
        lexicon
            .insert_synset("noun.object".to_string(), ssid1.clone(), synset1.clone())
            .unwrap();
        lexicon
            .insert_synset("noun.object".to_string(), ssid2.clone(), synset2.clone())
            .unwrap();

        let mut change_list = ChangeList::new();
        let id1 = add_entry(
            &mut lexicon,
            ssid1,
            "multi word".to_string(),
            PosKey::new("n".to_string()),
            Vec::new(),
            None,
            &mut change_list,
        )
        .unwrap();
        let id2 = add_entry(
            &mut lexicon,
            ssid2,
            "multi_word".to_string(),
            PosKey::new("n".to_string()),
            Vec::new(),
            None,
            &mut change_list,
        )
        .unwrap();

        assert_eq!(id1, Some(SenseId::new("multi_word%1:17:00::".to_owned())));
        assert_eq!(id2, Some(SenseId::new("multi-lowbar-word%1:17:00::".to_owned())));
        assert_ne!(id1, id2);
    }

    #[test]
    #[allow(non_snake_case)]
    fn test_gen_id() {
        let mut lexicon = LexiconHashMapBackend::new();
        let synset1 = Synset::new(PartOfSpeech::n);
        let synset2 = Synset::new(PartOfSpeech::n);
        let ssid1 = SynsetId::new("00000001-n");
        let ssid2 = SynsetId::new("00000002-n");
        lexicon
            .insert_synset("adj.all".to_string(), ssid1.clone(), synset1.clone())
            .unwrap();
        lexicon
            .insert_synset("adj.all".to_string(), ssid2.clone(), synset2.clone())
            .unwrap();

        let mut change_list = ChangeList::new();
        add_entry(
            &mut lexicon,
            ssid1,
            "hot".to_string(),
            PosKey::new("n".to_string()),
            Vec::new(),
            None,
            &mut change_list,
        )
        .unwrap();
        add_entry(
            &mut lexicon,
            ssid2.clone(),
            "Hot".to_string(),
            PosKey::new("n".to_string()),
            Vec::new(),
            None,
            &mut change_list,
        )
        .unwrap();
        add_entry(
            &mut lexicon,
            ssid2,
            "hot".to_string(),
            PosKey::new("n".to_string()),
            Vec::new(),
            None,
            &mut change_list,
        )
        .unwrap();

        let entry_hot = lexicon.entry_by_lemma("hot").unwrap();
        let entry_Hot = lexicon.entry_by_lemma("Hot").unwrap();

        assert_ne!(entry_hot[0].sense[0].id, entry_Hot[0].sense[0].id);
        assert_ne!(entry_hot[0].sense[1].id, entry_Hot[0].sense[0].id);
    }
}
