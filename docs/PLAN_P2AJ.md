# PLAN_P2AJ — Compléter `vec` : Mat2/Mat3 et quaternions

Reste de l'item TODO ligne 343 après P2AF (`Vec2/3/4` + `Mat4`) :
matrices `mat2`/`mat3` et quaternions, même style `std/vec.ag`.

## Décisions

- **D1. Mat2.** `Mat2 { m: dashamsha[4] }` row-major ;
  `mat2_zero()`/`mat2_identity()`, méthodes `multiply`,
  `transform_point`/`transform_vector(Vec2)`, `transpose()`,
  `trace()`, `determinant()`.
- **D2. Mat3.** `Mat3 { m: dashamsha[9] }` row-major ;
  `mat3_zero()`/`mat3_identity()`, `multiply`,
  `transform_point`/`transform_vector(Vec3)` (translation en
  colonne 3), `transpose()`, `trace()`, `determinant()`
  (formule de Sarus).
- **D3. Quaternion.** `Quaternion { x, y, z, w }` (partie vectorielle
  puis scalaire) : `multiply` (Hamilton), `conjugate()`, `norm()`,
  `normalized()` (nul → identité), `rotate(v: Vec3) -> Vec3` via
  `q·v·q̄`, constructeur libre `quaternion_from_axis_angle(axis,
  angle)` (axe normalisé en interne, via `std/ganita.ag`).
- **D4. Vec2.** Ajout de `cross(other) -> dashamsha` (composante z
  du produit vectoriel 2D), symétrique des autres dimensions.
- **D5. Borne.** Pas de décomposition en angles d'Euler, pas
  d'inverse matriciel, pas de variantes entières.

## Étapes

- [ ] Plan (ce commit).
- [x] `std/vec.ag` : Mat2, Mat3, Quaternion, `Vec2.cross` ;
  import `std/ganita.ag` pour sin/cos.
- [x] Fixture `run/vec_mat_quat.ag` (déterminants connus,
  translation Mat3, rotation quaternion 90° autour de z).
- [x] Docs : § stdlib, TODO ligne 343 cochée, bilan.

## Bilan

> **Bilan Mat2/Mat3/quaternions (rempli en clôture, commit de base `ec6c8d7`).**
>
> - **Tests unitaires** : 309 inchangé (Agni pur) ; suite e2e/cli/API verte. **Fixture ajoutée** : `run/vec_mat_quat.ag`.
> - **Livré** : Mat2/Mat3 complets (produit, transformations, transposée, trace, déterminant), Quaternion (Hamilton, rotation, axe-angle via libm), `Vec2.cross` scalaire. La ligne TODO `vec` est complète.
> - **Inattendus** : aucun — `std/vec.ag` importe désormais `std/ganita.ag` pour sin/cos (aucun cycle : ganita n'importe pas vec).
> - **Reste** : inverses matriciels et décomposition d'Euler (hors périmètre D5).
