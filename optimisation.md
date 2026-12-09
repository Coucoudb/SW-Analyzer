# Plan d’amélioration du moteur d’optimisation SW

Ce document décrit les corrections et optimisations à appliquer au dépôt après l’ajout du worker dédié. L’objectif est d’améliorer les performances de recherche tout en conservant une interface réactive.

## 1. Objectifs

Les modifications sont organisées en trois axes :

1. fiabiliser le transport entre Leptos, JavaScript et le moteur WASM ;
2. réduire le coût CPU et les allocations de la DFS ;
3. simplifier le build et mesurer les gains sans modifier les résultats.

Ordre recommandé :

```text
Protocole worker
→ annulation et état UI
→ nettoyage de la DFS
→ élagage
→ instrumentation
→ parallélisme éventuel
```

Ne commencez pas par le parallélisme : corriger les allocations et les contraintes devrait déjà réduire considérablement le nombre de combinaisons parcourues.

---

## 2. Établir un protocole worker unique

### 2.1. Choisir un format

Utilisez uniquement des objets JavaScript structurés avec `postMessage`, ou uniquement des chaînes JSON. Mélanger les deux rend le debugging inutilement compliqué.

Je recommande des objets JSON structurés :

```json
{
  "version": 1,
  "type": "ready",
  "request_id": null
}
```

```json
{
  "version": 1,
  "type": "optimize",
  "request_id": 42,
  "params": {}
}
```

```json
{
  "version": 1,
  "type": "result",
  "request_id": 42,
  "elapsed_ms": 125.4,
  "explored_count": 250000,
  "builds": []
}
```

```json
{
  "version": 1,
  "type": "error",
  "request_id": 42,
  "error": "Une description lisible"
}
```

### 2.2. Définir les types côté Rust

Dans `crates/optimizer-worker/src/lib.rs`, conserver les DTO actuels, mais placer le champ `type` dans une seule structure ou une énumération :

```rust
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WorkerResponse {
    Ready {
        version: u32,
    },
    Result {
        version: u32,
        request_id: u64,
        elapsed_ms: f64,
        explored_count: usize,
        builds: Vec<BuildDto>,
    },
    Error {
        version: u32,
        request_id: u64,
        error: String,
    },
}
```

Pour les requêtes :

```rust
#[derive(Serialize, Deserialize)]
struct OptimizeRequest {
    version: u32,
    request_id: u64,
    params: OptimizeParamsDto,
}
```

Vérifiez au minimum :

- que `version == 1` ;
- que `request_id != 0` ;
- que `top_n > 0` ;
- que les numéros de slots sont compris entre 1 et 6 ;
- que les tableaux ne contiennent pas de runes invalides.

Une requête mal formée doit retourner une réponse `error`, sans lancer l’optimiseur.

### 2.3. Corriger le script JavaScript

Dans `worker/optimizer-worker.js`, remplacez les réponses enchaînées avec des formats différents par une fonction commune :

```javascript
function postReady() {
  self.postMessage({
    type: "ready",
    version: 1,
  });
}

function postError(requestId, error) {
  self.postMessage({
    type: "error",
    version: 1,
    request_id: requestId ?? null,
    error: String(error),
  });
}
```

À l’initialisation :

```javascript
init()
  .then(() => {
    ready = true;
    postReady();
  })
  .catch((error) => {
    postError(null, `Initialisation WASM impossible : ${error}`);
  });
```

Pour un calcul :

```javascript
self.onmessage = async (event) => {
  const request = event.data;

  if (request?.type !== "optimize") {
    postError(request?.request_id, "Type de message non pris en charge");
    return;
  }

  await initialized;

  try {
    const responseJson = optimize_json(JSON.stringify(request.params));
    const response = JSON.parse(responseJson);
    response.type = "result";
    response.request_id = request.request_id;
    self.postMessage(response);
  } catch (error) {
    postError(request.request_id, error);
  }
};
```

Le `request_id` doit être transmis indépendamment des données renvoyées par Rust.

### 2.4. Corriger le bridge Rust côté application

Dans `crates/app/src/worker.rs` :

- ne pas tester uniquement `event.data().as_string()` ;
- fournir un gestionnaire pour des objets JavaScript structurés ;
- identifier les messages `ready`, `result` et `error`.

Les champs devraient être lus via une structure DTO sérialisable ou avec `serde_wasm_bindgen`.

Si vous utilisez encore des chaînes JSON, désérialisez tout avec `serde_json::from_str`, puis faites chaque branche `type/status` explicitement.

Dans tous les cas :

- `running.set(true)` lors de l’envoi ;
- `running.set(false)` lorsque `result` ou `error` arrive ;
- afficher l’erreur dans `OptimizerState.error` ;
- ignorer une réponse dont `request_id` ne correspond pas à la dernière requête ;
- ne jamais laisser `running` bloqué après une erreur.

### 2.5. Supprimer l’ancien chemin Rayon

Après validation du worker dédié, retirez de `crates/app/Cargo.toml` :

- `optimizer` avec `features = ["threads"]` ;
- la dépendance `wasm-bindgen-rayon` ;
- toutes les dépendances rendues inutiles par ce chemin.

La feature `threads` peut rester pour les benchmarks et les tests natifs dans `crates/optimizer`, mais elle ne doit plus être embarquée dans le binaire principal de l’application.

Retirez également :

- `WorkerPool::init()` ;
- `cross_origin_isolated()` pour le pool ;
- les états `used_parallel` et `pool_threads` dans `OptimizerState`;
- les branches Rayon dans `run_optimization()`.

---

## 3. Corriger le protocole de résultats

### 3.1. Ajouter les détails complets des runes

Le DTO actuel renvoie les identifiants, mais pas les objets complets `BuildRune` nécessaires au détail ([`crates/optimizer-worker/src/lib.rs`, lignes 114–127](https://github.com/Coucoudb/SW-Analayzer/blob/e496a2e24231e0c13baedf1a47aea327a4e09d15/crates/optimizer-worker/src/lib.rs#L114-L127)).

Ajoutez au `BuildDto` :

```rust
#[derive(Serialize, Deserialize)]
struct BuildRuneDto {
    id: u64,
    slot: u8,
    set: u8,
    stars: u8,
    level: u8,
    main_typ: u8,
    main_value: i32,
    innate_typ: u8,
    innate_value: i32,
    subs: Vec<(u8, i32)>,
}
```

Ajoutez ensuite :

```rust
runes: Vec<BuildRuneDto>,
```

dans `BuildDto`.

Cette modification évite de reconstruire des données avec `runes: Vec::new()` et garantit que le panneau de détail reçoit exactement les runes retenues.

### 3.2. Ajouter le nombre réel de feuilles explorées

Dans `OptimizeResponse`, le champ `explored_count` est actuellement remplacé par `builds.len()` dans `crates/optimizer-worker/src/lib.rs`.

Modifiez le moteur pour retourner séparément :

- le nombre de feuilles effectivement évaluées ;
- les builds retenus ;
- éventuellement le nombre de branches coupées.

Une API possible :

```rust
pub struct OptimizeOutcome {
    pub builds: Vec<Build>,
    pub explored_count: usize,
    pub pruned_count: usize,
}
```

Conservez `optimize()` pour compatibilité :

```rust
pub fn optimize(params: &OptimizeParams) -> Vec<Build> {
    optimize_with_stats(params).builds
}
```

Utilisez `OptimizeOutcome` dans le worker.

---

## 4. Réduire les allocations dans la DFS

Les modifications suivantes sont prioritaires dans `crates/optimizer/src/engine.rs`.

### 4.1. Supprimer le clone de `by_slot`

Dans chaque niveau récursif, cette ligne copie toute la liste :

```rust
let candidates: Vec<usize> = self.by_slot[slot as usize].clone();
```

Remplacez-la par une itération directe sur la tranche :

```rust
for candidate_pos in 0..self.by_slot[slot as usize].len() {
    let idx = self.by_slot[slot as usize][candidate_pos];
    // ...
}
```

Si l’emprunt de `self` pose problème, copiez uniquement un index à la fois. Ne clonez pas toute la `Vec`.

### 4.2. Supprimer la sauvegarde des sous-stats dans une allocation

Dans la même boucle, cette construction est inutilement coûteuse :

```rust
r.subs.iter().map(|s| (s.typ, s.value)).collect::<Vec<_>>()
```

Pré-calculer les contributions une fois dans une structure dédiée :

```rust
#[derive(Clone, Copy)]
struct RuneEffects {
    main: (u8, i32),
    innate: (u8, i32),
    subs: [(u8, i32); 4],
    sub_count: u8,
}
```

Toute sous-stat absente peut être représentée par `(0, 0)`.

Ajoutez à `Rune` ou à une structure préparée une méthode donnant les effets, sans créer une nouvelle `Vec`.

### 4.3. Remplacer les copies complètes de `Flat`

Dans la boucle DFS, `saved_flat = self.flat` crée une copie de petite structure, ce qui est acceptable en soi. Ce qui serait préférable est une remontée avec sauvegarde/restitution explicite.

La forme actuelle est correcte :

```rust
let saved_flat = self.flat;
let saved_count = self.set_counts[set_u8 as usize];
```

mais évitez d’ajouter des allocations autour. Conservez seulement cette restauration locale :

```rust
self.flat = saved_flat;
self.set_counts[set_u8 as usize] = saved_count;
```

### 4.4. Construire une structure préparée une seule fois

Au début de `optimize_with_progress`, préparez :

- les runes sans les runes verrouillées ;
- les listes par slot ;
- une liste triée par slot ;
- un masque ou tableau de sets autorisés ;
- un tableau des contributions par rune ;
- un tableau indiquant pour chaque slot les candidats compatibles.

Évitez de recloner les mêmes structures dans chaque branche.

### 4.5. Pré-filtrer les runes inutiles

Avant la DFS, retirez les runes qui :

- sont verrouillées ;
- ont un slot invalide ;
- sont exclues par `allowed_sets` ;
- ne peuvent servir aucun set requis dans aucun slot compatible ;
- sont déjà identifiées comme strictement dominées pour toutes les contraintes.

Attention : n’appliquez aucune suppression qui pourrait éliminer une rune nécessaire pour un set 2 pièces ou 4 pièces.

---

## 5. Accélérer les checks de set

### 5.1. Maintenir les compteurs des sets requis

À chaque profondeur, `placed_count()` parcourt jusqu’à six positions choisies ([`engine.rs`, lignes 414–421](https://github.com/Coucoudb/SW-Analayzer/blob/e496a2e24231e0c13baedf1a47aea327a4e09d19/crates/optimizer/src/engine.rs#L414-L421)).

Maintenez déjà un tableau de compteurs par set.

`mandatory_set()` peut lire directement :

```rust
remaining_need = needed_set - set_counts[set_id]
```

sans parcourir `chosen`.

### 5.2. Pré-calculer les besoins totaux

Stockez les besoins totaux dans `Engine` :

```rust
required_count: [u8; 26],
```

avec la somme des exigences de chaque set.

Cela évite de relire `self.reqs` à chaque nœud.

### 5.3. Retirer le contrôle redondant des set requirements

Dans `optimize_with_progress`, les blocs de vérification aux lignes 672–700 sont dupliqués. Gardez une seule fonction :

```rust
fn check_feasibility(params: &OptimizeParams, runes: &[Rune]) -> bool
```

L’implémentation parallèle possède déjà une fonction similaire dans `parallel.rs`.

Factorisez-la dans `engine.rs` pour éviter les divergences.

### 5.4. Vérifier les sets à la feuille

La vérification finale de tous les sets peut être remplacée par une vérification du tableau préparé :

```rust
for req in &self.required_count {
    if set_counts[req.set] < req.pieces {
        return;
    }
}
```

Le tableau doit contenir uniquement les sets réellement requis.

---

## 6. Ajouter l’élagage des contraintes statistiques

À la feuille, `satisfies_min()` vérifie les huit statistiques ([`engine.rs`, lignes 306–315](https://github.com/Coucoudb/SW-Analayzer/blob/e496a2e24231e0c13baedf1a47aea327a4e09d19/crates/optimizer/src/engine.rs#L306-L315)).

Pour gagner du temps, calculez une borne supérieure optimiste avant d’explorer les slots restants.

### 6.1. Pré-calculer les meilleures valeurs restantes

Pour chaque slot, pré-calculer :

- meilleur HP plat ;
- meilleur HP % ;
- meilleure ATK ;
- meilleur SPD ;
- meilleur CR ;
- meilleur CD ;
- meilleure précision ;
- meilleure résistance ;
- meilleure contribution aux sets.

Le calcul doit respecter les contraintes de set.

### 6.2. Ajouter une borne par profondeur

À chaque appel `dfs(depth)` :

```rust
if !can_still_satisfy_min(depth) {
    self.pruned += 1;
    return;
}
```

La borne peut être optimiste : elle doit ne jamais sous-estimer une statistique atteignable. Il est préférable d’élaguer moins que d’écarter un build valide.

### 6.3. Commencer par les contraintes les plus restrictives

Trier les tests internes selon la contrainte la plus susceptible d’éliminer une branche :

- HP min ;
- ATK min ;
- SPD min ;
- CR/CD/PRÉ/RÉS selon les cases remplies.

Cela ne change pas les résultats mais peut réduire fortement les branches explorées.

---

## 7. Améliorer l’ordre d’exploration

Le tri actuel utilise la somme des sous-stats, quel que soit l’objectif ([`engine.rs`, lignes 657–665](https://github.com/Coucoudb/SW-Analayrez/blob/e496a2e24231e0c13baedf1a47aea327a4e09d19/crates/optimizer/src/engine.rs#L657-L665)).

### 7.1. Ajouter un score de priorité selon `SortKey`

Pour une recherche par `Spd`, priorisez les runes avec :

- SPD principale ;
- sous-stat SPD ;
- bonus Swift ;
- vitesse flat.

Pour une recherche par `Damage`, priorisez :

- ATK % ;
- ATK flat ;
- CD ;
- CR ;
- Rage 4 pièces.

Pour les statistiques minimales, ajoutez un bonus aux runes qui contribuent aux contraintes les plus proches de leur seuil.

### 7.2. Ne modifier que l’ordre d’examen

Le tri des candidats doit être utilisé uniquement pour examiner les bonnes branches en premier. Il ne doit pas filtrer ou supprimer des candidats.

### 7.3. Conserver un test de déterminisme

Ajoutez un test vérifiant que les résultats sont identiques quelle que soit l’ordre initial des runes.

---

## 8. Mettre en cache les données non modifiées

### 8.1. Préparer les runes une fois par membre

Dans `OptimizeParams`, envoyer toute la liste `bx2.runes.clone()` peut être évité si elle ne change pas entre les calculs.

Faites pré-calculer côté worker ou côté UI :

- runes disponibles ;
- runes verrouillées ;
- listes par slot ;
- données préparées pour une nouvelle requête.

Pour une première version, réutilisez au moins les structures locales du moteur sans les reconstruire dans chaque appel.

### 8.2. Réutiliser le worker

Ne créez pas un nouveau worker à chaque clic.

Créez-le une fois :

- après le chargement du profil ;
- lorsque l’utilisateur ouvre l’optimiseur ;
- ou au premier lancement.

Évitez les créations multiples pendant une recherche en cours.

### 8.3. Maintenir une file de requêtes

Si l’utilisateur lance plusieurs recherches :

- incrémentez un `request_id` monotone ;
- ignorez les réponses obsolètes ;
- éventuellement annulez un calcul précédent.

Pour annuler rapidement :

- créez un nouveau worker ;
- terminez l’ancien ;
- réinitialisez `running` ;
- désignez le nouveau worker comme actif.

Une annulation coopérative demande une interface de recherche découpée en blocs.

---

## 9. Améliorer les états de progression

### 9.1. Ajouter les états suivants

Dans `OptimizerState` :

```rust
pub enum OptimizationStatus {
    Idle,
    Starting,
    Running,
    Cancelling,
    Succeeded,
    Failed,
}
```

Remplacez la combinaison de booléens `running`, `error`, `used_parallel`, etc. par cet état unique.

Cette modification simplifie :

- le bouton « Calculer » ;
- l’affichage du chargement ;
- les changements d’onglet ;
- les réponses tardives ;
- les nouveaux calculs.

### 9.2. Afficher une progression réelle

La DFS peut envoyer périodiquement :

```json
{
  "type": "progress",
  "request_id": 42,
  "explored_count": 500000
}
```

Ne pas envoyer un message à chaque feuille : utilisez un intervalle temporel ou un compteur tous les 4096/65536 nœuds.

Dans l’UI :

- mettre à jour une barre de progression si une estimation est disponible ;
- afficher le nombre de candidats déjà parcourus ;
- afficher la durée écoulée ;
- conserver une animation légère.

### 9.3. Ne pas bloquer l’interface au démarrage du worker

Au chargement du WASM, affichez clairement :

```text
Initialisation du moteur…
```

Puis désactivez uniquement le bouton « Calculer ».

---

## 10. Optimiser l’affichage des résultats

### 10.1. Limiter le rendu initial

Top 50 est acceptable. Si vous augmentez la limite, évitez de créer tous les éléments détaillés immédiatement.

Pour `ResultsPanel` :

- affichez les premières lignes ;
- ajoutez une pagination ;
- ou virtualisez la liste ;
- ne construisez le détail que lorsque une ligne est sélectionnée.

### 10.2. Éviter les clones inutiles de résultats

Dans `optimizer.rs`, chaque ligne lit les résultats avec des clones Leptos potentiellement lourds.

Conservez dans les signals :

- des builds résumés ;
- des détails chargés à la sélection ;
- ou les IDs/résultats principaux séparés des détails complets.

### 10.3. Ajouter une limite maximale raisonnable

Conservez une limite telle que 500 ou augmentez-la ensuite avec pagination.

Pour les grands résultats :

- utilisez 50 pour l’affichage initial ;
- proposez des pages de 50 ;
- gardez les builds complets en mémoire ou cachez-les.

---

## 11. Nettoyer le build

### 11.1. Remplacer les trois modes actuels

Le dépôt contient encore une logique de build atomique dans `build.sh` alors que l’application doit maintenant passer par un worker dédié.

Nouveau script visé :

```text
./build.sh
  1. build de l’application UI
  2. build du worker
  3. génération des wasm-bindgen
  4. copie des artefacts dans dist/
  5. wasm-opt sur les deux WASM mono-thread
```

Modes proposés :

```bash
./build.sh
./build.sh --dev
./build.sh --no-opt
```

Il ne doit pas être nécessaire de choisir un mode atomique pour l’utilisateur final.

### 11.2. Compiler l’application sans Rayon

Le build principal doit utiliser uniquement :

```text
+bulk-memory
+mutable-globals
```

sans `+atomics`, `--import-memory`, `--max-memory` ni patches de mémoire partagée.

### 11.3. Compiler le worker sans Rayon

Le worker WASM doit être mono-thread :

```bash
RUSTFLAGS="-C target-feature=+bulk-memory,+mutable-globals" \
cargo build \
  --release \
  --target wasm32-unknown-unknown \
  -p optimizer-worker
```

Puis :

```bash
wasm-bindgen \
  --target web \
  --out-dir dist/optimizer-worker/pkg \
  target/wasm32-unknown-unknown/release/optimizer_worker.wasm
```

Appliquez `wasm-opt -O3` au worker mono-thread.

### 11.4. Copier le worker JavaScript

Dans le build final :

```text
dist/
├── optimizer-worker/
│   ├── optimizer-worker.js
│   └── pkg/
│       ├── optimizer_worker.js
│       └── optimizer_worker_bg.wasm
└── ...
```

Le chemin JS doit être relatif à l’application afin de fonctionner sous `localhost`, un sous-chemin ou une URL HTTPS statique.

### 11.5. Retirer la documentation obsolète

Après la séparation :

- retirez les explications sur `wasm-bindgen-rayon` dans `BUILD.md` ;
- retirez les sections COOP/COEP dédiées à la parallélisation principale ;
- documentez seulement que le worker utilise un WASM mono-thread dédié ;
- conservez les headers COOP/COEP seulement si une autre fonctionnalité en a réellement besoin.

---

## 12. Mesurer les performances

### 12.1. Ajouter un benchmark dédié

Dans `crates/optimizer/examples/`, ajoutez un benchmark qui prend un inventaire représentatif et exécute :

- 10 recherches consécutives ;
- plusieurs `top_n` ;
- plusieurs contraintes ;
- plusieurs clés de tri ;
- avec et sans exigences de set ;
- avec et sans contraintes statistiques.

Chaque mesure doit afficher :

```text
elapsed_ms
explored_count
pruned_count
build_count
runes_per_slot
```

### 12.2. Utiliser une même famille de données

Testez au moins :

- inventaire complet, sans contrainte ;
- 1000 runes, contraintes minimales ;
- set 4 pièces ;
- set 4 pièces + set 2 pièces ;
- plusieurs sets autorisés ;
- plusieurs runes verrouillées ;
- case où aucune solution n’est possible.

Ces cas sont très différents : une optimisation efficace sur un inventaire complet peut être inutile sur une recherche fortement restreinte.

### 12.3. Mesurer dans un navigateur

Ajoutez des compteurs dans la réponse du worker :

- temps de parsing JSON ;
- temps de préparation des structures ;
- temps de recherche ;
- temps de conversion des builds ;
- temps de sérialisation JSON ;
- temps de transfert jusqu’à l’UI ;
- temps de rendu dans Leptos.

Dans la console :

```text
[worker] parse=3 ms prep=12 ms search=420 ms serialize=8 ms
```

### 12.4. Comparer les résultats

Pour chaque modification, vérifiez :

- les mêmes identifiants de runes ;
- les mêmes scores ;
- les mêmes statistiques ;
- les mêmes sets ;
- le même classement ;
- les mêmes cas impossibles.

Si les scores différent sans raison démontrée, le moteur est devenu incorrect.

---

## 13. Tests à ajouter

### 13.1. Tests du moteur

Couvrez :

- aucune contrainte ;
- set 4 pièces ;
- set 2 pièces ;
- plusieurs sets requis ;
- runes verrouillées ;
- contraintes statistiques ;
- top N supérieur aux résultats disponibles ;
- aucun candidat dans un slot ;
- rune liste vide ;
- IDs de rune dupliqués ;
- set impossible ;
- égalité exacte de score ;
- déterminisme sur un inventaire mélangé.

### 13.2. Tests du DTO

Vérifiez :

- conversion `RuneDto → Rune` ;
- conversion `Rune → RuneDto` ;
- conversion `Build → BuildDto` ;
- conversion des enums ;
- sérialisation/désérialisation avec `serde` ;
- réponse `error` pour JSON invalide ;
- incohérence de `request_id` ;
- version inconnue.

### 13.3. Tests du worker JavaScript

Simulez :

- message envoyé avant que WASM soit prêt ;
- message `ready` reçu ;
- calcul réussi ;
- JSON invalide ;
- erreur WASM ;
- deux requêtes consécutives ;
- réponse obsolète ;
- redémarrage du worker.

### 13.4. Tests d’intégration navigateur

Vérifiez que :

- `ready` apparaît une seule fois ;
- le bouton reste désactivé pendant le calcul ;
- l’UI reste réactive ;
- l’annulation fonctionne ;
- les anciens résultats ne remplacent pas un nouveau calcul ;
- une erreur ne laisse pas `running` à `true` ;
- le détail affiche les six runes ;
- les sets actifs sont corrects ;
- le rendu reste fluide jusqu’à Top 500.

---

## 14. Optimisations secondaires

Après les mesures précédentes, envisagez :

### 14.1. Compacité des DTO

Remplacez les vecteurs détaillés uniquement si le JSON devient significatif :

- utiliser des tableaux typés côté JS ;
- transférer les runes à partir de structures compactes ;
- utiliser une sérialisation JSON plus légère ;
- partager une représentation entre plusieurs calculs.

Ne passez pas directement à une représentation binaire : il faut d’abord mesurer que JSON constitue réellement le goulot.

### 14.2. Cache des paramètres de recherche

Cachez les recherches identiques pendant une courte période :

```text
hash(base + runes + locked + constraints + sort + top_n)
```

Si l’utilisateur relance les mêmes paramètres, retournez directement le résultat précédent.

Attention à vérifier que le cache est invalidé après :

- import d’un nouvel export ;
- changement des runes verrouillées ;
- modification des contraintes ;
- changement de l’identifiant du monstre ;
- changement de skill ou multiplicateur.

### 14.3. Précharger le WASM du worker

Préchargez le worker dès que l’utilisateur arrive dans l’application :

```javascript
new Worker("/optimizer-worker/optimizer-worker.js", { type: "module" })
```

Cela évite un délai initial au premier clic sur « Calculer ».

### 14.4. Limiter les recalculs Leptos

Lorsqu’un champ de formulaire change, ne déclenchez pas automatiquement l’optimiseur. Les recalculs doivent attendre explicitement le bouton « Calculer ».

Mettez à jour les signaux uniquement lorsque les valeurs sont effectivement modifiées.

### 14.5. Utiliser plusieurs workers JavaScript plus tard

Si un seul worker reste trop lent, la prochaine étape sera :

- décomposer les runes en tâches indépendantes ;
- lancer plusieurs workers WASM séparés ;
- envoyer des sous-arbres ou des intervalles de slots ;
- fusionner les top-N côté UI ;
- conserver les tableaux de résultats dans des structures sans Closures Leptos.

Cette parallélisation doit attendre que le moteur mono-thread soit maîtrisé : elle ne compense pas les allocations, les branches inutiles ni les DTO coûteux.

---

## 15. Ordre d’exécution recommandé

1. Corriger le protocole `ready/result/error`.
2. Corriger la remise à `running=false`.
3. Ajouter les détails complets des runes.
4. Ajouter le vrai compteur de feuilles.
5. Supprimer le fallback synchrone dans le thread principal.
6. Retirer l’ancien chemin Rayon de l’application.
7. Supprimer les clones de candidats dans la DFS.
8. Supprimer les sauvegardes temporaires inutiles.
9. Factoriser les vérifications de faisabilité.
10. Ajouter l’élagage des contraintes.
11. Améliorer le tri des candidats.
12. Ajouter le cache des recherches identiques.
13. Nettoyer `build.sh` et `BUILD.md`.
14. Ajouter les benchmarks avant/après.
15. Ajouter les tests de protocole et d’intégration.
16. N’introduire le multiworker que si les mesures restent défavorables.

À la fin de cette première phase, vous devriez avoir un moteur mono-thread plus rapide et surtout un chemin d’exécution simple : Leptos reste côté interface, le worker possède uniquement le moteur WASM, et chaque calcul possède un identifiant, un état explicite et une réponse complète.