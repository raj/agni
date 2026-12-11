# PLAN_P2AF — Module `vec` stdlib (vecteurs et matrices)

Item P3 du TODO (ligne 343) : **`vec`** : vecteurs
(`vec2`/`vec3`/`vec4`), matrices (`mat3`/`mat4`), quaternions.
Tranche limitée : vecteurs flottants et matrices 4×4 (matrices
2×2/3×3 et quaternions hors vague — `Mat4` suffit à la
transformation affine usuelle).

## Décisions

- **D1. Types.** `Vec2`/`Vec3`/`Vec4` (`dashamsha` en ligne),
  `Mat4 { m: dashamsha[16] }` en convention **row-major**
  (`m[row*4 + col]`), multiplication `a.multiply(b)` = appliquer
  `b` puis `a`, transformation de point avec `w = 1` et division
  par `w` résultant s'il est non nul.
- **D2. API Vec.** Par type : `add`, `sub`, `scale(s)`, `neg()`,
  `dot(other)`, `length()`, `length_squared()`, `normalized()`
  (vecteur nul → `ganita` division par zéro évitée : renvoie le
  vecteur nul). `Vec3` ajoute `cross(other)`.
- **D3. API Mat4.** `mat4_identity()`, `mat4_zero()`,
  `multiply(other)`, `transform_point(Vec3) -> Vec3`,
  `transform_vector(Vec3) -> Vec3` (w = 0, pas de division),
  `transpose()`, `trace()`.
- **D4. Borne de vague.** Pas de quaternions, pas de Mat2/Mat3,
  pas de décomposition d'inverse/déterminant, pas de variantes
  entières des vecteurs (`Vec3` est flottant uniquement).

## Étapes

- [ ] Plan (ce commit).
- [x] `std/vec.ag` : Vec2/Vec3/Vec4 + méthodes, Mat4 + méthodes ;
  import dans `std/mula.ag` (après `algo.ag`/`os.ag`).
- [x] Fixture `run/vec_math.ag` (produit vectoriel/scalaire,
  norme 3-4-5, normalisation, translation Mat4 sur point et
  vecteur, identité et transposée).
- [x] Docs : § stdlib, TODO ligne 343 annotée tranche limitée, bilan.

## Bilan

> **Bilan module vec (rempli en clôture, commit de base `1b1db9b`).**
>
> - **Tests unitaires** : 309 inchangé (Agni pur) ; suite e2e/cli/API verte. **Fixture ajoutée** : `run/vec_math.ag`.
> - **Livré** : Vec2/Vec3/Vec4 + cross, Mat4 row-major complet (identité, produit, transformations point/vecteur, transposée, trace).
> - **Inattendus** : aucun — les champs tableaux fixes de `Mat4` et les méthodes mutantes par valeur fonctionnent tels quels.
> - **Reste** : Mat2/Mat3, quaternions, variantes entières (ligne 343 annotée, non cochée).
