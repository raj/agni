//! Utilitaires partagés par les cibles de fuzzing.
#![allow(dead_code)]

use std::any::Any;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, mpsc};

/// Taille de pile du thread d'exécution, alignée sur le pilote `agnic`
/// (`src/main.rs`, 512 Mio) : sans elle, un débordement de pile dans le
/// harnais libFuzzer (pile par défaut ~8 Mio) ne prouverait rien sur le
/// pilote réel. La mémoire virtuelle est réservée paresseusement par l'OS.
const WORKER_STACK_SIZE: usize = 512 * 1024 * 1024;

type Job = Box<dyn FnOnce() + Send + 'static>;
type JobResult = Result<(), Box<dyn Any + Send + 'static>>;

struct Worker {
    tx: mpsc::SyncSender<Job>,
    rx: mpsc::Receiver<JobResult>,
}

/// Répertoire de base des imports, vide : un `आयात` (import) relatif produit
/// par le fuzzing échoue proprement au lieu de lire un fichier du dépôt ou du
/// répertoire courant. La bibliothèque standard est détournée vers le même
/// répertoire vide, par `AGNI_STD_DIR`, pour la même raison.
pub fn empty_dir() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("agni-fuzz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("création du répertoire de fuzzing");
        // Sûr : appelé une seule fois, avant la création du thread ouvrier
        // (le harnais libFuzzer est monothread par défaut et `worker()` appelle
        // `empty_dir()` avant `thread::Builder::spawn`).
        unsafe { std::env::set_var("AGNI_STD_DIR", &dir) };
        dir
    })
}

fn worker() -> &'static Mutex<Option<Worker>> {
    static WORKER: OnceLock<Mutex<Option<Worker>>> = OnceLock::new();
    WORKER.get_or_init(|| {
        // Initialiser `AGNI_STD_DIR` tant que le processus est encore monothread.
        let _ = empty_dir();

        let (job_tx, job_rx) = mpsc::sync_channel::<Job>(0);
        let (res_tx, res_rx) = mpsc::sync_channel::<JobResult>(0);

        let spawned = std::thread::Builder::new()
            .name("agni-fuzz".to_string())
            .stack_size(WORKER_STACK_SIZE)
            .spawn(move || {
                // Ce thread a la pile du compilateur : ses points d'entrée
                // (`compile_to_ir`, frontend) s'y exécutent directement, sans
                // ouvrir de worker supplémentaire à chaque itération.
                agni::compiler::mark_on_compiler_stack();
                while let Ok(job) = job_rx.recv() {
                    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    if res_tx.send(res).is_err() {
                        break;
                    }
                }
            });

        match spawned {
            Ok(_) => Mutex::new(Some(Worker {
                tx: job_tx,
                rx: res_rx,
            })),
            // En cas d'échec (ex. limite mémoire virtuelle stricte), on retombe
            // sur le thread courant, comme le pilote `agnic`.
            Err(_) => Mutex::new(None),
        }
    })
}

/// Exécute `f` sur un thread ouvrier persistant doté d'une pile de 512 Mio
/// (comme le pilote `agnic`), réutilisé entre les itérations libFuzzer afin
/// d'éviter la création/destruction d'un thread OS à chaque entrée.
///
/// Réinitialise les diagnostics thread-local (`agni::diag::reset()`) sur le
/// thread qui exécute effectivement `f`.
pub fn run_with_large_stack<F>(f: F)
where
    F: FnOnce() + Send + 'static,
{
    let guard = worker().lock().unwrap_or_else(|e| e.into_inner());
    let Some(w) = guard.as_ref() else {
        agni::diag::reset();
        f();
        return;
    };
    let job: Job = Box::new(move || {
        // Chaque itération est une compilation : ne pas garder les sources des
        // précédentes dans le stockage thread-local du thread exécutant.
        agni::diag::reset();
        f();
    });
    if w.tx.send(job).is_err() {
        drop(guard);
        panic!("le thread ouvrier du harnais fuzz est indisponible");
    }
    match w.rx.recv() {
        Ok(Ok(())) => {}
        Ok(Err(payload)) => {
            drop(guard);
            std::panic::resume_unwind(payload);
        }
        Err(_) => {
            drop(guard);
            panic!("le thread ouvrier du harnais fuzz s'est arrêté inopinément");
        }
    }
}
