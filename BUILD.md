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
- Le build par défaut utilise des cibles WASM mono-thread (`+bulk-memory,+mutable-globals`), sans `+atomics`.
- [`build.sh`](build.sh) compile l’application et le crate `optimizer-worker`, génère les bindings Web Worker, puis applique `wasm-opt -O3` aux binaires WASM de l’application (si `wasm-opt` est installé).

## 3. Compiler l'application

Depuis le dossier [`sw-optimizer`](sw-optimizer) :

```bash
cd sw-optimizer

# Build release complet (recommandé) : app + worker mono-thread + wasm-opt -O3
./build.sh

# Build de développement de l’UI
./build.sh --dev

# Équivalents manuels :
trunk build            # dev
trunk build --release  # release
```

Le build release par défaut est mono-thread. `--dev` construit l’UI en profil
développement. Le calcul du moteur s’exécute dans un Web Worker dédié, dont le
WASM est généré sous `dist/optimizer-worker/pkg/`.

Le résultat est dans [`dist/`](sw-optimizer/dist) (`index.html` + `app_bg.wasm` + JS généré). Sans `wasm-opt` installé, [`build.sh`](build.sh) ignore simplement l'optimisation avec un avertissement.

Vérifications utiles :

```bash
cargo check -p app --target wasm32-unknown-unknown   # compile la UI pour WASM
cargo test --workspace --exclude app                 # tests natifs du moteur
```

## 4. Lancer le serveur Python

Le serveur [`serve.py`](serve.py) sert le dossier [`dist/`](sw-optimizer/dist) et
ajoute des en-têtes COOP/COEP :

- `Cross-Origin-Opener-Policy: same-origin`
- `Cross-Origin-Embedder-Policy: require-corp`
- `Cross-Origin-Resource-Policy: same-origin`

Ces en-têtes ne sont pas requis par l’application ni par son moteur
d’optimisation mono-thread. Le build peut être servi par tout serveur statique.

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

### 4.3 Vérifier les headers optionnels

Dans un autre terminal :

```bash
curl -sI http://127.0.0.1:8080/ | grep -i cross-origin
```

Le serveur de développement les ajoute, mais ils ne sont pas nécessaires au
worker ou à `SharedArrayBuffer` :

```
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
Cross-Origin-Resource-Policy: same-origin
```

La console peut afficher `crossOriginIsolated === false` sans affecter le
calcul de l’optimiseur.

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
./build.sh                 # 1. compiler l’UI et le worker → dist/
python3 serve.py           # 2. servir http://127.0.0.1:8080
# ouvrir http://127.0.0.1:8080 dans le navigateur
```

Variante « tout en une commande » :

```bash
python3 serve.py --build   # build release + serveur
```

Alternative pour le développement rapide de l’UI : `trunk serve` (voir la
section `[serve]` de [`Trunk.toml`](Trunk.toml)).

## 7. Dépannage

| Symptôme | Cause | Solution |
|---|---|---|
| `trunk: command not found` | trunk non installé | `cargo install trunk` |
| `can't find crate for 'core'` / cible manquante | `wasm32-unknown-unknown` absent | `rustup target add wasm32-unknown-unknown` |
| `wasm-opt not available` | binaire absent | installer Binaryen, ou ignorer (le build fonctionne sans) |
| `dist does not exist` | aucun build effectué | `./build.sh` ou `python3 serve.py --build` |
| `Address already in use` | port 8080 occupé | `python3 serve.py --port 9000` (le serveur active `allow_reuse_address`) |
| `dist/optimizer-worker/optimizer-worker.js` introuvable | le worker n’a pas été généré/copied | lancer `./build.sh` depuis la racine du dépôt |
| calcul lent | le worker effectue un calcul mono-thread | vérifier que le worker WASM est présent et que le navigateur ne bloque pas son chargement |

## 8. Architecture du moteur d’optimisation

L’application délègue le calcul à un Web Worker dédié (`worker/optimizer-worker.js`).
Le worker charge son propre module WASM mono-thread depuis
`dist/optimizer-worker/pkg/`. L’interface principale reste réactive pendant la
recherche.

Le moteur ne dépend ni de `wasm-bindgen-rayon`, ni de `SharedArrayBuffer`, ni
des en-têtes COOP/COEP. Les résultats récents sont réutilisés côté UI lorsque
l’empreinte des paramètres est identique; un nouvel import SWEX ou une
modification de la team/des runes verrouillées invalide ce cache.
