# SW Optimizer

Optimiseur de runes **Summoners War** — 100 % client-side, 100 % Rust → WebAssembly.
Voir le document de cadrage à la racine du dépôt pour le plan complet.

## Étape 1 — socle et outillage (livrée)

- Workspace Cargo avec 5 crates : [`model`](crates/model), [`data`](crates/data),
  [`mechanics`](crates/mechanics), [`optimizer`](crates/optimizer) (moteur pur Rust,
  aucune dépendance `web-sys`) et [`app`](crates/app) (UI Leptos WASM).
- Build WASM : `.cargo/config.toml` active `+atomics,+bulk-memory,+mutable-globals`
  pour `wasm32-unknown-unknown` ; profil release `opt-level = 3` sur le moteur.
- Build UI : [`trunk`](Trunk.toml) → `dist/`, puis `wasm-opt -O3` via [`build.sh`](build.sh).
- Serveur de dev avec les headers requis pour le multi-thread WASM :
  [`serve.py`](serve.py) envoie `Cross-Origin-Opener-Policy: same-origin` et
  `Cross-Origin-Embedder-Policy: require-corp` (vérifié avec `curl -I`).
- CI minimale : [`.github/workflows/ci.yml`](.github/workflows/ci.yml)
  (`cargo test` natif, `trunk build --release`, `wasm-opt`, check du moteur sans cible WASM).

## Lancer en local

Voir le guide détaillé **[BUILD.md](BUILD.md)** (prérequis, options de
[`build.sh`](build.sh), options de [`serve.py`](serve.py), dépannage).

```bash
cd sw-optimizer
./build.sh                 # trunk build --release + wasm-opt -O3 → dist/
python3 serve.py           # http://127.0.0.1:8080 avec COOP/COEP
```

Ouvrir http://127.0.0.1:8080 : la page affiche `crossOriginIsolated = true`,
preuve que les headers sont servis et que `SharedArrayBuffer` sera disponible
à l'étape 5 (parallélisme `wasm-bindgen-rayon`).

En dev rapide sans headers : `trunk serve` (mono-thread, fallback prévu).

## Images de monstres en local (hors-ligne)

Les icônes SWARFARM ne sont plus chargées depuis swarfarm.com à l'exécution :

- [`scripts/update_bestiary.py`](scripts/update_bestiary.py) reconstruit
  [`crates/data/bestiary.json`](crates/data/bestiary.json) depuis l'API
  `https://swarfarm.com/api/v2/` (monstres, skills, leader skills, champ
  `image_filename`) ;
- [`scripts/download_monster_images.py`](scripts/download_monster_images.py)
  télécharge chaque image dans [`public/monsters/`](public/monsters/), copié
  dans `dist/monsters/` par Trunk au build ;
- l'URL servie est désormais locale : [`/monsters/<image_filename>`](crates/data/src/lib.rs:299)
  (constante [`MONSTER_ICON_BASE`](crates/data/src/lib.rs:299) dans
  [`crates/data/src/lib.rs`](crates/data/src/lib.rs)), plus besoin du proxy
  `/swarfarm-img/` de [`serve.py`](serve.py).

```bash
python3 scripts/update_bestiary.py            # met à jour bestiary.json
python3 scripts/download_monster_images.py    # télécharge les images en local
./build.sh && python3 serve.py                # rebuild + serveur
```

## Étape 2 — données (model + data) (livrée)

- [`model`](crates/model) : structs serde fidèles au JSON SWEX (`SwxRune`,
  `SwxArtifact`, `SwxUnit`, `SwxExport`) + représentation compacte
  (`Rune`, `Artifact`, `Monster`, `PlayerBox`) avec énumérations typées
  (`RuneSet`, `StatType`, `Element`). Les effets SWEX en tableaux JSON
  (`[type, value]`, `[type, value, innate, grind]`, artefacts avec valeurs
  flottantes) sont acceptés tels quels.
- Parsing testé sur le vrai export [`Coucoudb_sw (2).json`](../Coucoudb_sw%20(2).json)
  (à la racine du dépôt) : 489 monstres, 1947 runes (853 équipées / 1094
  libres), 1192 artefacts — parsing en ~70 ms en debug natif.
- [`data`](crates/data) : bestiaire SWFarm embarqué
  ([`bestiary.json`](crates/data/bestiary.json), 3142 monstres, 5418 skills,
  260 leader skills, généré depuis l'API publique
  `https://swarfarm.com/api/v2/`), chargé en compile-time via `include_str!`,
  lookup O(1) par `unit_master_id`. Test : les 320 `unit_master_id` de
  l'export réel résolvent tous vers une entrée du bestiaire, skills compris.
- Outil CLI : `cargo run -p model --example parse_swex -- "../Coucoudb_sw (2).json"`
  affiche les compteurs de la box.

## Étape 3 — UI d'import et de consultation (livrée)

Application Leptos CSR (100 % client-side, aucune donnée envoyée) :

- **Import** ([`crates/app/src/import.rs`](sw-optimizer/crates/app/src/import.rs)) :
  `<input type=file>` **et** drag & drop de fichier `.json`, lecture via
  `FileReader`, parsing par [`model::PlayerBox::from_swx_json()`](sw-optimizer/crates/model/src/lib.rs)
  ; les erreurs de parsing sont affichées dans la fenêtre.
- **État global** ([`crates/app/src/state.rs`](sw-optimizer/crates/app/src/state.rs)) :
  `AppState` (RwSignal) = box importée + écran courant + erreur d'import.
- **Menu de navigation** : Importer / Profil / Box / Runes / Artefacts / Reliques.
- **Écrans** ([`crates/app/src/screens.rs`](sw-optimizer/crates/app/src/screens.rs)) :
  - *Profil* : `wizard_info` (nom, ID, niveau, mana, cristaux, énergie, dernière
    connexion, date d'export) + compteurs de la box ;
  - *Box* : cartes monstres avec nom du bestiaire, élément coloré, étoiles/niveau,
    stats in-game (PV/ATQ/DÉF/VIT/TC/DC/RÉS/PRÉ), filtres élément/étoiles ;
  - *Runes* : tableau filtrable par slot/set/« libres uniquement », principale,
    sous-stats, propriétaire et efficacités. L'efficacité utilise la variante
    (principale = 1, maxima 6★, stats fixes ÷2) ; les variantes sans/max de meules
    repartent de cette base ;
  - *Artefacts* : type (arme/armure), élément, niveau, principale, sous-effets ;
  - *Reliques* : extraites de `unit_list[].relics[]` (nouveau [`SwxRelic`](sw-optimizer/crates/model/src/lib.rs)).
- Build : `./build.sh` (trunk + wasm-opt) → `dist/`, servi par `python3 serve.py`.

### Correctifs console navigateur

- **Warning réactif** (`RwSignal<Option<PlayerBox>>` lu hors contexte de
  tracking, [`main.rs:29`](sw-optimizer/crates/app/src/main.rs:29)) : la barre de
  navigation lit désormais `box_` dans une closure `move ||`, les boutons
  s'activent réactivement dès l'import.
- **Crash `TypeError: [object Int32Array] is not a shared typed array`** :
  ce crash apparaissait quand le binaire WASM était compilé avec `+atomics`
  (nécessaire à `wasm-bindgen-rayon`, étape 5) mais servi **sans** les headers
  COOP/COEP : `js-sys` choisissait alors son exécuteur multi-thread
  (`Atomics.waitAsync` sur SharedArrayBuffer), indisponible hors isolation.
  Corrigé en ne mettant **plus** `+atomics` dans `.cargo/config.toml` :
  - build par défaut (`trunk build`, `trunk serve`, `./build.sh --dev`) :
    **sans** `+atomics` → exécuteur mono-thread de `js-sys`, l'app fonctionne
    sur **n'importe quel** serveur statique (vérifié : 0 `waitAsync` dans le JS) ;
  - `./build.sh` (release multi-thread, défaut) : ajoute explicitement
    `RUSTFLAGS="-C target-feature=+atomics,+bulk-memory,+mutable-globals"` et
    `wasm-bindgen-rayon` n'est compilé que dans ce cas
    (`cfg(all(target_arch="wasm32", target_feature="atomics"))`) → à servir
    **impérativement** avec `serve.py` (COOP/COEP, `crossOriginIsolated=true`).
    Vérifié : 4 `waitAsync` dans le JS du build multi-thread.
  - En outre, [`worker.rs`](crates/app/src/worker.rs) vérifie à runtime
    `crossOriginIsolated` **et** qu'un vrai `SharedArrayBuffer` peut être alloué
    avant d'appeler `init_thread_pool` : sinon fallback mono-thread, jamais de crash.
  - **Point clé** : notre code n'utilise **jamais** `wasm_bindgen_futures::spawn_local`
    ni `JsFuture` (en build `+atomics`, js-sys y route via `Atomics.waitAsync` sur la
    mémoire wasm → crash hors COOP/COEP). Le calcul est lancé via
    **`queueMicrotask`** (microtâche JS pure, aucun SharedArrayBuffer) et le pool
    rayon est piloté via **`Promise::then`** avec des callbacks JS classiques :
    zéro appel à `waitAsync` dans notre code, dans tous les builds.

## Étape 4 — moteur mono-thread (livrée)

- [`optimizer`](crates/optimizer) : pré-filtrage par slot, index `by_slot`,
  énumération DFS (ordre 2,4,6,1,3,5) avec élagage, tas top-N borné
  ([`engine.rs`](crates/optimizer/src/engine.rs)), contraintes de sets
  (SET1/SET2/SET3 avec quotas de pièces), stats minimales, runes lockées.
- 9 tests unitaires natifs passent (`cargo test -p optimizer`).

## Étape 5 — parallélisme (livrée)

Le calcul ne bloque plus l'UI et profite de tous les cœurs du CPU :

- **Moteur parallèle natif** ([`parallel.rs`](crates/optimizer/src/parallel.rs),
  feature `threads`) : l'espace de recherche est découpé sur les deux
  premiers slots explorés (slot 2 × slot 4), chaque tronçon tourne en
  `rayon::par_iter`, et les tas top-N partiels sont fusionnés avec la même
  logique de tas borné que le mono-thread (résultat identique, déterministe).
  - `optimizer::optimize_parallel()` exposé ; `optimize()` mono-thread conservé.
  - 2 tests de parité parallèle/mono passent (`cargo test -p optimizer --features threads`).
  - **Benchmark natif** ([`examples/bench_parallel.rs`](crates/optimizer/examples/bench_parallel.rs)) :
    `cargo run --release --example bench_parallel --features threads 25`
    → **6,9× plus rapide** en parallèle (14 threads) sur une box synthétique
    de 150 runes, même meilleur score.
- **Pool WASM multi-thread** ([`worker.rs`](crates/app/src/worker.rs)) :
  `wasm-bindgen-rayon::init_thread_pool(navigator.hardwareConcurrency)` au
  démarrage, **uniquement** si le binaire a été compilé avec `+atomics`
  (`./build.sh`) **et** `crossOriginIsolated === true` **et** qu'un vrai
  `SharedArrayBuffer` est allouable (headers COOP/COEP de
  [`serve.py`](serve.py)) → `rayon` tourne réellement sur plusieurs web workers.
- **UI non bloquée** : le calcul est lancé via
  [`run_optimization()`](crates/app/src/worker.rs) qui fait
  **`queueMicrotask`** (jamais `spawn_local`, qui crasherait en `+atomics` hors
  COOP/COEP via `Atomics.waitAsync`) + `optimize_parallel` (ou `optimize`
  en fallback) ; l'écran affiche un spinner « Calcul parallèle (N threads) en
  arrière-plan — l'interface reste réactive » et le temps du dernier calcul.
- **Fallback mono-thread** : si le binaire n'a pas `+atomics`, ou si COOP/COEP
  sont absents (`crossOriginIsolated === false`), le pool n'est pas initialisé
  et le calcul retombe sur `optimize()` mono-thread, toujours en `spawn_local`
  (UI non bloquée, aucun crash `waitAsync`).
- **Build** : `.cargo/config.toml` **n'active plus** `+atomics` par défaut
  (sinon `js-sys` crashe hors COOP/COEP) ; c'est [`build.sh`](build.sh) (release,
  défaut) qui ajoute `RUSTFLAGS="-C target-feature=+atomics,..."` pour le
  binaire multi-thread à servir avec `serve.py`. `./build.sh --no-threads` et
  `./build.sh --dev` produisent des builds mono-thread sûrs partout.
  `wasm-bindgen-rayon` n'est compilé que quand `+atomics` est actif
  (`cfg(target_feature = "atomics")`).

```bash
# tester le parallélisme natif
cargo test -p optimizer --features threads
cargo run --release --example bench_parallel --features threads 25

# build WASM multi-thread + serveur COOP/COEP
./build.sh && python3 serve.py     # http://127.0.0.1:8080
```

## Vérifications

```bash
cargo test --workspace --exclude app                       # tests natifs du moteur
cargo test -p optimizer --features threads                 # tests parallèles (parité mono/par)
cargo check -p model -p data -p mechanics -p optimizer      # moteur sans web-sys
cargo check -p optimizer                                   # moteur compile SANS la cible WASM
cargo check -p app --target wasm32-unknown-unknown          # UI WASM (+atomics)
./build.sh                                                  # build + wasm-opt
```
