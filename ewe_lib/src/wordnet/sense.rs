use crate::rels::SenseRelType;
use crate::wordnet::util::{escape_yaml_string, format_confidence, write_prop_sense};
use crate::wordnet::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::io::Write;
use std::result;

#[derive(Debug, PartialEq, Serialize, Deserialize, Clone)]
#[cfg_attr(feature = "redb", derive(speedy::Readable, speedy::Writable))]
pub struct Sense {
    pub id: SenseId,
    pub synset: SynsetId,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adjposition: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subcat: Vec<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub antonym: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub participle: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pertainym: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub derivation: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain_topic: ScoredVec<UnresolvedSenseOrSynsetId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub domain_region: ScoredVec<UnresolvedSenseOrSynsetId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exemplifies: ScoredVec<UnresolvedSenseOrSynsetId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub similar: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub collocation: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other: ScoredVec<UnresolvedSenseOrSynsetId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agent: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub material: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub event: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub instrument: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub location: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub by_means_of: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub undergoer: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub property: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub result: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub state: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uses: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub destination: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub body_part: ScoredVec<SenseId>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vehicle: ScoredVec<SenseId>,

    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    sent: Vec<String>,

    // The senses that have a relation to this one, written on this sense in the `separate`
    // names layout (see `names_layout`): `is_pertainym_of` lists the senses with a `pertainym`
    // relation to this one, and so on. They are only ever read from YAML: loading gives each
    // listed sense the ordinary relation, so they are empty in a loaded lexicon and never
    // stored in the database.
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_participle_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_pertainym_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub has_domain_topic: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub has_domain_region: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_exemplified_by: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_other_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_agent_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_material_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_event_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_instrument_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_location_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_by_means_of_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_undergoer_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_property_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_result_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_state_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_uses_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_destination_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_body_part_of: ScoredVec<SenseId>,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature="redb", speedy(skip))]
    pub is_vehicle_of: ScoredVec<SenseId>,
}

impl Sense {
    pub fn new(id: SenseId, synset: SynsetId) -> Sense {
        Sense {
            id,
            synset,
            subcat: Vec::new(),
            antonym: Vec::new().into(),
            also: Vec::new().into(),
            participle: Vec::new().into(),
            pertainym: Vec::new().into(),
            derivation: Vec::new().into(),
            domain_topic: Vec::new().into(),
            domain_region: Vec::new().into(),
            exemplifies: Vec::new().into(),
            similar: Vec::new().into(),
            collocation: Vec::new().into(),
            other: Vec::new().into(),
            agent: Vec::new().into(),
            material: Vec::new().into(),
            event: Vec::new().into(),
            instrument: Vec::new().into(),
            location: Vec::new().into(),
            by_means_of: Vec::new().into(),
            undergoer: Vec::new().into(),
            property: Vec::new().into(),
            result: Vec::new().into(),
            state: Vec::new().into(),
            uses: Vec::new().into(),
            destination: Vec::new().into(),
            body_part: Vec::new().into(),
            vehicle: Vec::new().into(),
            adjposition: None,
            confidence: None,
            sent: Vec::new(),
            is_participle_of: Vec::new().into(),
            is_pertainym_of: Vec::new().into(),
            has_domain_topic: Vec::new().into(),
            has_domain_region: Vec::new().into(),
            is_exemplified_by: Vec::new().into(),
            is_other_of: Vec::new().into(),
            is_agent_of: Vec::new().into(),
            is_material_of: Vec::new().into(),
            is_event_of: Vec::new().into(),
            is_instrument_of: Vec::new().into(),
            is_location_of: Vec::new().into(),
            is_by_means_of_of: Vec::new().into(),
            is_undergoer_of: Vec::new().into(),
            is_property_of: Vec::new().into(),
            is_result_of: Vec::new().into(),
            is_state_of: Vec::new().into(),
            is_uses_of: Vec::new().into(),
            is_destination_of: Vec::new().into(),
            is_body_part_of: Vec::new().into(),
            is_vehicle_of: Vec::new().into(),
        }
    }

    /// The senses that have the relation `rel` to this one, as read from the YAML of the
    /// `separate` names layout. `None` for a relation that is its own inverse.
    pub(crate) fn inverse_sources(&self, rel: &SenseRelType) -> Option<&ScoredVec<SenseId>> {
        match rel {
            SenseRelType::Participle => Some(&self.is_participle_of),
            SenseRelType::Pertainym => Some(&self.is_pertainym_of),
            SenseRelType::DomainTopic => Some(&self.has_domain_topic),
            SenseRelType::DomainRegion => Some(&self.has_domain_region),
            SenseRelType::Exemplifies => Some(&self.is_exemplified_by),
            SenseRelType::Other => Some(&self.is_other_of),
            SenseRelType::Agent => Some(&self.is_agent_of),
            SenseRelType::Material => Some(&self.is_material_of),
            SenseRelType::Event => Some(&self.is_event_of),
            SenseRelType::Instrument => Some(&self.is_instrument_of),
            SenseRelType::Location => Some(&self.is_location_of),
            SenseRelType::ByMeansOf => Some(&self.is_by_means_of_of),
            SenseRelType::Undergoer => Some(&self.is_undergoer_of),
            SenseRelType::Property => Some(&self.is_property_of),
            SenseRelType::Result => Some(&self.is_result_of),
            SenseRelType::State => Some(&self.is_state_of),
            SenseRelType::Uses => Some(&self.is_uses_of),
            SenseRelType::Destination => Some(&self.is_destination_of),
            SenseRelType::BodyPart => Some(&self.is_body_part_of),
            SenseRelType::Vehicle => Some(&self.is_vehicle_of),
            _ => None,
        }
    }

    pub(crate) fn inverse_sources_mut(&mut self, rel: &SenseRelType) -> Option<&mut ScoredVec<SenseId>> {
        match rel {
            SenseRelType::Participle => Some(&mut self.is_participle_of),
            SenseRelType::Pertainym => Some(&mut self.is_pertainym_of),
            SenseRelType::DomainTopic => Some(&mut self.has_domain_topic),
            SenseRelType::DomainRegion => Some(&mut self.has_domain_region),
            SenseRelType::Exemplifies => Some(&mut self.is_exemplified_by),
            SenseRelType::Other => Some(&mut self.is_other_of),
            SenseRelType::Agent => Some(&mut self.is_agent_of),
            SenseRelType::Material => Some(&mut self.is_material_of),
            SenseRelType::Event => Some(&mut self.is_event_of),
            SenseRelType::Instrument => Some(&mut self.is_instrument_of),
            SenseRelType::Location => Some(&mut self.is_location_of),
            SenseRelType::ByMeansOf => Some(&mut self.is_by_means_of_of),
            SenseRelType::Undergoer => Some(&mut self.is_undergoer_of),
            SenseRelType::Property => Some(&mut self.is_property_of),
            SenseRelType::Result => Some(&mut self.is_result_of),
            SenseRelType::State => Some(&mut self.is_state_of),
            SenseRelType::Uses => Some(&mut self.is_uses_of),
            SenseRelType::Destination => Some(&mut self.is_destination_of),
            SenseRelType::BodyPart => Some(&mut self.is_body_part_of),
            SenseRelType::Vehicle => Some(&mut self.is_vehicle_of),
            _ => None,
        }
    }

    /// Forget the inverse relations, once they have been given to the senses they come from
    pub(crate) fn clear_inverse_rels(&mut self) {
        for rel in SenseRelType::HAS_INVERSE_KEY {
            if let Some(sources) = self.inverse_sources_mut(&rel) {
                sources.clear();
            }
        }
    }

    /// Whether any inverse relation is waiting to be given to the sense it comes from
    pub(crate) fn has_inverse_rels(&self) -> bool {
        SenseRelType::HAS_INVERSE_KEY
            .iter()
            .any(|rel| self.inverse_sources(rel).is_some_and(|s| !s.is_empty()))
    }

    /// Apply `f` to the target list of every relation that points at another sense
    pub(crate) fn for_each_sense_rel_mut(&mut self, mut f: impl FnMut(&mut ScoredVec<SenseId>)) {
        for rels in [
            &mut self.antonym, &mut self.also, &mut self.participle, &mut self.pertainym,
            &mut self.derivation, &mut self.similar, &mut self.collocation,
            &mut self.agent, &mut self.material,
            &mut self.event, &mut self.instrument, &mut self.location, &mut self.by_means_of,
            &mut self.undergoer, &mut self.property, &mut self.result, &mut self.state,
            &mut self.uses, &mut self.destination, &mut self.body_part, &mut self.vehicle,
        ] {
            f(rels);
        }
    }

    /// Apply `f` to the target list of every relation that may point at a sense or a synset
    pub(crate) fn for_each_mixed_rel_mut(
        &mut self,
        mut f: impl FnMut(&mut ScoredVec<UnresolvedSenseOrSynsetId>),
    ) {
        for rels in [
            &mut self.domain_topic, &mut self.domain_region, &mut self.exemplifies,
            &mut self.other,
        ] {
            f(rels);
        }
    }

    /// Point every relation targeting sense `old` at `new` instead, keeping confidence scores.
    pub fn rename_rel_target(&mut self, old: &SenseId, new: &SenseId) {
        self.antonym.rename(old.as_str(), || new.clone());
        self.also.rename(old.as_str(), || new.clone());
        self.participle.rename(old.as_str(), || new.clone());
        self.pertainym.rename(old.as_str(), || new.clone());
        self.derivation.rename(old.as_str(), || new.clone());
        self.similar.rename(old.as_str(), || new.clone());
        self.collocation.rename(old.as_str(), || new.clone());
        self.agent.rename(old.as_str(), || new.clone());
        self.material.rename(old.as_str(), || new.clone());
        self.event.rename(old.as_str(), || new.clone());
        self.instrument.rename(old.as_str(), || new.clone());
        self.location.rename(old.as_str(), || new.clone());
        self.by_means_of.rename(old.as_str(), || new.clone());
        self.undergoer.rename(old.as_str(), || new.clone());
        self.property.rename(old.as_str(), || new.clone());
        self.result.rename(old.as_str(), || new.clone());
        self.state.rename(old.as_str(), || new.clone());
        self.uses.rename(old.as_str(), || new.clone());
        self.destination.rename(old.as_str(), || new.clone());
        self.body_part.rename(old.as_str(), || new.clone());
        self.vehicle.rename(old.as_str(), || new.clone());
        self.domain_topic.rename(old.as_str(), || UnresolvedSenseOrSynsetId::Sense(new.clone()));
        self.domain_region.rename(old.as_str(), || UnresolvedSenseOrSynsetId::Sense(new.clone()));
        self.exemplifies.rename(old.as_str(), || UnresolvedSenseOrSynsetId::Sense(new.clone()));
        self.other.rename(old.as_str(), || UnresolvedSenseOrSynsetId::Sense(new.clone()));
    }

    pub fn remove_rel(&mut self, target: &SenseOrSynsetId) {
        if let SenseOrSynsetId::Sense(target) = target {
            self.antonym.retain(|x| x != target);
            self.also.retain(|x| x != target);
            self.participle.retain(|x| x != target);
            self.pertainym.retain(|x| x != target);
            self.derivation.retain(|x| x != target);
            self.similar.retain(|x| x != target);
            self.collocation.retain(|x| x != target);
            self.agent.retain(|x| x != target);
            self.material.retain(|x| x != target);
            self.event.retain(|x| x != target);
            self.instrument.retain(|x| x != target);
            self.location.retain(|x| x != target);
            self.by_means_of.retain(|x| x != target);
            self.undergoer.retain(|x| x != target);
            self.property.retain(|x| x != target);
            self.result.retain(|x| x != target);
            self.state.retain(|x| x != target);
            self.uses.retain(|x| x != target);
            self.destination.retain(|x| x != target);
            self.body_part.retain(|x| x != target);
            self.vehicle.retain(|x| x != target);
        }
        let target = UnresolvedSenseOrSynsetId::from(target.clone());
        self.domain_topic.retain(|x| *x != target);
        self.domain_region.retain(|x| *x != target);
        self.exemplifies.retain(|x| *x != target);
        self.other.retain(|x| *x != target);
    }

    pub(crate) fn save<W: Write>(&self, w: &mut W) -> std::io::Result<()> {
        write!(w, "\n    - ")?;
        let mut first = true;
        match self.adjposition {
            Some(ref adjposition) => {
                write!(w, "adjposition: {}", adjposition)?;
                first = false
            }
            None => {}
        };
        first = write_prop_sense(w, &self.agent, "agent", first)?;
        first = write_prop_sense(w, &self.also, "also", first)?;
        first = write_prop_sense(w, &self.antonym, "antonym", first)?;
        first = write_prop_sense(w, &self.body_part, "body_part", first)?;
        first = write_prop_sense(w, &self.by_means_of, "by_means_of", first)?;
        first = write_prop_sense(w, &self.collocation, "collocation", first)?;
        if let Some(c) = self.confidence {
            if first {
                write!(w, "confidence: {}", format_confidence(c))?;
                first = false;
            } else {
                write!(w, "\n      confidence: {}", format_confidence(c))?;
            }
        }
        first = write_prop_sense(w, &self.derivation, "derivation", first)?;
        first = write_prop_sense(w, &self.destination, "destination", first)?;
        first = write_prop_sense(w, &self.domain_region, "domain_region", first)?;
        first = write_prop_sense(w, &self.domain_topic, "domain_topic", first)?;
        first = write_prop_sense(w, &self.event, "event", first)?;
        first = write_prop_sense(w, &self.exemplifies, "exemplifies", first)?;
        first = write_prop_sense(w, &self.has_domain_region, "has_domain_region", first)?;
        first = write_prop_sense(w, &self.has_domain_topic, "has_domain_topic", first)?;
        if first {
            write!(w, "id: {}", escape_yaml_string(self.id.as_str(), 8, 8))?;
            first = false;
        } else {
            write!(
                w,
                "\n      id: {}",
                escape_yaml_string(self.id.as_str(), 8, 8)
            )?;
        }
        write_prop_sense(w, &self.instrument, "instrument", first)?;
        write_prop_sense(w, &self.is_agent_of, "is_agent_of", first)?;
        write_prop_sense(w, &self.is_body_part_of, "is_body_part_of", first)?;
        write_prop_sense(w, &self.is_by_means_of_of, "is_by_means_of_of", first)?;
        write_prop_sense(w, &self.is_destination_of, "is_destination_of", first)?;
        write_prop_sense(w, &self.is_event_of, "is_event_of", first)?;
        write_prop_sense(w, &self.is_exemplified_by, "is_exemplified_by", first)?;
        write_prop_sense(w, &self.is_instrument_of, "is_instrument_of", first)?;
        write_prop_sense(w, &self.is_location_of, "is_location_of", first)?;
        write_prop_sense(w, &self.is_material_of, "is_material_of", first)?;
        write_prop_sense(w, &self.is_other_of, "is_other_of", first)?;
        write_prop_sense(w, &self.is_participle_of, "is_participle_of", first)?;
        write_prop_sense(w, &self.is_pertainym_of, "is_pertainym_of", first)?;
        write_prop_sense(w, &self.is_property_of, "is_property_of", first)?;
        write_prop_sense(w, &self.is_result_of, "is_result_of", first)?;
        write_prop_sense(w, &self.is_state_of, "is_state_of", first)?;
        write_prop_sense(w, &self.is_undergoer_of, "is_undergoer_of", first)?;
        write_prop_sense(w, &self.is_uses_of, "is_uses_of", first)?;
        write_prop_sense(w, &self.is_vehicle_of, "is_vehicle_of", first)?;
        write_prop_sense(w, &self.location, "location", first)?;
        write_prop_sense(w, &self.material, "material", first)?;
        write_prop_sense(w, &self.other, "other", first)?;
        write_prop_sense(w, &self.participle, "participle", first)?;
        write_prop_sense(w, &self.pertainym, "pertainym", first)?;
        write_prop_sense(w, &self.property, "property", first)?;
        write_prop_sense(w, &self.result, "result", first)?;
        if !self.sent.is_empty() {
            write!(w, "\n      sent:")?;
            for subcat_id in self.sent.iter() {
                write!(w, "\n      - {}", subcat_id)?;
            }
        }
        write_prop_sense(w, &self.similar, "similar", first)?;
        write_prop_sense(w, &self.state, "state", first)?;
        if !self.subcat.is_empty() {
            write!(w, "\n      subcat:")?;
            for subcat_id in self.subcat.iter() {
                write!(w, "\n      - {}", subcat_id)?;
            }
        }
        write!(w, "\n      synset: {}", self.synset.as_str())?;
        write_prop_sense(w, &self.undergoer, "undergoer", first)?;
        write_prop_sense(w, &self.uses, "uses", first)?;
        write_prop_sense(w, &self.vehicle, "vehicle", first)?;

        Ok(())
    }

    pub fn sense_links_from(&self) -> Vec<(SenseRelType, UnresolvedSenseOrSynsetId)> {
        self.antonym.iter().map(|id| (SenseRelType::Antonym, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.also.iter().map(|id| (SenseRelType::Also, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.participle.iter().map(|id| (SenseRelType::Participle, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.pertainym.iter().map(|id| (SenseRelType::Pertainym, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.derivation.iter().map(|id| (SenseRelType::Derivation, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.domain_topic.iter().map(|id| (SenseRelType::DomainTopic, id.clone())).chain(
        self.domain_region.iter().map(|id| (SenseRelType::DomainRegion, id.clone())).chain(
        self.exemplifies.iter().map(|id| (SenseRelType::Exemplifies, id.clone())).chain(
        self.similar.iter().map(|id| (SenseRelType::Similar, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.other.iter().map(|id| (SenseRelType::Other, id.clone())).chain(
        self.collocation.iter().map(|id| (SenseRelType::Collocation, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.agent.iter().map(|id| (SenseRelType::Agent, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.material.iter().map(|id| (SenseRelType::Material, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.event.iter().map(|id| (SenseRelType::Event, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.instrument.iter().map(|id| (SenseRelType::Instrument, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.location.iter().map(|id| (SenseRelType::Location, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.by_means_of.iter().map(|id| (SenseRelType::ByMeansOf, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.undergoer.iter().map(|id| (SenseRelType::Undergoer, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.property.iter().map(|id| (SenseRelType::Property, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.result.iter().map(|id| (SenseRelType::Result, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.state.iter().map(|id| (SenseRelType::State, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.uses.iter().map(|id| (SenseRelType::Uses, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.destination.iter().map(|id| (SenseRelType::Destination, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.body_part.iter().map(|id| (SenseRelType::BodyPart, UnresolvedSenseOrSynsetId::Sense(id.clone()))).chain(
        self.vehicle.iter().map(|id| (SenseRelType::Vehicle, UnresolvedSenseOrSynsetId::Sense(id.clone())))
                                                    )))))))))))))))))))))))).collect()
    }

    /// `target` is the resolved type: by the time anything calls this, the
    /// caller (CLI/`change_manager`/automaton) has already validated the
    /// target against the lexicon. For relation types that only ever
    /// support a sense target, a `Synset` target is a caller bug and is
    /// silently ignored (mirrors the existing no-op treatment of the
    /// not-directly-storable `Has*`/`Is*` arms below).
    /// The confidence of the stored `rel` relation to `target` (a sense or synset id), if it
    /// has one. Always `None` for an inverse-only type that is never stored on this side.
    pub fn rel_confidence(&self, rel: &SenseRelType, target: &str) -> Option<f64> {
        match rel {
            SenseRelType::Antonym => self.antonym.confidence(target),
            SenseRelType::Also => self.also.confidence(target),
            SenseRelType::Participle => self.participle.confidence(target),
            SenseRelType::Pertainym => self.pertainym.confidence(target),
            SenseRelType::Derivation => self.derivation.confidence(target),
            SenseRelType::DomainTopic => self.domain_topic.confidence(target),
            SenseRelType::DomainRegion => self.domain_region.confidence(target),
            SenseRelType::Exemplifies => self.exemplifies.confidence(target),
            SenseRelType::Similar => self.similar.confidence(target),
            SenseRelType::Collocation => self.collocation.confidence(target),
            SenseRelType::Other => self.other.confidence(target),
            SenseRelType::Agent => self.agent.confidence(target),
            SenseRelType::Material => self.material.confidence(target),
            SenseRelType::Event => self.event.confidence(target),
            SenseRelType::Instrument => self.instrument.confidence(target),
            SenseRelType::Location => self.location.confidence(target),
            SenseRelType::ByMeansOf => self.by_means_of.confidence(target),
            SenseRelType::Undergoer => self.undergoer.confidence(target),
            SenseRelType::Property => self.property.confidence(target),
            SenseRelType::Result => self.result.confidence(target),
            SenseRelType::State => self.state.confidence(target),
            SenseRelType::Uses => self.uses.confidence(target),
            SenseRelType::Destination => self.destination.confidence(target),
            SenseRelType::BodyPart => self.body_part.confidence(target),
            SenseRelType::Vehicle => self.vehicle.confidence(target),
            _ => None,
        }
    }

    /// Set (or clear) the confidence of the stored `rel` relation to `target`. Returns false if
    /// there is no such stored relation.
    pub fn set_rel_confidence(&mut self, rel: &SenseRelType, target: &str, confidence: Option<f64>) -> bool {
        match rel {
            SenseRelType::Antonym => self.antonym.set_confidence(target, confidence),
            SenseRelType::Also => self.also.set_confidence(target, confidence),
            SenseRelType::Participle => self.participle.set_confidence(target, confidence),
            SenseRelType::Pertainym => self.pertainym.set_confidence(target, confidence),
            SenseRelType::Derivation => self.derivation.set_confidence(target, confidence),
            SenseRelType::DomainTopic => self.domain_topic.set_confidence(target, confidence),
            SenseRelType::DomainRegion => self.domain_region.set_confidence(target, confidence),
            SenseRelType::Exemplifies => self.exemplifies.set_confidence(target, confidence),
            SenseRelType::Similar => self.similar.set_confidence(target, confidence),
            SenseRelType::Collocation => self.collocation.set_confidence(target, confidence),
            SenseRelType::Other => self.other.set_confidence(target, confidence),
            SenseRelType::Agent => self.agent.set_confidence(target, confidence),
            SenseRelType::Material => self.material.set_confidence(target, confidence),
            SenseRelType::Event => self.event.set_confidence(target, confidence),
            SenseRelType::Instrument => self.instrument.set_confidence(target, confidence),
            SenseRelType::Location => self.location.set_confidence(target, confidence),
            SenseRelType::ByMeansOf => self.by_means_of.set_confidence(target, confidence),
            SenseRelType::Undergoer => self.undergoer.set_confidence(target, confidence),
            SenseRelType::Property => self.property.set_confidence(target, confidence),
            SenseRelType::Result => self.result.set_confidence(target, confidence),
            SenseRelType::State => self.state.set_confidence(target, confidence),
            SenseRelType::Uses => self.uses.set_confidence(target, confidence),
            SenseRelType::Destination => self.destination.set_confidence(target, confidence),
            SenseRelType::BodyPart => self.body_part.set_confidence(target, confidence),
            SenseRelType::Vehicle => self.vehicle.set_confidence(target, confidence),
            _ => false,
        }
    }

    pub(crate) fn add_rel(&mut self, rel: SenseRelType, target: SenseOrSynsetId) {
        match rel {
            SenseRelType::Antonym => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.antonym.iter().any(|x| *x == target) {
                        self.antonym.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Also => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.also.iter().any(|x| *x == target) {
                        self.also.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Participle => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.participle.iter().any(|x| *x == target) {
                        self.participle.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Pertainym => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.pertainym.iter().any(|x| *x == target) {
                        self.pertainym.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Derivation => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.derivation.iter().any(|x| *x == target) {
                        self.derivation.push_scored(target, None)
                    }
                }
            }
            SenseRelType::DomainTopic => {
                let target = UnresolvedSenseOrSynsetId::from(target);
                if !self.domain_topic.iter().any(|x| *x == target) {
                    self.domain_topic.push_scored(target, None)
                }
            }
            // Not directly storable - the OEWN format only persists the canonical
            // direction; add_sense_rel in lexicon.rs swaps these to their canonical
            // form (DomainTopic/DomainRegion/Exemplifies) before this is ever reached.
            SenseRelType::HasDomainTopic => {}
            SenseRelType::DomainRegion => {
                let target = UnresolvedSenseOrSynsetId::from(target);
                if !self.domain_region.iter().any(|x| *x == target) {
                    self.domain_region.push_scored(target, None)
                }
            }
            SenseRelType::HasDomainRegion => {}
            SenseRelType::Exemplifies => {
                let target = UnresolvedSenseOrSynsetId::from(target);
                if !self.exemplifies.iter().any(|x| *x == target) {
                    self.exemplifies.push_scored(target, None)
                }
            }
            SenseRelType::IsExemplifiedBy => {}
            SenseRelType::Collocation => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.collocation.iter().any(|x| *x == target) {
                        self.collocation.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Similar => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.similar.iter().any(|x| *x == target) {
                        self.similar.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Agent => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.agent.iter().any(|x| *x == target) {
                        self.agent.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Material => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.material.iter().any(|x| *x == target) {
                        self.material.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Event => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.event.iter().any(|x| *x == target) {
                        self.event.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Instrument => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.instrument.iter().any(|x| *x == target) {
                        self.instrument.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Location => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.location.iter().any(|x| *x == target) {
                        self.location.push_scored(target, None)
                    }
                }
            }
            SenseRelType::ByMeansOf => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.by_means_of.iter().any(|x| *x == target) {
                        self.by_means_of.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Undergoer => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.undergoer.iter().any(|x| *x == target) {
                        self.undergoer.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Property => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.property.iter().any(|x| *x == target) {
                        self.property.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Result => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.result.iter().any(|x| *x == target) {
                        self.result.push_scored(target, None)
                    }
                }
            }
            SenseRelType::State => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.state.iter().any(|x| *x == target) {
                        self.state.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Uses => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.uses.iter().any(|x| *x == target) {
                        self.uses.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Destination => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.destination.iter().any(|x| *x == target) {
                        self.destination.push_scored(target, None)
                    }
                }
            }
            SenseRelType::BodyPart => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.body_part.iter().any(|x| *x == target) {
                        self.body_part.push_scored(target, None)
                    }
                }
            }
            SenseRelType::Vehicle => {
                if let SenseOrSynsetId::Sense(target) = target {
                    if !self.vehicle.iter().any(|x| *x == target) {
                        self.vehicle.push_scored(target, None)
                    }
                }
            }

            SenseRelType::Other => {
                let target = UnresolvedSenseOrSynsetId::from(target);
                if !self.other.iter().any(|x| *x == target) {
                    self.other.push_scored(target, None)
                }
            }
        };
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize, Clone, Eq, Hash)]
#[cfg_attr(feature = "redb", derive(speedy::Readable, speedy::Writable))]
pub struct SenseId(String);

impl SenseId {
    pub fn new(s: impl Into<String>) -> SenseId {
        SenseId(s.into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ScoredItem for SenseId {
    const MAP_KEY: &'static str = "target";
    fn from_string(s: String) -> Self {
        SenseId(s)
    }
}

impl fmt::Display for SenseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AsRef<str> for SenseId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// A sense-synset relation target confirmed to be either a real sense or a
/// real synset. Use this everywhere a target has already been (or is about
/// to be) validated against the lexicon - which in practice is almost
/// everywhere. See [`UnresolvedSenseOrSynsetId`] for the one place that
/// can't make that guarantee: reading a target id from a file.
#[derive(Debug, PartialEq, Eq, Hash, Clone)]
#[cfg_attr(feature = "redb", derive(speedy::Readable, speedy::Writable))]
pub enum SenseOrSynsetId {
    Sense(SenseId),
    Synset(SynsetId),
}

impl SenseOrSynsetId {
    pub fn as_str(&self) -> &str {
        match self {
            SenseOrSynsetId::Sense(id) => id.as_str(),
            SenseOrSynsetId::Synset(id) => id.as_str(),
        }
    }
}

impl AsRef<str> for SenseOrSynsetId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for SenseOrSynsetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl Serialize for SenseOrSynsetId {
    fn serialize<S>(&self, serializer: S) -> result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

/// A sense-synset relation target as read from a file: possibly not yet
/// checked against the lexicon, and (for a genuinely broken reference)
/// possibly never resolvable at all. `Deserialize` always produces
/// `Unresolved` - it has no lexicon access to classify the raw string.
/// This is the type stored on [`Sense`]'s `domain_topic`/`domain_region`/
/// `exemplifies`/`other` fields, since a WordNet mid-edit can legitimately
/// contain a dangling relation target that still needs to round-trip and
/// be reported by validation, not silently dropped. `Lexicon::load()`
/// resolves every occurrence of this in-place right after loading (see
/// `resolve()` below); application code downstream of that should not
/// normally observe the `Unresolved` variant.
#[derive(Debug, PartialEq, Eq, Hash, Clone)]
#[cfg_attr(feature = "redb", derive(speedy::Readable, speedy::Writable))]
pub enum UnresolvedSenseOrSynsetId {
    Sense(SenseId),
    Synset(SynsetId),
    Unresolved(String),
}

impl UnresolvedSenseOrSynsetId {
    pub fn as_str(&self) -> &str {
        match self {
            UnresolvedSenseOrSynsetId::Sense(id) => id.as_str(),
            UnresolvedSenseOrSynsetId::Synset(id) => id.as_str(),
            UnresolvedSenseOrSynsetId::Unresolved(s) => s.as_str(),
        }
    }

    /// Classify this target against the lexicon. Idempotent (and free) for
    /// an already-resolved value; does the actual `has_sense`/`synset_by_id`
    /// lookup only for `Unresolved`.
    pub fn resolve<L: crate::wordnet::Lexicon>(
        &self,
        wn: &L,
    ) -> crate::wordnet::Result<SenseOrSynsetId> {
        let raw = match self {
            UnresolvedSenseOrSynsetId::Sense(id) => return Ok(SenseOrSynsetId::Sense(id.clone())),
            UnresolvedSenseOrSynsetId::Synset(id) => {
                return Ok(SenseOrSynsetId::Synset(id.clone()))
            }
            UnresolvedSenseOrSynsetId::Unresolved(s) => s,
        };
        if wn.has_sense(&SenseId::new(raw.clone()))? {
            Ok(SenseOrSynsetId::Sense(SenseId::new(raw.clone())))
        } else if wn.synset_by_id(&SynsetId::new(raw))?.is_some() {
            Ok(SenseOrSynsetId::Synset(SynsetId::new(raw)))
        } else {
            Err(LexiconError::SenseOrSynsetIdNotFound(raw.clone()))
        }
    }
}

impl From<SenseOrSynsetId> for UnresolvedSenseOrSynsetId {
    fn from(id: SenseOrSynsetId) -> Self {
        match id {
            SenseOrSynsetId::Sense(id) => UnresolvedSenseOrSynsetId::Sense(id),
            SenseOrSynsetId::Synset(id) => UnresolvedSenseOrSynsetId::Synset(id),
        }
    }
}

impl ScoredItem for UnresolvedSenseOrSynsetId {
    const MAP_KEY: &'static str = "target";
    fn from_string(s: String) -> Self {
        UnresolvedSenseOrSynsetId::Unresolved(s)
    }
}

impl AsRef<str> for UnresolvedSenseOrSynsetId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for UnresolvedSenseOrSynsetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl Serialize for UnresolvedSenseOrSynsetId {
    fn serialize<S>(&self, serializer: S) -> result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for UnresolvedSenseOrSynsetId {
    fn deserialize<D>(deserializer: D) -> result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Ok(UnresolvedSenseOrSynsetId::Unresolved(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change_manager;
    use crate::change_manager::ChangeList;

    #[test]
    fn test_rename_rel_target() {
        let (old, new, other) = (SenseId::new("a%1"), SenseId::new("b%1"), SenseId::new("c%1"));
        let mut s = Sense::new(SenseId::new("x%1"), SynsetId::new("00000001-n"));
        s.antonym.push_scored(old.clone(), Some(0.25));
        s.antonym.push_scored(other.clone(), None);
        s.domain_topic.push(UnresolvedSenseOrSynsetId::Sense(old.clone()));
        s.rename_rel_target(&old, &new);
        assert_eq!(s.antonym.iter().cloned().collect::<Vec<_>>(), vec![new.clone(), other]);
        assert_eq!(s.antonym.confidence(new.as_str()), Some(0.25));
        assert_eq!(s.domain_topic.iter().cloned().collect::<Vec<_>>(),
            vec![UnresolvedSenseOrSynsetId::Sense(new.clone())]);
        // No-op when the old key is absent
        let before = s.clone();
        s.rename_rel_target(&old, &new);
        assert_eq!(s, before);
    }

    #[test]
    fn test_unresolved_resolve_classifies_by_lexicon_not_format() {
        let mut lexicon = LexiconHashMapBackend::new();
        let mut change_list = ChangeList::new();
        lexicon.add_lexfile("noun.animal").unwrap();
        let ssid = change_manager::add_synset(
            &mut lexicon,
            "def".to_string(),
            "noun.animal".to_string(),
            PosKey::new("n".to_string()),
            None,
            &mut change_list,
        )
        .expect("Could not create synset");
        change_manager::add_entry(
            &mut lexicon,
            ssid.clone(),
            "foo".to_owned(),
            PosKey::new("n".to_string()),
            Vec::new(),
            None,
            &mut change_list,
        )
        .unwrap();
        let foo_sense = lexicon.get_sense_id2("foo", &ssid).unwrap().unwrap();

        // Resolves to a Sense when the raw string names a known sense id.
        let unresolved = UnresolvedSenseOrSynsetId::Unresolved(foo_sense.as_str().to_string());
        assert_eq!(
            unresolved.resolve(&lexicon).unwrap(),
            SenseOrSynsetId::Sense(foo_sense.clone())
        );

        // Resolves to a Synset when the raw string names a known synset id.
        let unresolved = UnresolvedSenseOrSynsetId::Unresolved(ssid.as_str().to_string());
        assert_eq!(
            unresolved.resolve(&lexicon).unwrap(),
            SenseOrSynsetId::Synset(ssid.clone())
        );

        // Neither - a dangling/broken reference - is an error.
        let unresolved = UnresolvedSenseOrSynsetId::Unresolved("no-such-id".to_string());
        assert!(unresolved.resolve(&lexicon).is_err());

        // Already-resolved values are returned as-is, with no lookup.
        let already = UnresolvedSenseOrSynsetId::Sense(SenseId::new("bogus%1:08:00::"));
        assert_eq!(
            already.resolve(&lexicon).unwrap(),
            SenseOrSynsetId::Sense(SenseId::new("bogus%1:08:00::"))
        );
    }
}
