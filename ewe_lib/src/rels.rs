use crate::wordnet::PartOfSpeech;

#[derive(Clone,PartialEq,Debug,Eq,Hash)]
#[cfg_attr(feature="redb", derive(speedy::Readable, speedy::Writable))]
pub enum SynsetRelType { 
//  Agent,
    Also,
    Attribute,
//  BeInState,
    Causes,
//  ClassifiedBy,
//  Classifies,
//    CoAgentInstrument,
//    CoAgentPatient,
//    CoAgentResult,
//    CoInstrumentAgent,
//    CoInstrumentPatient,
//    CoInstrumentResult,
//    CoPatientAgent,
//    CoPatientInstrument,
//    CoResultAgent,
//    CoResultInstrument,
//    CoRole,
//    Direction,
    DomainRegion,
    DomainTopic,
    Exemplifies,
    Entails,
//    EqSynonym,
    HasDomainRegion,
    HasDomainTopic,
    IsExemplifiedBy,
    HoloLocation,
    HoloMember,
    HoloPart,
    HoloPortion,
    HoloSubstance,
    Holonym,
    Hypernym,
    Hyponym,
//    InManner,
    InstanceHypernym,
    InstanceHyponym,
//    Instrument,
//    Involved,
//    InvolvedAgent,
//    InvolvedDirection,
//    InvolvedInstrument,
//    InvolvedLocation,
//    InvolvedPatient,
//    InvolvedResult,
//    InvolvedSourceDirection,
//    InvolvedTargetDirection,
    IsCausedBy,
    IsEntailedBy,
//    Location,
//    MannerOf,
    MeroLocation,
    MeroMember,
    MeroPart,
    MeroPortion,
    MeroSubstance,
    Meronym,
    Similar,
    Feminine,
    Masculine,
    Other
//    Patient,
//    RestrictedBy,
//    Restricts,
//    Result,
//    Role,
//    SourceDirection,
// StateOf,
//    TargetDirection,
//    Subevent,
//    IsSubeventOf,
//    Antonym
}

impl SynsetRelType {
    pub fn value(&self) -> &'static str {
        match self {
//            SynsetRelType::Agent => "agent",
            SynsetRelType::Also => "also",
            SynsetRelType::Attribute => "attribute",
            //SynsetRelType::BeInState => "be_in_state",
            SynsetRelType::Causes => "causes",
            //SynsetRelType::ClassifiedBy => "classified_by",
            //SynsetRelType::Classifies => "classifies",
            //SynsetRelType::CoAgentInstrument => "co_agent_instrument",
            //SynsetRelType::CoAgentPatient => "co_agent_patient",
            //SynsetRelType::CoAgentResult => "co_agent_result",
            //SynsetRelType::CoInstrumentAgent => "co_instrument_agent",
            //SynsetRelType::CoInstrumentPatient => "co_instrument_patient",
            //SynsetRelType::CoInstrumentResult => "co_instrument_result",
            //SynsetRelType::CoPatientAgent => "co_patient_agent",
            //SynsetRelType::CoPatientInstrument => "co_patient_instrument",
            //SynsetRelType::CoResultAgent => "co_result_agent",
            //SynsetRelType::CoResultInstrument => "co_result_instrument",
            //SynsetRelType::CoRole => "co_role",
            //SynsetRelType::Direction => "direction",
            SynsetRelType::DomainRegion => "domain_region",
            SynsetRelType::DomainTopic => "domain_topic",
            SynsetRelType::Exemplifies => "exemplifies",
            SynsetRelType::Entails => "entails",
            //SynsetRelType::EqSynonym => "eq_synonym",
            SynsetRelType::HasDomainRegion => "has_domain_region",
            SynsetRelType::HasDomainTopic => "has_domain_topic",
            SynsetRelType::IsExemplifiedBy => "is_exemplified_by",
            SynsetRelType::HoloLocation => "holo_location",
            SynsetRelType::HoloMember => "holo_member",
            SynsetRelType::HoloPart => "holo_part",
            SynsetRelType::HoloPortion => "holo_portion",
            SynsetRelType::HoloSubstance => "holo_substance",
            SynsetRelType::Holonym => "holonym",
            SynsetRelType::Hypernym => "hypernym",
            SynsetRelType::Hyponym => "hyponym",
            //SynsetRelType::InManner => "in_manner",
            SynsetRelType::InstanceHypernym => "instance_hypernym",
            SynsetRelType::InstanceHyponym => "instance_hyponym",
            //SynsetRelType::Instrument => "instrument",
            //SynsetRelType::Involved => "involved",
            //SynsetRelType::InvolvedAgent => "involved_agent",
            //SynsetRelType::InvolvedDirection => "involved_direction",
            //SynsetRelType::InvolvedInstrument => "involved_instrument",
            //SynsetRelType::InvolvedLocation => "involved_location",
            //SynsetRelType::InvolvedPatient => "involved_patient",
            //SynsetRelType::InvolvedResult => "involved_result",
            //SynsetRelType::InvolvedSourceDirection => "involved_source_direction",
            //SynsetRelType::InvolvedTargetDirection => "involved_target_direction",
            SynsetRelType::IsCausedBy => "is_caused_by",
            SynsetRelType::IsEntailedBy => "is_entailed_by",
            //SynsetRelType::Location => "location",
            //SynsetRelType::MannerOf => "manner_of",
            SynsetRelType::MeroLocation => "mero_location",
            SynsetRelType::MeroMember => "mero_member",
            SynsetRelType::MeroPart => "mero_part",
            SynsetRelType::MeroPortion => "mero_portion",
            SynsetRelType::MeroSubstance => "mero_substance",
            SynsetRelType::Meronym => "meronym",
            SynsetRelType::Similar => "similar",
            SynsetRelType::Other => "other",
            SynsetRelType::Feminine => "feminine",
            SynsetRelType::Masculine => "masculine",
            //SynsetRelType::Patient => "patient",
            //SynsetRelType::RestrictedBy => "restricted_by",
            //SynsetRelType::Restricts => "restricts",
            //SynsetRelType::Result => "result",
            //SynsetRelType::Role => "role",
            //SynsetRelType::SourceDirection => "source_direction",
            //SynsetRelType::StateOf => "state_of",
            //SynsetRelType::TargetDirection => "target_direction",
            //SynsetRelType::Subevent => "subevent",
            //SynsetRelType::IsSubeventOf => "is_subevent_of",
            //SynsetRelType::Antonym => "antonym"
        }
    }

    pub fn from(v : &str) -> Option<SynsetRelType> {
        match v {
            //"agent" => Some(SynsetRelType::Agent),
            "also" => Some(SynsetRelType::Also),
            "attribute" => Some(SynsetRelType::Attribute),
            //"be_in_state" => Some(SynsetRelType::BeInState),
            "causes" => Some(SynsetRelType::Causes),
            //"classified_by" => Some(SynsetRelType::ClassifiedBy),
            //"classifies" => Some(SynsetRelType::Classifies),
            //"co_agent_instrument" => Some(SynsetRelType::CoAgentInstrument),
            //"co_agent_patient" => Some(SynsetRelType::CoAgentPatient),
            //"co_agent_result" => Some(SynsetRelType::CoAgentResult),
            //"co_instrument_agent" => Some(SynsetRelType::CoInstrumentAgent),
            //"co_instrument_patient" => Some(SynsetRelType::CoInstrumentPatient),
            //"co_instrument_result" => Some(SynsetRelType::CoInstrumentResult),
            //"co_patient_agent" => Some(SynsetRelType::CoPatientAgent),
            //"co_patient_instrument" => Some(SynsetRelType::CoPatientInstrument),
            //"co_result_agent" => Some(SynsetRelType::CoResultAgent),
            //"co_result_instrument" => Some(SynsetRelType::CoResultInstrument),
            //"co_role" => Some(SynsetRelType::CoRole),
            //"direction" => Some(SynsetRelType::Direction),
            "domain_region" => Some(SynsetRelType::DomainRegion),
            "domain_topic" => Some(SynsetRelType::DomainTopic),
            "exemplifies" => Some(SynsetRelType::Exemplifies),
            "entails" => Some(SynsetRelType::Entails),
            //"eq_synonym" => Some(SynsetRelType::EqSynonym),
            "has_domain_region" => Some(SynsetRelType::HasDomainRegion),
            "has_domain_topic" => Some(SynsetRelType::HasDomainTopic),
            "is_exemplified_by" => Some(SynsetRelType::IsExemplifiedBy),
            "holo_location" => Some(SynsetRelType::HoloLocation),
            "holo_member" => Some(SynsetRelType::HoloMember),
            "holo_part" => Some(SynsetRelType::HoloPart),
            "holo_portion" => Some(SynsetRelType::HoloPortion),
            "holo_substance" => Some(SynsetRelType::HoloSubstance),
            "holonym" => Some(SynsetRelType::Holonym),
            "hypernym" => Some(SynsetRelType::Hypernym),
            "hyponym" => Some(SynsetRelType::Hyponym),
            //"in_manner" => Some(SynsetRelType::InManner),
            "instance_hypernym" => Some(SynsetRelType::InstanceHypernym),
            "instance_hyponym" => Some(SynsetRelType::InstanceHyponym),
            //"instrument" => Some(SynsetRelType::Instrument),
            //"involved" => Some(SynsetRelType::Involved),
            //"involved_agent" => Some(SynsetRelType::InvolvedAgent),
            //"involved_direction" => Some(SynsetRelType::InvolvedDirection),
            //"involved_instrument" => Some(SynsetRelType::InvolvedInstrument),
            //"involved_location" => Some(SynsetRelType::InvolvedLocation),
            //"involved_patient" => Some(SynsetRelType::InvolvedPatient),
            //"involved_result" => Some(SynsetRelType::InvolvedResult),
            //"involved_source_direction" => Some(SynsetRelType::InvolvedSourceDirection),
            //"involved_target_direction" => Some(SynsetRelType::InvolvedTargetDirection),
            "is_caused_by" => Some(SynsetRelType::IsCausedBy),
            "is_entailed_by" => Some(SynsetRelType::IsEntailedBy),
            //"location" => Some(SynsetRelType::Location),
            //"manner_of" => Some(SynsetRelType::MannerOf),
            "mero_location" => Some(SynsetRelType::MeroLocation),
            "mero_member" => Some(SynsetRelType::MeroMember),
            "mero_part" => Some(SynsetRelType::MeroPart),
            "mero_portion" => Some(SynsetRelType::MeroPortion),
            "mero_substance" => Some(SynsetRelType::MeroSubstance),
            "meronym" => Some(SynsetRelType::Meronym),
            "similar" => Some(SynsetRelType::Similar),
            //"other" => Some(SynsetRelType::Other),
            //"patient" => Some(SynsetRelType::Patient),
            //"restricted_by" => Some(SynsetRelType::RestrictedBy),
            //"restricts" => Some(SynsetRelType::Restricts),
            //"result" => Some(SynsetRelType::Result),
            //"role" => Some(SynsetRelType::Role),
            //"source_direction" => Some(SynsetRelType::SourceDirection),
            //"state_of" => Some(SynsetRelType::StateOf),
            //"target_direction" => Some(SynsetRelType::TargetDirection),
            //"subevent" => Some(SynsetRelType::Subevent),
            //"is_subevent_of" => Some(SynsetRelType::IsSubeventOf),
            //"antonym" => Some(SynsetRelType::Antonym),
            "feminine" => Some(SynsetRelType::Feminine),
            "masculine" => Some(SynsetRelType::Masculine),
            _ => None
        }
    }

    pub fn to_yaml(self) -> (bool, YamlSynsetRelType) {
        match self {
            SynsetRelType::Also => (true, YamlSynsetRelType::Also),
            SynsetRelType::Attribute => (true, YamlSynsetRelType::Attribute),
            SynsetRelType::Causes => (true, YamlSynsetRelType::Causes),
            SynsetRelType::DomainRegion => (true, YamlSynsetRelType::DomainRegion),
            SynsetRelType::DomainTopic => (true, YamlSynsetRelType::DomainTopic),
            SynsetRelType::Exemplifies => (true, YamlSynsetRelType::Exemplifies),
            SynsetRelType::Entails => (true, YamlSynsetRelType::Entails),
            SynsetRelType::HasDomainRegion => (false, YamlSynsetRelType::DomainRegion),
            SynsetRelType::HasDomainTopic => (false, YamlSynsetRelType::DomainTopic),
            SynsetRelType::IsExemplifiedBy => (false, YamlSynsetRelType::Exemplifies),
            SynsetRelType::HoloLocation => (false, YamlSynsetRelType::MeroLocation),
            SynsetRelType::HoloMember => (false, YamlSynsetRelType::MeroMember),
            SynsetRelType::HoloPart => (false, YamlSynsetRelType::MeroPart),
            SynsetRelType::HoloPortion => (false, YamlSynsetRelType::MeroPortion),
            SynsetRelType::HoloSubstance => (false, YamlSynsetRelType::MeroSubstance),
            SynsetRelType::Holonym => (false, YamlSynsetRelType::Meronym),
            SynsetRelType::Hypernym => (true, YamlSynsetRelType::Hypernym),
            SynsetRelType::Hyponym => (false, YamlSynsetRelType::Hypernym),
            SynsetRelType::InstanceHypernym => (true, YamlSynsetRelType::InstanceHypernym),
            SynsetRelType::InstanceHyponym => (false, YamlSynsetRelType::InstanceHypernym),
            SynsetRelType::IsCausedBy => (false, YamlSynsetRelType::Causes),
            SynsetRelType::IsEntailedBy => (false, YamlSynsetRelType::Entails),
            SynsetRelType::MeroLocation => (true, YamlSynsetRelType::MeroLocation),
            SynsetRelType::MeroMember => (true, YamlSynsetRelType::MeroMember),
            SynsetRelType::MeroPart => (true, YamlSynsetRelType::MeroPart),
            SynsetRelType::MeroPortion => (true, YamlSynsetRelType::MeroPortion),
            SynsetRelType::MeroSubstance => (true, YamlSynsetRelType::MeroSubstance),
            SynsetRelType::Meronym => (true, YamlSynsetRelType::Meronym),
            SynsetRelType::Similar => (true, YamlSynsetRelType::Similar),
            SynsetRelType::Feminine => (true, YamlSynsetRelType::Feminine),
            SynsetRelType::Masculine => (true, YamlSynsetRelType::Masculine),
            SynsetRelType::Other => (true, YamlSynsetRelType::Other),
        }
    }

    pub fn is_symmetric(&self) -> bool {
        match self {
            SynsetRelType::Similar => true,
            SynsetRelType::Also => true,
            _ => false
        }
    }

    pub fn pos(&self) -> &'static [PartOfSpeech] {
        match self {
            SynsetRelType::Also => &PartOfSpeech::ALL,
            SynsetRelType::Attribute => &[PartOfSpeech::n, PartOfSpeech::a, PartOfSpeech::s],
            SynsetRelType::Causes => &[PartOfSpeech::v], 
            SynsetRelType::DomainRegion => &PartOfSpeech::ALL,
            SynsetRelType::DomainTopic => &PartOfSpeech::ALL,
            SynsetRelType::Exemplifies => &PartOfSpeech::ALL,
            SynsetRelType::Entails => &[PartOfSpeech::v],
            SynsetRelType::HasDomainRegion => &PartOfSpeech::ALL,
            SynsetRelType::HasDomainTopic => &PartOfSpeech::ALL,
            SynsetRelType::IsExemplifiedBy => &PartOfSpeech::ALL,
            SynsetRelType::HoloLocation => &[PartOfSpeech::n],
            SynsetRelType::HoloMember => &[PartOfSpeech::n],
            SynsetRelType::HoloPart => &[PartOfSpeech::n],
            SynsetRelType::HoloPortion => &[PartOfSpeech::n],
            SynsetRelType::HoloSubstance => &[PartOfSpeech::n],
            SynsetRelType::Holonym => &[PartOfSpeech::n],
            SynsetRelType::Hypernym => &[PartOfSpeech::n, PartOfSpeech::v],
            SynsetRelType::Hyponym => &[PartOfSpeech::n, PartOfSpeech::v],
            SynsetRelType::InstanceHypernym => &[PartOfSpeech::n],
            SynsetRelType::InstanceHyponym => &[PartOfSpeech::n],
            SynsetRelType::IsCausedBy => &[PartOfSpeech::v],
            SynsetRelType::IsEntailedBy => &[PartOfSpeech::v],
            SynsetRelType::MeroLocation => &[PartOfSpeech::n],
            SynsetRelType::MeroMember => &[PartOfSpeech::n],
            SynsetRelType::MeroPart => &[PartOfSpeech::n],
            SynsetRelType::MeroPortion => &[PartOfSpeech::n],
            SynsetRelType::MeroSubstance => &[PartOfSpeech::n],
            SynsetRelType::Meronym => &[PartOfSpeech::n],
            SynsetRelType::Similar => &[PartOfSpeech::v, PartOfSpeech::a, PartOfSpeech::s],
            SynsetRelType::Feminine => &[PartOfSpeech::n],
            SynsetRelType::Masculine => &[PartOfSpeech::n],
            SynsetRelType::Other => &PartOfSpeech::ALL
        }
    }

    /// The classic Princeton WNDB pointer symbol for this relation, or `None` if WNDB has no
    /// symbol for it at all (the format predates - and can't represent - the newer GWA relation
    /// kinds: generic `holonym`/`meronym`/`*_location`/`*_portion`, `feminine`/`masculine`/
    /// `other`, and the never-directly-stored `is_caused_by`/`is_entailed_by`). `pos` only matters
    /// for `Similar`, whose symbol depends on whether the source synset is a verb - mirrors
    /// `PointerType.toWN` in `gwn-scala-api`'s `wndb.scala`.
    pub fn wndb_pointer(&self, pos: &PartOfSpeech) -> Option<&'static str> {
        match self {
            SynsetRelType::Also => Some("^"),
            SynsetRelType::Attribute => Some("="),
            SynsetRelType::Causes => Some(">"),
            SynsetRelType::DomainRegion => Some(";r"),
            SynsetRelType::DomainTopic => Some(";c"),
            SynsetRelType::Exemplifies => Some(";u"),
            SynsetRelType::Entails => Some("*"),
            SynsetRelType::HasDomainRegion => Some("-r"),
            SynsetRelType::HasDomainTopic => Some("-c"),
            SynsetRelType::IsExemplifiedBy => Some("-u"),
            SynsetRelType::HoloMember => Some("#m"),
            SynsetRelType::HoloPart => Some("#p"),
            SynsetRelType::HoloSubstance => Some("#s"),
            SynsetRelType::Hypernym => Some("@"),
            SynsetRelType::Hyponym => Some("~"),
            SynsetRelType::InstanceHypernym => Some("@i"),
            SynsetRelType::InstanceHyponym => Some("~i"),
            SynsetRelType::MeroMember => Some("%m"),
            SynsetRelType::MeroPart => Some("%p"),
            SynsetRelType::MeroSubstance => Some("%s"),
            SynsetRelType::Similar => {
                if *pos == PartOfSpeech::v {
                    Some("$")
                } else {
                    Some("&")
                }
            }
            SynsetRelType::HoloLocation
            | SynsetRelType::HoloPortion
            | SynsetRelType::Holonym
            | SynsetRelType::MeroLocation
            | SynsetRelType::MeroPortion
            | SynsetRelType::Meronym
            | SynsetRelType::Feminine
            | SynsetRelType::Masculine
            | SynsetRelType::Other
            | SynsetRelType::IsCausedBy
            | SynsetRelType::IsEntailedBy => None,
        }
    }

    /// The relation types that are never stored as such (`hyponym`, `holo_member`, ...): each
    /// is the inverse of one that is. They can still be written in the YAML of the `separate`
    /// names layout, see `Synset::inverse_rel_targets`.
    pub const INVERSE_ONLY: [SynsetRelType; 13] = [
        SynsetRelType::HasDomainRegion, SynsetRelType::HasDomainTopic,
        SynsetRelType::HoloLocation, SynsetRelType::HoloMember, SynsetRelType::HoloPart,
        SynsetRelType::HoloPortion, SynsetRelType::HoloSubstance, SynsetRelType::Holonym,
        SynsetRelType::Hyponym, SynsetRelType::InstanceHyponym, SynsetRelType::IsCausedBy,
        SynsetRelType::IsEntailedBy, SynsetRelType::IsExemplifiedBy,
    ];

    pub fn inverse(&self) -> Option<SynsetRelType> {
        match self {
            SynsetRelType::Also => Some(SynsetRelType::Also),
            SynsetRelType::Attribute => Some(SynsetRelType::Attribute),
            SynsetRelType::Causes => Some(SynsetRelType::IsCausedBy),
            SynsetRelType::DomainRegion => Some(SynsetRelType::HasDomainRegion),
            SynsetRelType::DomainTopic => Some(SynsetRelType::HasDomainTopic),
            SynsetRelType::Exemplifies => Some(SynsetRelType::IsExemplifiedBy),
            SynsetRelType::Entails => Some(SynsetRelType::IsEntailedBy),
            SynsetRelType::HasDomainRegion => Some(SynsetRelType::DomainRegion),
            SynsetRelType::HasDomainTopic => Some(SynsetRelType::DomainTopic),
            SynsetRelType::IsExemplifiedBy => Some(SynsetRelType::Exemplifies),
            SynsetRelType::HoloLocation => Some(SynsetRelType::MeroLocation),
            SynsetRelType::HoloMember => Some(SynsetRelType::MeroMember),
            SynsetRelType::HoloPart => Some(SynsetRelType::MeroPart),
            SynsetRelType::HoloPortion => Some(SynsetRelType::MeroPortion),
            SynsetRelType::HoloSubstance => Some(SynsetRelType::MeroSubstance),
            SynsetRelType::Holonym => Some(SynsetRelType::Meronym),
            SynsetRelType::Hypernym => Some(SynsetRelType::Hyponym),
            SynsetRelType::Hyponym => Some(SynsetRelType::Hypernym),
            SynsetRelType::InstanceHypernym => Some(SynsetRelType::InstanceHyponym),
            SynsetRelType::InstanceHyponym => Some(SynsetRelType::InstanceHypernym),
            SynsetRelType::IsCausedBy => Some(SynsetRelType::Causes),
            SynsetRelType::IsEntailedBy => Some(SynsetRelType::Entails),
            SynsetRelType::MeroLocation => Some(SynsetRelType::HoloLocation),
            SynsetRelType::MeroMember => Some(SynsetRelType::HoloMember),
            SynsetRelType::MeroPart => Some(SynsetRelType::HoloPart),
            SynsetRelType::MeroPortion => Some(SynsetRelType::HoloPortion),
            SynsetRelType::MeroSubstance => Some(SynsetRelType::HoloSubstance),
            SynsetRelType::Meronym => Some(SynsetRelType::Holonym),
            SynsetRelType::Similar => Some(SynsetRelType::Similar),
            _ => None
        }
    }
}

pub enum YamlSynsetRelType {
    //Agent,
    Also,
    Attribute,
    //BeInState,
    Causes,
    //Classifies,
    //CoAgentInstrument,
    //CoAgentPatient,
    //CoAgentResult,
    //CoPatientInstrument,
    //CoResultInstrument,
    //CoRole,
    //Direction,
    DomainRegion,
    DomainTopic,
    Exemplifies,
    Entails,
    //EqSynonym,
    Hypernym,
    InstanceHypernym,
    //Instrument,
    //Location,
    //MannerOf,
    MeroLocation,
    MeroMember,
    MeroPart,
    MeroPortion,
    MeroSubstance,
    Meronym,
    Similar,
    Feminine,
    Masculine,
    Other
    //Patient,
    //Restricts,
    //Result,
    //Role,
    //SourceDirection,
    //TargetDirection,
    //Subevent,
    //Antonym
}

impl YamlSynsetRelType {
    /// The (canonical-direction) `SynsetRelType` this stored relation type corresponds to.
    pub fn to_synset_rel(&self) -> SynsetRelType {
        match self {
            YamlSynsetRelType::Also => SynsetRelType::Also,
            YamlSynsetRelType::Attribute => SynsetRelType::Attribute,
            YamlSynsetRelType::Causes => SynsetRelType::Causes,
            YamlSynsetRelType::DomainRegion => SynsetRelType::DomainRegion,
            YamlSynsetRelType::DomainTopic => SynsetRelType::DomainTopic,
            YamlSynsetRelType::Exemplifies => SynsetRelType::Exemplifies,
            YamlSynsetRelType::Entails => SynsetRelType::Entails,
            YamlSynsetRelType::Hypernym => SynsetRelType::Hypernym,
            YamlSynsetRelType::InstanceHypernym => SynsetRelType::InstanceHypernym,
            YamlSynsetRelType::MeroLocation => SynsetRelType::MeroLocation,
            YamlSynsetRelType::MeroMember => SynsetRelType::MeroMember,
            YamlSynsetRelType::MeroPart => SynsetRelType::MeroPart,
            YamlSynsetRelType::MeroPortion => SynsetRelType::MeroPortion,
            YamlSynsetRelType::MeroSubstance => SynsetRelType::MeroSubstance,
            YamlSynsetRelType::Meronym => SynsetRelType::Meronym,
            YamlSynsetRelType::Similar => SynsetRelType::Similar,
            YamlSynsetRelType::Feminine => SynsetRelType::Feminine,
            YamlSynsetRelType::Masculine => SynsetRelType::Masculine,
            YamlSynsetRelType::Other => SynsetRelType::Other,
        }
    }
}

//lazy_static! {
//    static ref INVERSE_SYNSET_RELS : HashMap<SynsetRelType, SynsetRelType> = {
//        let mut map = HashMap::new();
//        //map.insert(SynsetRelType::Agent, SynsetRelType::InvolvedAgent);
//        map.insert(SynsetRelType::Also, SynsetRelType::Also);
//        //map.insert(SynsetRelType::Antonym, SynsetRelType::Antonym);
//        map.insert(SynsetRelType::Attribute, SynsetRelType::Attribute);
//        //map.insert(SynsetRelType::BeInState, SynsetRelType::StateOf);
//        map.insert(SynsetRelType::Causes, SynsetRelType::IsCausedBy);
//        //map.insert(SynsetRelType::ClassifiedBy, SynsetRelType::Classifies);
//        //map.insert(SynsetRelType::Classifies, SynsetRelType::ClassifiedBy);
//        //map.insert(SynsetRelType::CoAgentInstrument, SynsetRelType::CoInstrumentAgent);
//        //map.insert(SynsetRelType::CoAgentPatient, SynsetRelType::CoPatientAgent);
//        //map.insert(SynsetRelType::CoAgentResult, SynsetRelType::CoResultAgent);
//        //map.insert(SynsetRelType::CoInstrumentAgent, SynsetRelType::CoAgentInstrument);
//        //map.insert(SynsetRelType::CoInstrumentPatient, SynsetRelType::CoPatientInstrument);
//        //map.insert(SynsetRelType::CoInstrumentResult, SynsetRelType::CoResultInstrument);
//        //map.insert(SynsetRelType::CoPatientAgent, SynsetRelType::CoAgentPatient);
//        //map.insert(SynsetRelType::CoPatientInstrument, SynsetRelType::CoInstrumentPatient);
//        //map.insert(SynsetRelType::CoResultAgent, SynsetRelType::CoAgentResult);
//        //map.insert(SynsetRelType::CoResultInstrument, SynsetRelType::CoInstrumentResult);
//        //map.insert(SynsetRelType::CoRole, SynsetRelType::CoRole);
//        //map.insert(SynsetRelType::Direction, SynsetRelType::InvolvedDirection);
//        map.insert(SynsetRelType::DomainRegion, SynsetRelType::HasDomainRegion);
//        map.insert(SynsetRelType::DomainTopic, SynsetRelType::HasDomainTopic);
//        map.insert(SynsetRelType::Entails, SynsetRelType::IsEntailedBy);
//        //map.insert(SynsetRelType::EqSynonym, SynsetRelType::EqSynonym);
//        map.insert(SynsetRelType::Exemplifies, SynsetRelType::IsExemplifiedBy);
//        map.insert(SynsetRelType::HasDomainRegion, SynsetRelType::DomainRegion);
//        map.insert(SynsetRelType::HasDomainTopic, SynsetRelType::DomainTopic);
//        map.insert(SynsetRelType::HoloLocation, SynsetRelType::MeroLocation);
//        map.insert(SynsetRelType::HoloMember, SynsetRelType::MeroMember);
//        map.insert(SynsetRelType::HoloPart, SynsetRelType::MeroPart);
//        map.insert(SynsetRelType::HoloPortion, SynsetRelType::MeroPortion);
//        map.insert(SynsetRelType::HoloSubstance, SynsetRelType::MeroSubstance);
//        map.insert(SynsetRelType::Holonym, SynsetRelType::Meronym);
//        map.insert(SynsetRelType::Hypernym, SynsetRelType::Hyponym);
//        map.insert(SynsetRelType::Hyponym, SynsetRelType::Hypernym);
//        //map.insert(SynsetRelType::InManner, SynsetRelType::MannerOf);
//        map.insert(SynsetRelType::InstanceHypernym, SynsetRelType::InstanceHyponym);
//        map.insert(SynsetRelType::InstanceHyponym, SynsetRelType::InstanceHypernym);
//        //map.insert(SynsetRelType::Instrument, SynsetRelType::InvolvedInstrument);
//        //map.insert(SynsetRelType::Involved, SynsetRelType::Role);
//        //map.insert(SynsetRelType::InvolvedAgent, SynsetRelType::Agent);
//        //map.insert(SynsetRelType::InvolvedDirection, SynsetRelType::Direction);
//        //map.insert(SynsetRelType::InvolvedInstrument, SynsetRelType::Instrument);
//        //map.insert(SynsetRelType::InvolvedLocation, SynsetRelType::Location);
//        //map.insert(SynsetRelType::InvolvedPatient, SynsetRelType::Patient);
//        //map.insert(SynsetRelType::InvolvedResult, SynsetRelType::Result);
//        //map.insert(SynsetRelType::InvolvedSourceDirection, SynsetRelType::SourceDirection);
//        //map.insert(SynsetRelType::InvolvedTargetDirection, SynsetRelType::TargetDirection);
//        map.insert(SynsetRelType::IsCausedBy, SynsetRelType::Causes);
//        map.insert(SynsetRelType::IsEntailedBy, SynsetRelType::Entails);
//        map.insert(SynsetRelType::IsExemplifiedBy, SynsetRelType::Exemplifies);
//        //map.insert(SynsetRelType::IsSubeventOf, SynsetRelType::Subevent);
//        //map.insert(SynsetRelType::Location, SynsetRelType::InvolvedLocation);
//        //map.insert(SynsetRelType::MannerOf, SynsetRelType::InManner);
//        map.insert(SynsetRelType::MeroLocation, SynsetRelType::HoloLocation);
//        map.insert(SynsetRelType::MeroMember, SynsetRelType::HoloMember);
//        map.insert(SynsetRelType::MeroPart, SynsetRelType::HoloPart);
//        map.insert(SynsetRelType::MeroPortion, SynsetRelType::HoloPortion);
//        map.insert(SynsetRelType::MeroSubstance, SynsetRelType::HoloSubstance);
//        map.insert(SynsetRelType::Meronym, SynsetRelType::Holonym);
//        //map.insert(SynsetRelType::Patient, SynsetRelType::InvolvedPatient);
//        //map.insert(SynsetRelType::RestrictedBy, SynsetRelType::Restricts);
//        //map.insert(SynsetRelType::Restricts, SynsetRelType::RestrictedBy);
//        //map.insert(SynsetRelType::Result, SynsetRelType::InvolvedResult);
//        //map.insert(SynsetRelType::Role, SynsetRelType::Involved);
//        map.insert(SynsetRelType::Similar, SynsetRelType::Similar);
//        //map.insert(SynsetRelType::SourceDirection, SynsetRelType::InvolvedSourceDirection);
//        //map.insert(SynsetRelType::StateOf, SynsetRelType::BeInState);
//        //map.insert(SynsetRelType::Subevent, SynsetRelType::IsSubeventOf);
//        //map.insert(SynsetRelType::TargetDirection, SynsetRelType::InvolvedTargetDirection);
//        map
//    };
//}

#[derive(Clone,PartialEq,Debug,Eq,Hash)]
#[cfg_attr(feature="redb", derive(speedy::Readable, speedy::Writable))]
pub enum SenseRelType {
    Antonym,
    Also,
    Participle,
    Pertainym,
    Derivation,
    DomainTopic,
    HasDomainTopic,
    DomainRegion,
    HasDomainRegion,
    Exemplifies,
    IsExemplifiedBy,
    Similar,
    Collocation,
    Agent,
    Material,
    Event,
    Instrument,
    Location,
    ByMeansOf,
    Undergoer,
    Property,
    Result,
    State,
    Uses,
    Destination,
    BodyPart,
    Vehicle,
    Other
}

impl SenseRelType {
    pub fn value(&self) -> &'static str {
        match self { 
            SenseRelType::Antonym => "antonym",
            SenseRelType::Also => "also",
            SenseRelType::Participle => "participle",
            SenseRelType::Pertainym => "pertainym",
            SenseRelType::Derivation => "derivation",
            SenseRelType::DomainTopic => "domain_topic",
            SenseRelType::HasDomainTopic => "has_domain_topic",
            SenseRelType::DomainRegion => "domain_region",
            SenseRelType::HasDomainRegion => "has_domain_region",
            SenseRelType::Exemplifies => "exemplifies",
            SenseRelType::IsExemplifiedBy => "is_exemplified_by",
            SenseRelType::Similar => "similar",
            SenseRelType::Collocation => "collocation",
            SenseRelType::Other => "other",
            SenseRelType::Agent => "agent",
            SenseRelType::Material => "material",
            SenseRelType::Event => "event",
            SenseRelType::Instrument => "instrument",
            SenseRelType::Location => "location",
            SenseRelType::ByMeansOf => "by_means_of",
            SenseRelType::Undergoer => "undergoer",
            SenseRelType::Property => "property",
            SenseRelType::Result => "result",
            SenseRelType::State => "state",
            SenseRelType::Uses => "uses",
            SenseRelType::Destination => "destination",
            SenseRelType::BodyPart => "body_part",
            SenseRelType::Vehicle => "vehicle"
         }
    }

    pub fn from(v : &str) -> Option<SenseRelType> {
        match v {
            "antonym" => Some(SenseRelType::Antonym),
            "also" => Some(SenseRelType::Also),
            "participle" => Some(SenseRelType::Participle),
            "pertainym" => Some(SenseRelType::Pertainym),
            "derivation" => Some(SenseRelType::Derivation),
            "domain_topic" => Some(SenseRelType::DomainTopic),
            "has_domain_topic" => Some(SenseRelType::HasDomainTopic),
            "domain_region" => Some(SenseRelType::DomainRegion),
            "has_domain_region" => Some(SenseRelType::HasDomainRegion),
            "exemplifies" => Some(SenseRelType::Exemplifies),
            "exemplifies_sense" => Some(SenseRelType::Exemplifies),
            "is_exemplified_by" => Some(SenseRelType::IsExemplifiedBy),
            "is_exemplified_by_sense" => Some(SenseRelType::IsExemplifiedBy),
            "similar" => Some(SenseRelType::Similar),
            "collocation" => Some(SenseRelType::Collocation),
            "other" => Some(SenseRelType::Other),
            "agent" => Some(SenseRelType::Agent),
            "material" => Some(SenseRelType::Material),
            "event" => Some(SenseRelType::Event),
            "instrument" => Some(SenseRelType::Instrument),
            "location" => Some(SenseRelType::Location),
            "by_means_of" => Some(SenseRelType::ByMeansOf),
            "undergoer" => Some(SenseRelType::Undergoer),
            "property" => Some(SenseRelType::Property),
            "result" => Some(SenseRelType::Result),
            "state" => Some(SenseRelType::State),
            "uses" => Some(SenseRelType::Uses),
            "destination" => Some(SenseRelType::Destination),
            "body_part" => Some(SenseRelType::BodyPart),
            "vehicle" => Some(SenseRelType::Vehicle),
            _ => {
                None
            }
        }
    }
    
    /// The sense relations that are not their own inverse. In the YAML of the `separate`
    /// names layout the sense a relation points at lists the senses that have it under the
    /// key `inverse_key()` gives.
    pub const HAS_INVERSE_KEY: [SenseRelType; 20] = [
        SenseRelType::Participle,
        SenseRelType::Pertainym,
        SenseRelType::DomainTopic,
        SenseRelType::DomainRegion,
        SenseRelType::Exemplifies,
        SenseRelType::Other,
        SenseRelType::Agent,
        SenseRelType::Material,
        SenseRelType::Event,
        SenseRelType::Instrument,
        SenseRelType::Location,
        SenseRelType::ByMeansOf,
        SenseRelType::Undergoer,
        SenseRelType::Property,
        SenseRelType::Result,
        SenseRelType::State,
        SenseRelType::Uses,
        SenseRelType::Destination,
        SenseRelType::BodyPart,
        SenseRelType::Vehicle,
    ];

    /// The YAML key under which a sense lists the senses that have this relation to it: the
    /// existing inverse name where there is one (`has_domain_topic`, `is_exemplified_by`), else
    /// `is_<relation>_of` (`is_pertainym_of`). `None` for the symmetric relations, which are
    /// written on both senses.
    pub fn inverse_key(&self) -> Option<&'static str> {
        match self {
            SenseRelType::Participle => Some("is_participle_of"),
            SenseRelType::Pertainym => Some("is_pertainym_of"),
            SenseRelType::DomainTopic => Some("has_domain_topic"),
            SenseRelType::DomainRegion => Some("has_domain_region"),
            SenseRelType::Exemplifies => Some("is_exemplified_by"),
            SenseRelType::Other => Some("is_other_of"),
            SenseRelType::Agent => Some("is_agent_of"),
            SenseRelType::Material => Some("is_material_of"),
            SenseRelType::Event => Some("is_event_of"),
            SenseRelType::Instrument => Some("is_instrument_of"),
            SenseRelType::Location => Some("is_location_of"),
            SenseRelType::ByMeansOf => Some("is_by_means_of_of"),
            SenseRelType::Undergoer => Some("is_undergoer_of"),
            SenseRelType::Property => Some("is_property_of"),
            SenseRelType::Result => Some("is_result_of"),
            SenseRelType::State => Some("is_state_of"),
            SenseRelType::Uses => Some("is_uses_of"),
            SenseRelType::Destination => Some("is_destination_of"),
            SenseRelType::BodyPart => Some("is_body_part_of"),
            SenseRelType::Vehicle => Some("is_vehicle_of"),
            _ => None,
        }
    }

    pub fn is_symmetric(&self) -> bool {
        *self == SenseRelType::Antonym ||
            *self == SenseRelType::Similar ||
            *self == SenseRelType::Also ||
            *self == SenseRelType::Collocation ||
            *self == SenseRelType::Derivation
    }

    /// Whether this relation is marked "sense-synset" in the GWA spec - i.e.
    /// its target may be a bare synset rather than a specific sense.
    pub fn allows_synset_target(&self) -> bool {
        matches!(
            self,
            SenseRelType::DomainTopic
                | SenseRelType::DomainRegion
                | SenseRelType::Exemplifies
                | SenseRelType::Other
        )
    }

    pub fn pos(&self) -> &'static [PartOfSpeech] {
        match self {
            SenseRelType::Antonym => &PartOfSpeech::ALL,
            SenseRelType::Also => &PartOfSpeech::ALL,
            SenseRelType::Participle => &[PartOfSpeech::a, PartOfSpeech::s],
            SenseRelType::Pertainym => &[PartOfSpeech::a, PartOfSpeech::r, PartOfSpeech::s],
            SenseRelType::Derivation => &PartOfSpeech::ALL,
            SenseRelType::DomainTopic => &PartOfSpeech::ALL,
            SenseRelType::HasDomainTopic => &PartOfSpeech::ALL,
            SenseRelType::DomainRegion => &PartOfSpeech::ALL,
            SenseRelType::HasDomainRegion => &PartOfSpeech::ALL,
            SenseRelType::Exemplifies => &PartOfSpeech::ALL,
            SenseRelType::IsExemplifiedBy => &PartOfSpeech::ALL,
            SenseRelType::Similar => &[PartOfSpeech::v, PartOfSpeech::a, PartOfSpeech::s],
            SenseRelType::Collocation => &PartOfSpeech::ALL,
            SenseRelType::Other => &PartOfSpeech::ALL,
            SenseRelType::Agent => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Material => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Event => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Instrument => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Location => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::ByMeansOf => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Undergoer => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Property => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Result => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::State => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Uses => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Destination => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::BodyPart => &[PartOfSpeech::n, PartOfSpeech::v],
            SenseRelType::Vehicle => &[PartOfSpeech::n, PartOfSpeech::v],

        }
    }

    /// The classic Princeton WNDB pointer symbol for this relation, or `None` for the newer
    /// GWA semantic-role relations (`agent`/`material`/`event`/... and `other`) WNDB has no
    /// symbol for at all. `pos` only matters for `Similar` - see
    /// [`SynsetRelType::wndb_pointer`], whose doc comment this mirrors.
    pub fn wndb_pointer(&self, pos: &PartOfSpeech) -> Option<&'static str> {
        match self {
            SenseRelType::Antonym => Some("!"),
            SenseRelType::Also => Some("^"),
            SenseRelType::Participle => Some("<"),
            SenseRelType::Pertainym => Some("\\"),
            SenseRelType::Derivation => Some("+"),
            SenseRelType::DomainTopic => Some(";c"),
            SenseRelType::HasDomainTopic => Some("-c"),
            SenseRelType::DomainRegion => Some(";r"),
            SenseRelType::HasDomainRegion => Some("-r"),
            SenseRelType::Exemplifies => Some(";u"),
            SenseRelType::IsExemplifiedBy => Some("-u"),
            SenseRelType::Similar => {
                if *pos == PartOfSpeech::v {
                    Some("$")
                } else {
                    Some("&")
                }
            }
            SenseRelType::Collocation
            | SenseRelType::Agent
            | SenseRelType::Material
            | SenseRelType::Event
            | SenseRelType::Instrument
            | SenseRelType::Location
            | SenseRelType::ByMeansOf
            | SenseRelType::Undergoer
            | SenseRelType::Property
            | SenseRelType::Result
            | SenseRelType::State
            | SenseRelType::Uses
            | SenseRelType::Destination
            | SenseRelType::BodyPart
            | SenseRelType::Vehicle
            | SenseRelType::Other => None,
        }
    }

    /// Get the inverse of the relation, for relations that are
    /// not directly stored
    pub fn inverse(&self) -> Option<SenseRelType> {
        match self {
            SenseRelType::Antonym => Some(SenseRelType::Antonym),
            SenseRelType::Also => Some(SenseRelType::Also),
            SenseRelType::DomainTopic => Some(SenseRelType::HasDomainTopic),
            SenseRelType::HasDomainTopic => Some(SenseRelType::DomainTopic),
            SenseRelType::DomainRegion => Some(SenseRelType::HasDomainRegion),
            SenseRelType::HasDomainRegion => Some(SenseRelType::DomainRegion),
            SenseRelType::Exemplifies => Some(SenseRelType::IsExemplifiedBy),
            SenseRelType::IsExemplifiedBy => Some(SenseRelType::Exemplifies),
            SenseRelType::Similar => Some(SenseRelType::Similar),
            SenseRelType::Collocation => Some(SenseRelType::Collocation),
            _ => None
        }
    }

    /// Whether this relation is stored as-is on the source sense (`true`), or
    /// must instead be stored as its canonical inverse with source/target swapped
    /// (`false`) - the OEWN format only persists a subset of relation kinds.
    pub fn to_canonical(self) -> (bool, SenseRelType) {
        match self {
            SenseRelType::HasDomainTopic => (false, SenseRelType::DomainTopic),
            SenseRelType::HasDomainRegion => (false, SenseRelType::DomainRegion),
            SenseRelType::IsExemplifiedBy => (false, SenseRelType::Exemplifies),
            other => (true, other),
        }
    }
}

#[cfg(test)]
mod inverse_key_tests {
    use super::*;

    #[test]
    fn test_inverse_keys_of_sense_relations() {
        assert_eq!(SenseRelType::Pertainym.inverse_key(), Some("is_pertainym_of"));
        assert_eq!(SenseRelType::Agent.inverse_key(), Some("is_agent_of"));
        assert_eq!(SenseRelType::Event.inverse_key(), Some("is_event_of"));
        // the ones that already have an inverse name keep it
        assert_eq!(SenseRelType::DomainTopic.inverse_key(), Some("has_domain_topic"));
        assert_eq!(SenseRelType::DomainRegion.inverse_key(), Some("has_domain_region"));
        assert_eq!(SenseRelType::Exemplifies.inverse_key(), Some("is_exemplified_by"));
        // a symmetric relation is its own inverse
        for rel in [SenseRelType::Antonym, SenseRelType::Derivation, SenseRelType::Similar, SenseRelType::Also,
                    SenseRelType::Collocation] {
            assert_eq!(rel.inverse_key(), None);
            assert!(!SenseRelType::HAS_INVERSE_KEY.contains(&rel));
        }
        // every key is distinct
        let keys: std::collections::HashSet<_> =
            SenseRelType::HAS_INVERSE_KEY.iter().filter_map(|r| r.inverse_key()).collect();
        assert_eq!(keys.len(), SenseRelType::HAS_INVERSE_KEY.len());
    }
}
