//! `ascribe model`: what the content model allows, resolved. The text is a
//! short Markdown summary an agent can read directly; JSON has every entry.

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use ascribe_model::ContentModel;
use ascribe_query::{ModelReport, Section as QuerySection};
use ascribe_resolve::{DiskFs, Layout};
use clap::{Args as ClapArgs, ValueEnum};

use crate::answer::{self, Format, Stop};
use crate::cli::Global;
use crate::context::Failure;
use crate::exit;

/// How many characters the text summary may take before long lists are cut.
pub const SUMMARY_BUDGET: usize = 4_000;

/// Arguments of `ascribe model`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// A file or folder in the project, to find its `ascribe.toml` from.
    ///
    /// By default, the current folder.
    #[arg(value_name = "PATH")]
    pub path: Option<PathBuf>,

    /// Show only this section, in full.
    #[arg(long, value_enum, value_name = "NAME")]
    pub section: Option<Section>,

    /// How to show the answer.
    #[arg(long, value_enum, default_value_t = Format::Text, value_name = "FORMAT")]
    pub format: Format,
}

/// A section of the content model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Section {
    /// Page types, with their files and frontmatter fields.
    Types,
    /// Frontmatter every page type shares.
    Frontmatter,
    /// Fragments' files and frontmatter.
    Fragments,
    /// Dimensions and their values.
    Dimensions,
    /// Lifecycle states.
    Lifecycle,
    /// Phrases, with their values.
    Phrases,
    /// Features, with their availability.
    Features,
    /// Note types, with their labels.
    Notes,
    /// Glossary terms.
    Glossary,
    /// Image attributes.
    Images,
    /// Project widgets, with their attributes.
    Widgets,
    /// Release lines, each target's with its status and the builds that are it.
    Releases,
    /// Builds, with their variant and availability modes.
    Builds,
    /// Sources, with their folders and the files they make readable.
    Sources,
    /// APIs, with their specs and references.
    Apis,
    /// What `[from]` takes.
    From,
    /// Acknowledged problems.
    Intended,
    /// Where the content is, and where builds go.
    Project,
    /// How versions are compared.
    Versions,
    /// The site the outputs are for.
    Consumer,
    /// The build the editor checks.
    Editor,
    /// Each check's level, Vale, and the external links.
    Checks,
    /// What the site tells crawlers.
    Crawlers,
    /// Readers' words that search reads as the project's own.
    Search,
    /// What the site lists for search engines.
    Listing,
    /// The project's sections and pages, in the order the sidebar has.
    Navigation,
}

impl Section {
    fn query(self) -> QuerySection {
        match self {
            Section::Types => QuerySection::Types,
            Section::Frontmatter => QuerySection::Frontmatter,
            Section::Fragments => QuerySection::Fragments,
            Section::Dimensions => QuerySection::Dimensions,
            Section::Lifecycle => QuerySection::Lifecycle,
            Section::Phrases => QuerySection::Phrases,
            Section::Features => QuerySection::Features,
            Section::Notes => QuerySection::Notes,
            Section::Glossary => QuerySection::Glossary,
            Section::Images => QuerySection::Images,
            Section::Widgets => QuerySection::Widgets,
            Section::Releases => QuerySection::Releases,
            Section::Builds => QuerySection::Builds,
            Section::Sources => QuerySection::Sources,
            Section::Apis => QuerySection::Apis,
            Section::From => QuerySection::From,
            Section::Intended => QuerySection::Intended,
            Section::Project => QuerySection::Project,
            Section::Versions => QuerySection::Versions,
            Section::Consumer => QuerySection::Consumer,
            Section::Editor => QuerySection::Editor,
            Section::Checks => QuerySection::Checks,
            Section::Crawlers => QuerySection::Crawlers,
            Section::Search => QuerySection::Search,
            Section::Listing => QuerySection::Listing,
            Section::Navigation => QuerySection::Navigation,
        }
    }
}

/// Runs the command. Exit codes: 0 with the answer, 2 when there's no
/// content model or it has errors.
pub fn run(global: &Global, args: Args) -> ExitCode {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let stderr = io::stderr();
    let mut err = stderr.lock();
    let code = model(global, &args, &mut out, &mut err);
    let _ = out.flush();
    exit::code(code)
}

/// The content model `args` names, the project's files, which say what its
/// sources' tested examples are, and its glossary's terms, read from its
/// pages. Only the content model is checked: a project whose pages have
/// errors still has one to show.
fn load(global: &Global, args: &Args) -> Result<Loaded, Failure> {
    let config = answer::locate(global, args.path.as_deref()).map_err(Failure::Config)?;
    let file = ascribe_check::LOADER
        .load_model(&config)
        .map_err(Failure::Load)?;
    crate::context::warn_set_aside(&file.text, &file.model);
    let fs = DiskFs::new(&file.root, &Layout::from_model(&file.model));
    let workspace = ascribe_check::load(&config).map_err(Failure::Load)?;
    let index = workspace.snapshot().index().clone();
    Ok(Loaded {
        model: file.model,
        config: file.text,
        fs,
        terms: ascribe_query::terms(&index),
        index,
    })
}

/// What [`load`] reads.
struct Loaded {
    model: ContentModel,
    config: String,
    fs: DiskFs,
    terms: Vec<ascribe_query::ModelTerm>,
    index: Arc<ascribe_resolve::Project>,
}

/// What `--format json` writes: without `--section`, or with
/// `--section navigation`, with the project's navigation, which reads its
/// pages.
///
/// # Errors
///
/// No content model, or one with errors.
pub fn answer(global: &Global, args: &Args) -> Result<ModelReport, Stop> {
    let loaded = load(global, args)?;
    let section = args.section.map(Section::query);
    let mut report = ascribe_query::model(
        &loaded.model,
        Some(&loaded.config),
        loaded.terms,
        section,
        Some(&loaded.fs),
    );
    if section.is_none_or(|s| s == QuerySection::Navigation) {
        report.navigation = Some(ascribe_query::navigation(&loaded.index));
    }
    Ok(report)
}

fn model(global: &Global, args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let result = match args.format {
        Format::Json => match answer(global, args) {
            Ok(report) => answer::write_json(out, &report),
            Err(Stop::Load(failure)) => return answer::report_failure(err, &failure),
            Err(stop) => return stop.report(err),
        },
        Format::Text => {
            let loaded = match load(global, args) {
                Ok(loaded) => loaded,
                Err(failure) => return answer::report_failure(err, &failure),
            };
            let section = args.section.map(Section::query);
            if section == Some(QuerySection::Navigation) {
                let navigation = ascribe_query::navigation(&loaded.index);
                let text = ascribe_query::navigation_summary(&navigation);
                return answer::written(out.write_all(text.as_bytes()), err).unwrap_or(exit::OK);
            }
            out.write_all(
                ascribe_query::summary(
                    &loaded.model,
                    Some(&loaded.config),
                    loaded.terms,
                    section,
                    SUMMARY_BUDGET,
                    Some(&loaded.fs),
                )
                .as_bytes(),
            )
        }
    };
    answer::written(result, err).unwrap_or(exit::OK)
}
