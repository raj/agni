//! Partagé par les cibles qui analysent un programme entier.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::OnceLock;

/// Répertoire de base des imports, vide : un `आयात` (import) relatif produit
/// par le fuzzing échoue proprement au lieu de lire un fichier du dépôt ou du
/// répertoire courant. La bibliothèque standard est détournée vers le même
/// répertoire vide, par `AGNI_STD_DIR`, pour la même raison.
pub fn empty_dir() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("agni-fuzz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("création du répertoire de fuzzing");
        // Sûr : appelé une seule fois, avant tout fil d'exécution parallèle
        // (le harnais libFuzzer est monothread par défaut).
        unsafe { std::env::set_var("AGNI_STD_DIR", &dir) };
        dir
    })
}
