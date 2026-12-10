# Build & serveur de développement — SW Optimizer

Ce guide explique comment compiler l'application (Rust → WebAssembly) et comment
la servir localement avec le serveur Python [`serve.py`](serve.py).

## 1. Prérequis

| Outil | Rôle | Vérification |
|---|---|---|
| [`rustc`](rust-toolchain.toml) / cargo (channel `stable`, pinné par [`rust-toolchain.toml`](rust-toolchain.toml)) | compilation du workspace | `rustc --version` |
| cible `wasm32-unknown-unknown` | cible WebAssembly du navigateur | `rustup target list --installed` (ou installée par [`trunk`](Trunk.toml) au premier build) |
| [`trunk`](Trunk.toml) 0.21+ | build de l'UI Leptos → `dist/` | `trunk --version` |
| `wasm-opt` (binaire `wasm-opt`, optionnel) | optimisation `-O3` du `.wasm` par [`build.sh`](build.sh) | `wasm-opt --version` |
| Python 3.10+ | serveur statique de dev | `python3 --version` |

Aucune base de données ni backend : tout est compilé côté client.

## 2. Structure du build

- Point d'entrée HTML : [`crates/app/index.html`](crates/app/index.html), configuré dans [`Trunk.toml`](Trunk.toml) (`target = "crates/app/index.html"`, `dist = "dist"`).
- [`trunk`](Trunk.toml) compile [`crates/app/src/main.rs`](crates/app/src/main.rs) (crate [`app`](crates/app/Cargo.toml)) en `wasm32-unknown-unknown` et produit `dist/`.
- Les flags WASM par défaut dans [`.cargo/config.toml`](.cargo/config.toml) : `+bulk-memory,+mutable-globals` **sans** `+atomics` (sinon `js-sys` crashe avec « not a shared typed array » hors COOP/COEP). C'est [`build.sh`](build.sh) (release multi-thread) qui ajoute `+atomics` via `RUSTFLAGS`.
- [`build.sh`](build.sh) enchaîne : `trunk build --release` (avec ou sans `+atomics` selon l'option) puis `wasm-opt -O3` sur chaque `dist/*.wasm`.

## 3. Compiler l'application

Depuis le dossier [`sw-optimizer`](sw-optimizer) :

```bash
cd sw-optimizer

# Build release complet (recommandé) : trunk --release + wasm-opt -O3 → dist/
./build.sh

# Build rapide de dev (sans optimisation) : dist/ non minifié
./build.sh --dev

# Équivalents manuels :
trunk build            # dev
trunk build --release  # release
```

Options de [`build.sh`](build.sh) :

- *(défaut, release)* : build **avec** `+atomics` (`RUSTFLAGS="-C target-feature=+atomics,+bulk-memory,+mutable-globals"`) → WASM multi-thread (`wasm-bindgen-rayon`) ; à servir **impérativement** avec [`serve.py`](serve.py) (COOP/COEP, `crossOriginIsolated=true`) ;
- `--no-threads` : build release **sans** `+atomics` → mono-thread, fonctionne sur n'importe quel serveur statique ;
- `--dev` : `trunk build` (profil dev, sans `+atomics`).

> ⚠️ Ne servez jamais un build `+atomics` sans COOP/COEP : `js-sys` y crash avec `TypeError: [object Int32Array] is not a shared typed array`.

Le résultat est dans [`dist/`](sw-optimizer/dist) (`index.html` + `app_bg.wasm` + JS généré). Sans `wasm-opt` installé, [`build.sh`](build.sh) ignore simplement l'optimisation avec un avertissement.

Vérifications utiles :

```bash
cargo check -p app --target wasm32-unknown-unknown   # compile la UI pour WASM
cargo test --workspace --exclude app                 # tests natifs du moteur
```

## 4. Lancer le serveur Python

Le serveur [`serve.py`](serve.py) sert le dossier [`dist/`](sw-optimizer/dist) **avec les
headers obligatoires pour le WASM multi-thread** :

- `Cross-Origin-Opener-Policy: same-origin`
- `Cross-Origin-Embedder-Policy: require-corp`
- `Cross-Origin-Resource-Policy: same-origin`

Ces headers rendent la page `crossOriginIsolated` et rendent `SharedArrayBuffer`
disponible (nécessaire à l'étape 5, `wasm-bindgen-rayon`). Ils sont inoffensifs
pour le build mono-thread actuel.

### 4.1 Commandes de base

```bash
cd sw-optimizer

# Sert dist/ sur http://127.0.0.1:8080 (build préalable requis)
python3 serve.py

# Build release puis sert dans la foulée
python3 serve.py --build
```

Puis ouvrir **http://127.0.0.1:8080** dans le navigateur.

### 4.2 Options et variables d'environnement

| Option / variable | Effet | Défaut |
|---|---|---|
| [`--build`](serve.py:50) | exécute `trunk build --release` avant de servir | off |
| [`--port N`](serve.py:52) | port d'écoute | `8080` (ou `$PORT`) |
| [`--host H`](serve.py:54) | interface d'écoute | `127.0.0.1` (ou `$HOST`) |
| `PORT=9000 python3 serve.py` | idem via variable d'environnement | `8080` |
| `HOST=0.0.0.0 python3 serve.py` | écoute sur toutes les interfaces (LAN) | `127.0.0.1` |

Exemples :

```bash
python3 serve.py --port 9000                 # http://127.0.0.1:9000
PORT=9000 python3 serve.py                   # idem
python3 serve.py --host 0.0.0.0 --port 8080  # accessible depuis le réseau local
```

### 4.3 Vérifier que les headers sont bien servis

Dans un autre terminal :

```bash
curl -sI http://127.0.0.1:8080/ | grep -i cross-origin
```

Résultat attendu :

```
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
Cross-Origin-Resource-Policy: same-origin
```

Dans la console du navigateur (F12), `crossOriginIsolated === true` confirme que
les headers sont pris en compte.

### 4.4 Si `dist/` n'existe pas

[`serve.py`](serve.py:62) refuse de démarrer et affiche :

```
[serve] .../dist does not exist — run `trunk build` (or --build) first.
```

Solution : lancer `./build.sh` ou `python3 serve.py --build`.

## 5. Données SWARFARM : bestiaire et images de monstres (hors-ligne)

L'application n'a **aucune dépendance runtime** à swarfarm.com :

- [`crates/data/bestiary.json`](crates/data/bestiary.json) est embarqué en
  compile-time via `include_str!` (3142 monstres, 5418 skills, 260 leader skills) ;
- les **icônes de monstres** sont téléchargées **une fois pour toutes** en local
  dans [`public/monsters/`](public/monsters/), copiées dans
  `dist/monsters/` par Trunk au build, et servies en statique à l'URL
  `/monsters/<image_filename>`.

### 5.1 Mettre à jour le bestiaire depuis l'API SWARFARM

```bash
python3 scripts/update_bestiary.py            # réécrit crates/data/bestiary.json
python3 scripts/update_bestiary.py --dry-run  # interroge l'API sans écrire
```

Ce script interroge l'API paginée `https://swarfarm.com/api/v2/`
(`monsters`, `skills`, `leader-skills`) et reconstruit entièrement
`bestiary.json` (JSON compact), incluant le champ `image_filename` de chaque
monstre.

### 5.2 Télécharger les images en local

```bash
python3 scripts/download_monster_images.py            # télécharge dans public/monsters/
python3 scripts/download_monster_images.py --dry-run  # liste sans télécharger
python3 scripts/download_monster_images.py --force    # retélécharge tout
```

Les images déjà présentes ne sont pas retéléchargées (sauf `--force`).
Téléchargements parallèles (8 par défaut, `--concurrency N`). Les images sont
git-ignorées (voir [`.gitignore`](.gitignore)) car volumineuses et régénérables.

### 5.3 Workflow complet après une mise à jour SWARFARM

```bash
python3 scripts/update_bestiary.py            # 1. bestiary.json à jour
python3 scripts/download_monster_images.py    # 2. nouvelles images en local
./build.sh                                    # 3. rebuild → dist/monsters/ copié
python3 serve.py                              # 4. servir
```

## 6. Récapitulatif — workflow quotidien

```bash
cd sw-optimizer
./build.sh                 # 1. compiler (trunk --release + wasm-opt) → dist/
python3 serve.py           # 2. servir http://127.0.0.1:8080 avec COOP/COEP
# ouvrir http://127.0.0.1:8080 dans le navigateur
```

Variante « tout en une commande » :

```bash
python3 serve.py --build   # build release + serveur
```

Alternative sans headers (dev rapide, mono-thread uniquement) : `trunk serve`
(voir section `[serve]` de [`Trunk.toml`](Trunk.toml)) — **ne pas** l'utiliser pour
tester le multi-thread WASM, car il n'envoie pas les headers COOP/COEP.

## 7. Dépannage

| Symptôme | Cause | Solution |
|---|---|---|
| `trunk: command not found` | trunk non installé | `cargo install trunk` |
| `can't find crate for 'core'` / cible manquante | `wasm32-unknown-unknown` absent | `rustup target add wasm32-unknown-unknown` |
| `wasm-opt not available` | binaire absent | installer Binaryen, ou ignorer (le build fonctionne sans) |
| `dist does not exist` | aucun build effectué | `./build.sh` ou `python3 serve.py --build` |
| `Address already in use` | port 8080 occupé | `python3 serve.py --port 9000` (le serveur active `allow_reuse_address`) |
| page blanche + `SharedArrayBuffer is not defined` | page servie sans COOP/COEP | utiliser impérativement [`serve.py`](serve.py), pas `trunk serve` ni un autre serveur statique pour le build `--threads` |
| `TypeError: [object Int32Array] is not a shared typed array` | `spawn_local`/`JsFuture` appelé dans un build `+atomics` hors COOP/COEP (js-sys route alors via `Atomics.waitAsync`) | notre code n'utilise jamais `spawn_local` : calcul via `queueMicrotask`, pool rayon via `Promise::then`. Si le crash persiste : build `+atomics` servi SANS COOP/COEP → rebuild avec `./build.sh --no-threads` (ou `--dev`), ou servir le build multi-thread (`./build.sh`) avec [`serve.py`](serve.py) |
| `crossOriginIsolated === false` | headers absents | vérifier avec `curl -sI ... \| grep -i cross-origin` ; recharger la page (Ctrl+F5). L'app retombe automatiquement en mono-thread (calcul toujours en arrière-plan, UI non bloquée) |
| calcul bloquant / lent | un seul cœur utilisé | s'assurer que la page est servie avec [`serve.py`](serve.py) (COOP/COEP) pour activer le pool `wasm-bindgen-rayon` ; sinon fallback mono-thread |

## 8. Parallélisme (étape 5)

- Moteur : [`crates/optimizer/src/parallel.rs`](crates/optimizer/src/parallel.rs)
  découpe l'espace de recherche sur les 2 premiers slots (2 × 4), exécute
  chaque tronçon en `rayon::par_iter` et fusionne les top-N partiels.
- UI : [`crates/app/src/worker.rs`](crates/app/src/worker.rs) initialise le
  pool `wasm-bindgen-rayon` (`navigator.hardwareConcurrency` threads sur
  `SharedArrayBuffer`) **uniquement** si le binaire a `+atomics` (build
  `./build.sh`) **et** `crossOriginIsolated === true` **et** qu'un vrai
  `SharedArrayBuffer` est allouable, puis lance le calcul via
  **`queueMicrotask`** (jamais `spawn_local`, qui crasherait via
  `Atomics.waitAsync` hors COOP/COEP) → **l'UI n'est jamais bloquée**.
- Fallback : build sans `+atomics` (`./build.sh --no-threads`, `trunk serve`)
  ou page sans COOP/COEP → calcul mono-thread en tâche de fond, aucun crash.
- `+atomics` n'est PAS dans `.cargo/config.toml` (sinon `js-sys` crashe hors
  COOP/COEP) : il est injecté par `./build.sh` via `RUSTFLAGS`, et
  `wasm-bindgen-rayon` n'est compilé que sous
  `cfg(all(target_arch = "wasm32", target_feature = "atomics"))`.
- Benchmark natif :
  `cargo run --release --example bench_parallel --features threads 25`
  (mesuré : ~6,9× plus rapide en parallèle sur 14 threads).
