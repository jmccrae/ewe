extern crate indicatif;
extern crate lazy_static;
extern crate regex;
extern crate serde_yaml;

mod commands;
mod common;
mod db;
mod indicatif_progress;

use clap::{Parser, Subcommand};
use commands::export::ExportFormat;
use commands::import::ImportFormat;
use ewe_lib::wordnet::rdf::RdfExportOptions;
use ewe_lib::wordnet::LexiconMetadata;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name="ewe",
    version,
    about="EWE Wordnet Editor",
    long_about=None)]
struct EweCli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Optional path to the WordNet database, available in all modes
    #[arg(long, global = true, value_name = "PATH")]
    wordnet: Option<PathBuf>,
    /// Keep the wordnet in an on-disk database read through a bounded cache instead of loading
    /// it into memory. Needed for very large wordnets (e.g. Open English Namenet). Currently
    /// used by `export`; the database is built from the YAML on first use and reused while it
    /// is newer than the source.
    #[arg(long, global = true)]
    low_memory: bool,
    /// Where `--low-memory` keeps its database (default: a file in the user cache directory)
    #[arg(long, global = true, value_name = "PATH", requires = "low_memory")]
    db: Option<PathBuf>,
    /// Size of the database page cache in MiB with `--low-memory`
    #[arg(long, global = true, value_name = "MB", default_value_t = 512, requires = "low_memory")]
    cache_mb: usize,
}

impl EweCli {
    fn low_memory(&self) -> Option<common::LowMemory> {
        self.low_memory.then(|| common::LowMemory {
            db: self.db.clone(),
            cache_mb: self.cache_mb,
        })
    }
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Run an automaton script
    Automaton {
        /// The path to the script file to execute
        script: String,
    },
    /// Search for a specific word
    Word {
        /// The word you want to search for
        word: String,

        /// Perform a case-insensitive search
        #[arg(short, long)]
        ignore_case: bool,

        /// Show the sense ID for each sense
        #[arg(short, long)]
        sense_ids: bool,
    },
    /// Search for an item by its unique ID
    Id {
        /// The numeric or textual ID to look up
        id: String,
    },
    /// Export the wordnet to another format
    Export {
        #[command(subcommand)]
        format: ExportFormat,
    },
    /// Import a wordnet from another format
    Import {
        #[command(subcommand)]
        format: ImportFormat,
    },
    /// Create a new, empty wordnet project, prompting for its key metadata
    Init {
        /// Directory to create the new project in (created if it doesn't exist)
        #[arg(default_value = "./")]
        path: PathBuf,
    },
    /// Validate the wordnet without prompting, exiting with status 0 if there are no validation
    /// errors, 1 if there are, and 2 if the wordnet could not be loaded or validated.
    Validate {
        /// Skip symmetric sense/synset relation checks
        #[arg(long)]
        skip_symmetric: bool,

        /// Skip the duplicate ILI check
        #[arg(long)]
        skip_duplicate_ili: bool,

        /// Skip the duplicate definition check
        #[arg(long)]
        skip_duplicate_definitions: bool,

        /// Skip the check that `similar` links join an `a` and an `s` synset
        #[arg(long)]
        skip_similar: bool,

        /// Skip the check that a synset with no ILI has an `ili_definition` (only applies to
        /// lexicons whose `settings.toml` `language` is not English)
        #[arg(long)]
        skip_ili_definition: bool,

        /// Skip hypernym/instance_hypernym checks (cross-POS, instance targets, missing
        /// hypernym, hypernym/instance conflict, transitivity)
        #[arg(long)]
        skip_hypernym: bool,
    },
    /// Print summary statistics about the wordnet (synsets, entries, senses, relations), plus
    /// counts for the hypernym-hierarchy "test patterns" from Lohk, Fellbaum & Võhandu, "Tuning
    /// Hierarchies in Princeton WordNet" (GWC 2016) - self-hypernymy, shortcut, dense
    /// component and the compound pattern. Each `--<pattern>-instances` flag lists every
    /// instance of that pattern instead of just its total count.
    Stats {
        /// List every self-hypernymy instance found (a word that appears twice along a
        /// hypernym path - a synset member that is also a member of one of its own hypernym
        /// ancestors), not just the total count that's reported by default.
        #[arg(long)]
        self_hypernymy_instances: bool,

        /// List every shortcut instance found (a redundant direct hypernym edge whose target
        /// is also reachable via another of the synset's hypernym parents).
        #[arg(long)]
        shortcut_instances: bool,

        /// List every dense component instance found (synsets sharing the same two-or-more
        /// hypernym parents via multiple inheritance).
        #[arg(long)]
        dense_component_instances: bool,

        /// List every "compound" pattern instance found (a hypernym whose member word is a
        /// suffix of two or more hyponyms' members, where at least one of those hyponyms also
        /// has an unrelated extra hypernym).
        #[arg(long)]
        compound_pattern_instances: bool,

        /// Which names (proper nouns, part of speech `e`) the statistics cover: `include`
        /// everything, `exclude` them (the core edition), `only` the names, or `merged` to count
        /// them as ordinary nouns
        #[arg(long, value_enum, default_value_t = common::NamesArg::Include)]
        names: common::NamesArg,
    },
}

fn main() {
    let cli = EweCli::parse();
    if cli.low_memory && !matches!(cli.command, Some(Command::Export { .. })) {
        eprintln!("Note: --low-memory currently only applies to `export`; loading the wordnet into memory.");
    }
    match &cli.command {
        Some(Command::Automaton { ref script }) => {
            commands::automaton::run(script, cli.wordnet);
        }
        Some(Command::Id { ref id }) => {
            commands::id::run(id, cli.wordnet);
        }
        Some(Command::Word {
            ref word,
            ignore_case,
            sense_ids,
        }) => {
            commands::word::run(word, *ignore_case, *sense_ids, cli.wordnet);
        }
        Some(Command::Export {
            format:
                ExportFormat::Xml {
                    ref path,
                    id_prefix,
                    label,
                    language,
                    email,
                    license,
                    version,
                    url,
                    citation,
                    description,
                    confidence,
                    lmf_version,
                    names,
                },
        }) => {
            let metadata = LexiconMetadata {
                id_prefix: id_prefix.clone(),
                label: label.clone(),
                // Empty means "not given": `run_xml` falls back to the project's settings.
                language: language.clone().unwrap_or_default(),
                email: email.clone(),
                license: license.clone(),
                version: version.clone(),
                url: url.clone(),
                citation: citation.clone(),
                description: description.clone(),
                confidence: *confidence,
                lmf_version: *lmf_version,
            };
            commands::export::run_xml(path, metadata, *names, cli.wordnet.clone(), cli.low_memory());
        }
        Some(Command::Export {
            format:
                ExportFormat::Wndb {
                    ref path,
                    license_file,
                    names,
                },
        }) => {
            commands::export::run_wndb(path, license_file.clone(), *names, cli.wordnet.clone(), cli.low_memory());
        }
        Some(Command::Export {
            format:
                ExportFormat::Rdf {
                    ref path,
                    format,
                    site,
                    label,
                    language,
                    email,
                    license,
                    version,
                    url,
                    names,
                },
        }) => {
            let options = RdfExportOptions {
                format: format.clone().into(),
                site: site.clone(),
                metadata: LexiconMetadata {
                    // Unused by the RDF export (its URIs are built from bare lemma/synset
                    // ids, not a `Lexicon/@id` prefix) - not exposed as a CLI flag.
                    id_prefix: String::new(),
                    label: label.clone(),
                    language: language.clone(),
                    email: email.clone(),
                    license: license.clone(),
                    version: version.clone(),
                    url: url.clone().or_else(|| Some(site.clone())),
                    // Only the XML export takes these.
                    citation: None,
                    description: None,
                    // RDF has nowhere to put a lexicon-level confidence.
                    confidence: None,
                    lmf_version: Default::default(),
                },
            };
            commands::export::run_rdf(path, options, *names, cli.wordnet.clone(), cli.low_memory());
        }
        Some(Command::Import {
            format: ImportFormat::Xml { ref path },
        }) => {
            commands::import::run_xml(path, cli.wordnet);
        }
        Some(Command::Init { ref path }) => {
            commands::init::run(path);
        }
        Some(Command::Stats {
            self_hypernymy_instances,
            shortcut_instances,
            dense_component_instances,
            compound_pattern_instances,
            names,
        }) => {
            commands::stats::run(
                cli.wordnet,
                *names,
                *self_hypernymy_instances,
                *shortcut_instances,
                *dense_component_instances,
                *compound_pattern_instances,
            );
        }
        Some(Command::Validate {
            skip_symmetric,
            skip_duplicate_ili,
            skip_duplicate_definitions,
            skip_similar,
            skip_ili_definition,
            skip_hypernym,
        }) => {
            commands::validate::run(
                cli.wordnet,
                ewe_lib::validate::ValidationOptions {
                    skip_symmetric: *skip_symmetric,
                    skip_duplicate_ili: *skip_duplicate_ili,
                    skip_duplicate_definitions: *skip_duplicate_definitions,
                    skip_similar: *skip_similar,
                    skip_hypernym: *skip_hypernym,
                    skip_ili_definition: *skip_ili_definition,
                    ..Default::default()
                },
            );
        }
        None => {
            commands::tui::run();
        }
    }
}
