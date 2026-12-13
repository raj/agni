//! Diagnostics du compilateur : positions dans le source et erreurs.
//!
//! Toutes les passes rendent des [`Diag`] : un message, une annotation
//! principale (la portion de source en cause) et, au besoin, des annotations
//! secondaires. [`render`] les met en forme avec des extraits de code.
//!
//! Une erreur est souvent détectée loin de l'endroit qui la cause. Plutôt que
//! de threader une position à travers chaque fonction, chaque passe annonce la
//! portion qu'elle examine en cours ([`set_current`]) : une erreur construite
//! depuis un simple message ([`Diag::from`]) prend cette portion.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

/// Identifiant d'un fichier source enregistré auprès de [`intern_source`].
pub type FileId = usize;

/// Portion d'un fichier source, en octets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    pub file: FileId,
    pub start: usize,
    pub end: usize,
}

impl Span {
    /// Portée vide, pour les nœuds fabriqués hors du source (tests).
    pub const NONE: Span = Span {
        file: 0,
        start: 0,
        end: 0,
    };

    /// Portée allant du début de `self` à la fin de `other` (même fichier).
    pub fn to(self, other: Span) -> Span {
        Span {
            file: self.file,
            start: self.start,
            end: other.end.max(self.start),
        }
    }
}

thread_local! {
    static SOURCES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static CURRENT: Cell<Span> = const { Cell::new(Span::NONE) };
    static WARNINGS: RefCell<Vec<(Span, String)>> = const { RefCell::new(Vec::new()) };
    /// Clés des warnings déjà retenus : la déduplication de [`warn_at`]
    /// reste en O(1) (un parcours linéaire par warning était quadratique
    /// sur un fichier qui en accumule beaucoup).
    static WARNING_KEYS: RefCell<BTreeSet<(Span, String)>> =
        const { RefCell::new(BTreeSet::new()) };
}

/// Enregistre un warning (non bloquant, ex. code mort) à un span. Un même
/// message au même endroit n'est retenu qu'une fois.
pub fn warn_at(span: Span, message: impl Into<String>) {
    let msg = message.into();
    if WARNING_KEYS.with(|k| k.borrow_mut().insert((span, msg.clone()))) {
        WARNINGS.with(|w| w.borrow_mut().push((span, msg)));
    }
}

/// Retire les warnings accumulés, formatés `fichier:ligne:colonne: message`.
pub fn take_warnings() -> Vec<String> {
    let warns: Vec<(Span, String)> = take_warning_spans();
    warns
        .into_iter()
        .map(|(span, msg)| {
            let (file, line, col) = SOURCES.with(|srcs| {
                let srcs = srcs.borrow();
                match srcs.get(span.file) {
                    Some((name, text)) => {
                        // `Span` est public : un début au milieu d'un
                        // caractère multi-octet recule sur sa frontière.
                        let mut start = span.start.min(text.len());
                        while start > 0 && !text.is_char_boundary(start) {
                            start -= 1;
                        }
                        let upto = &text[..start];
                        let line = upto.matches('\n').count() + 1;
                        let col = upto.rsplit('\n').next().unwrap_or("").chars().count() + 1;
                        (name.clone(), line, col)
                    }
                    None => ("?".to_string(), 0, 0),
                }
            });
            format!("⚠ warning: {msg} ({file}:{line}:{col})")
        })
        .collect()
}

/// Enregistre un fichier source (nom affiché, contenu) et rend son identifiant.
pub fn intern_source(name: impl Into<String>, source: impl Into<String>) -> FileId {
    SOURCES.with(|sources| {
        let mut sources = sources.borrow_mut();
        sources.push((name.into(), source.into()));
        sources.len() - 1
    })
}

/// (nom, texte) d'un fichier interné par son identifiant, si encore présent.
pub fn source_at(file: FileId) -> Option<(String, String)> {
    SOURCES.with(|srcs| srcs.borrow().get(file).cloned())
}

/// Copie du registre des sources au complet : le serveur LSP le fige par
/// document ouvert, car la compilation du document suivant écrase le
/// registre thread-local (`reset`) et invaliderait les spans en cache.
pub fn sources_snapshot() -> Vec<(String, String)> {
    SOURCES.with(|srcs| srcs.borrow().clone())
}

/// Warnings accumulés avec leurs spans (pour les diagnostics LSP).
pub fn take_warning_spans() -> Vec<(Span, String)> {
    WARNING_KEYS.with(|k| k.borrow_mut().clear());
    WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

/// Applique `f` au (nom, texte) d'un fichier interné sans les cloner :
/// pour les passes qui scrutent le source à chaque instruction (marqueurs
/// de position du codegen).
pub fn with_source_at<R>(file: FileId, f: impl FnOnce(&str, &str) -> R) -> Option<R> {
    SOURCES.with(|srcs| srcs.borrow().get(file).map(|(name, text)| f(name, text)))
}

/// État thread-local des diagnostics : registre des sources, portion en
/// cours, warnings accumulés. Transporté d'un thread à l'autre quand le
/// compilateur travaille sur un thread à grande pile
/// ([`crate::compiler::run_on_compiler_stack`]) : les identifiants de
/// fichiers restent valables pour le thread appelant, qui rend les
/// diagnostics.
pub(crate) struct DiagState {
    sources: Vec<(String, String)>,
    current: Span,
    warnings: Vec<(Span, String)>,
}

/// Retire l'état thread-local complet (le thread se retrouve comme après
/// [`reset`]).
pub(crate) fn take_state() -> DiagState {
    DiagState {
        sources: SOURCES.with(|s| std::mem::take(&mut *s.borrow_mut())),
        current: CURRENT.with(|c| c.replace(Span::NONE)),
        warnings: WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut())),
    }
}

/// Installe un état retiré par [`take_state`] sur le thread courant, à la
/// place du sien.
pub(crate) fn install_state(state: DiagState) {
    SOURCES.with(|s| *s.borrow_mut() = state.sources);
    CURRENT.with(|c| c.set(state.current));
    WARNINGS.with(|w| *w.borrow_mut() = state.warnings);
}

/// Oublie les fichiers enregistrés et la portion en cours. À appeler au début
/// de chaque compilation dans un processus qui en enchaîne plusieurs (fuzzing,
/// serveur LSP) : le registre grossit sinon à chaque source lexé.
pub fn reset() {
    SOURCES.with(|sources| sources.borrow_mut().clear());
    WARNINGS.with(|w| w.borrow_mut().clear());
    WARNING_KEYS.with(|k| k.borrow_mut().clear());
    set_current(Span::NONE);
}

/// Annonce la portion de source examinée en cours.
pub fn set_current(span: Span) {
    CURRENT.with(|current| current.set(span));
}

/// Portion de source examinée en cours.
pub fn current() -> Span {
    CURRENT.with(|current| current.get())
}

/// Annonce une portion de source le temps d'une portée : la portion précédente
/// est restaurée à la sortie (_sortie anticipée par `?` comprise).
pub fn enter(span: Span) -> SpanGuard {
    let guard = SpanGuard(Some(current()));
    set_current(span);
    guard
}

/// Restaurateur de [`enter`] : rendre la portion précédente en fin de portée.
pub struct SpanGuard(Option<Span>);

impl Drop for SpanGuard {
    fn drop(&mut self) {
        if let Some(previous) = self.0 {
            set_current(previous);
        }
    }
}

/// Erreur du compilateur : message, annotations (la première est principale),
/// notes.
#[derive(Debug, Clone)]
pub struct Diag {
    pub message: String,
    pub labels: Vec<(Span, String)>,
    pub notes: Vec<String>,
}

impl Diag {
    /// Erreur réduite à son message ; l'annotation principale est la portion
    /// de source en cours, s'il y en a une.
    pub fn error(message: impl Into<String>) -> Diag {
        let span = current();
        let labels = if span == Span::NONE {
            Vec::new()
        } else {
            vec![(span, String::new())]
        };
        Diag {
            message: message.into(),
            labels,
            notes: Vec::new(),
        }
    }

    /// Fixe l'annotation principale.
    pub fn with_span(mut self, span: Span, text: impl Into<String>) -> Diag {
        self.labels.insert(0, (span, text.into()));
        self
    }

    /// Ajoute une annotation secondaire (« déclarée ici », second opérande…).
    pub fn with_label(mut self, span: Span, text: impl Into<String>) -> Diag {
        self.labels.push((span, text.into()));
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Diag {
        self.notes.push(note.into());
        self
    }
}

impl From<String> for Diag {
    fn from(message: String) -> Diag {
        Diag::error(message)
    }
}

impl From<&str> for Diag {
    fn from(message: &str) -> Diag {
        Diag::error(message)
    }
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Accès au message (`diag.contains(..)`, `diag.to_lowercase()..`).
impl std::ops::Deref for Diag {
    type Target = str;

    fn deref(&self) -> &str {
        &self.message
    }
}

/// Remplace `Err(message)` : construit une erreur depuis un message, avec la
/// portion de source en cours. S'importe à la place du variant de prélude.
#[allow(non_snake_case)]
pub fn Err<T>(message: impl Into<Diag>) -> Result<T, Diag> {
    Result::Err(message.into())
}

/// Retire d'un message une position finale `à ligne:colonne`, redondante avec
/// l'en-tête du diagnostic. Seulement quand une annotation porte la position.
/// Même nettoyage pour le serveur LSP (`src/lsp.rs`) : le message publié ne
/// répète pas la position que la plage du diagnostic porte déjà.
pub fn strip_trailing_position(message: &str) -> String {
    let Some(at) = message.rfind(" à ") else {
        return message.to_string();
    };
    let tail = &message[at + " à ".len()..];
    let digits = |s: &str| s.chars().take_while(|c| c.is_ascii_digit()).count();
    // Chaque tranche est gardée : « à 2 », « à » ou « à 2: » doivent
    // rendre le message tel quel, jamais paniquer (`tail[line + 1..]` sur
    // un reste plus court était hors bornes).
    let line = digits(tail);
    let Some(after_line) = tail.get(line..) else {
        return message.to_string();
    };
    let Some(after_colon) = after_line.strip_prefix(':') else {
        return message.to_string();
    };
    let after_col = line + 1 + digits(after_colon);
    let is_position = line > 0 && digits(after_colon) > 0;
    if !is_position {
        return message.to_string();
    }
    let rest = tail[after_col..].trim_start();
    let parenthetical = rest.starts_with('(')
        && rest.ends_with(')')
        && rest.matches('(').count() == rest.matches(')').count();
    if rest.is_empty() {
        message[..at].to_string()
    } else if parenthetical {
        // La position est répétée par l'en-tête ; la précision qui la suit reste.
        format!("{} {}", &message[..at], rest)
    } else if let Some(after) = rest.strip_prefix(": ") {
        // `Erreur de syntaxe à 2:18 : message` : le message continue.
        format!("{} : {}", &message[..at], after)
    } else {
        message.to_string()
    }
}

/// Fichiers enregistrés et diagnostic, dans les types de `codespan-reporting`.
fn codespan(
    diag: &Diag,
) -> (
    codespan_reporting::files::SimpleFiles<String, String>,
    codespan_reporting::diagnostic::Diagnostic<usize>,
) {
    use codespan_reporting::diagnostic::{Diagnostic, Label};
    use codespan_reporting::files::SimpleFiles;

    // Seuls les fichiers réellement annotés sont ajoutés (et copiés) :
    // cloner tout le registre — un programme et ses imports — pour chaque
    // diagnostic coûtait une copie de toutes les sources à chaque erreur.
    let wanted: HashSet<FileId> = diag.labels.iter().map(|(span, _)| span.file).collect();
    let mut files = SimpleFiles::new();
    let mut ids = HashMap::new();
    SOURCES.with(|sources| {
        for id in &wanted {
            if let Some((name, source)) = sources.borrow().get(*id) {
                ids.insert(*id, files.add(name.clone(), source.clone()));
            }
        }
    });

    let shown = |span: &Span| span.end > span.start && ids.contains_key(&span.file);
    let has_primary = diag.labels.first().is_some_and(|(span, _)| shown(span));
    // Une position déjà écrite dans le message serait répétée par l'en-tête.
    let message = if has_primary {
        strip_trailing_position(&diag.message)
    } else {
        diag.message.clone()
    };
    let report = if has_primary {
        let labels = diag
            .labels
            .iter()
            .take_while(|(span, _)| shown(span))
            .enumerate()
            .map(|(i, (span, text))| {
                let &file_id = &ids[&span.file];
                let range = span.start..span.end;
                if i == 0 {
                    Label::primary(file_id, range).with_message(text.clone())
                } else {
                    Label::secondary(file_id, range).with_message(text.clone())
                }
            })
            .collect();
        Diagnostic::error()
            .with_message(message)
            .with_labels(labels)
    } else {
        Diagnostic::error().with_message(message)
    };
    let report = if diag.notes.is_empty() {
        report
    } else {
        report.with_notes(diag.notes.clone())
    };
    (files, report)
}

/// Met un diagnostic en forme, sans couleur : `fichier:ligne:colonne : erreur :
/// message`, puis l'extrait de code souligné.
pub fn render(diag: &Diag) -> String {
    use codespan_reporting::term;

    let (files, report) = codespan(diag);
    let mut out = String::new();
    let _ = term::emit_to_string(&mut out, &term::Config::default(), &files, &report);
    out
}

/// Affiche un diagnostic sur stderr, avec des couleurs si c'est un terminal.
pub fn print(diag: &Diag) {
    use codespan_reporting::term;
    use codespan_reporting::term::termcolor::{ColorChoice, StandardStream};

    let (files, report) = codespan(diag);
    let writer = StandardStream::stderr(ColorChoice::Auto);
    let _ = term::emit_to_write_style(
        &mut writer.lock(),
        &term::Config::default(),
        &files,
        &report,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailing_position_is_stripped_only_at_the_end() {
        assert_eq!(strip_trailing_position("x à 2:18"), "x");
        assert_eq!(
            strip_trailing_position("x à 2:18 (attendu ';')"),
            "x (attendu ';')"
        );
        assert_eq!(
            strip_trailing_position("x à 2:18 (voir (a))"),
            "x (voir (a))"
        );
        assert_eq!(
            strip_trailing_position("Erreur de syntaxe à 2:18 : suite"),
            "Erreur de syntaxe : suite"
        );
        assert_eq!(strip_trailing_position("sans position"), "sans position");
    }

    #[test]
    fn trailing_position_never_panics_on_the_edges() {
        // Revue du 13/12 (B7) : « à 2 », « à », « à 2: », « à 12é »…
        for m in [
            "x à 2",
            "x à ",
            "x à 2:",
            "x à 12é",
            "x à 2:3x",
            "x à",
            "à 2:3",
            "x à 007:04 suite",
        ] {
            // Rendu sans panique, et seul un vrai `ligne:colonne` final est retiré.
            let out = strip_trailing_position(m);
            assert!(!out.is_empty(), "{m}");
        }
        // Sans `: ` après la position, le message est conservé tel quel.
        assert_eq!(
            strip_trailing_position("x à 007:04 suite"),
            "x à 007:04 suite"
        );
        assert_eq!(strip_trailing_position("x à 007:04 : suite"), "x : suite");
    }

    #[test]
    fn warnings_are_deduplicated_in_constant_time_per_warning() {
        reset();
        let file = intern_source("w.ag", "a\nb\n");
        let span = Span {
            file,
            start: 1,
            end: 2,
        };
        for _ in 0..1000 {
            warn_at(span, "code mort");
        }
        warn_at(span, "autre");
        let warns = take_warnings();
        assert_eq!(warns.len(), 2, "{warns:?}");
        // Après `take`, un même avertissement peut être émis de nouveau.
        warn_at(span, "code mort");
        assert_eq!(take_warnings().len(), 1);
        reset();
    }

    #[test]
    fn only_annotated_sources_are_handed_to_the_renderer() {
        let a = intern_source("a.ag", "aaa\n");
        let _b = intern_source("b.ag", "bbb\n");
        let diag = Diag::error("une erreur").with_span(
            Span {
                file: a,
                start: 0,
                end: 3,
            },
            "",
        );
        let text = render(&diag);
        assert!(text.contains("a.ag:1:1"), "{text}");
        assert!(!text.contains("b.ag"), "{text}");
        reset();
    }

    #[test]
    fn reset_forgets_the_registered_sources() {
        let file = intern_source("a.ag", "मान x = १ ;\n");
        let span = Span {
            file,
            start: 10,
            end: 13,
        };
        let diag = Diag::error("un").with_span(span, "");
        assert!(render(&diag).contains("a.ag:1:5"));
        reset();
        // Plus de source à montrer : le message reste, sans position ni extrait.
        assert_eq!(render(&diag).trim_end(), "error: un");
        // Les identifiants repartent de zéro.
        assert_eq!(intern_source("b.ag", ""), 0);
        reset();
    }

    #[test]
    fn error_takes_the_current_span_and_renders_an_excerpt() {
        let file = intern_source("t.ag", "मान x = १ ;\n");
        // `x =` commence au 4e caractère du fichier (मान fait 9 octets).
        set_current(Span {
            file,
            start: 10,
            end: 13,
        });
        let diag = Diag::error("Incohérence à 1:4");
        assert_eq!(diag.message, "Incohérence à 1:4");
        let text = render(&diag);
        assert!(text.contains("t.ag:1:5"), "{text}");
        assert!(
            !text.contains("à 1:4"),
            "la position répétée est retirée : {text}"
        );
        assert!(text.contains("Incohérence"), "{text}");
        assert!(text.contains("^^^"), "{text}");
        set_current(Span::NONE);
    }
}
