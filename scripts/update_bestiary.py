#!/usr/bin/env python3
"""Met à jour `bestiary.json` depuis l'API publique SWARFARM (v2).

Ce script interroge l'API `https://swarfarm.com/api/v2/` (découverte des
ressources via `GET /api/v2/`) pour reconstruire entièrement
`crates/data/bestiary.json` :

  - `monsters`  : stats de base, élément, archétype, étoiles, skills,
                  leader skill et `image_filename` (icône du monstre) ;
  - `skills`    : nom, slot, passif, cooltime, niveau max, multiplicateur
                  (`multiplier` lisible + `multiplier_raw` machine) et
                  `scales_with` ;
  - `leader_skills` : table des leader skills.

Le fichier est réécrit en JSON compact (une ligne) pour rester embarquable
via `include_str!` dans le crate `data`.

Après exécution, lancer `scripts/download_monster_images.py` pour récupérer
les images localement.

Usage :
    python3 scripts/update_bestiary.py [--dry-run] [--output PATH]

Options :
    --dry-run   Interroge l'API et affiche les compteurs sans réécrire le fichier.
    --output    Chemin de sortie (défaut: crates/data/bestiary.json).
"""

import argparse
import json
import math
import os
import sys
import urllib.request

API_ROOT = "https://swarfarm.com/api/v2/"
PAGE_SIZE = 100
USER_AGENT = "sw-optimizer-bestiary-updater/1.0"

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OUTPUT = os.path.join(SCRIPT_DIR, "..", "crates", "data", "bestiary.json")


def api_discover() -> dict[str, str]:
    """Interroge `GET /api/v2/` et retourne le mapping ressource -> URL."""
    url = API_ROOT
    try:
        req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(req, timeout=60) as resp:
            data = json.loads(resp.read().decode("utf-8"))
    except Exception as e:
        print(f"[err] découverte API ({url}): {e}", file=sys.stderr)
        sys.exit(1)
    if not isinstance(data, dict):
        print("[err] réponse API racine inattendue (pas un objet JSON)", file=sys.stderr)
        sys.exit(1)
    return {k: v for k, v in data.items() if isinstance(v, str)}


def api_get_all(url: str) -> list[dict]:
    """Récupère tous les résultats d'un endpoint paginé de l'API SWARFARM v2.

    Utilise le champ `count` de la première réponse pour calculer le nombre
    total de pages attendues, afin de s'arrêter proprement même si l'API
    renvoie un champ `next` non-null au-delà de la dernière page.
    """
    results: list[dict] = []
    page = 1
    expected_pages: int | None = None

    while True:
        sep = "&" if "?" in url else "?"
        paged_url = f"{url}{sep}limit={PAGE_SIZE}&page={page}"
        try:
            req = urllib.request.Request(paged_url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=60) as resp:
                data = json.loads(resp.read().decode("utf-8"))
        except Exception as e:
            print(f"[err] {paged_url}: {e}", file=sys.stderr)
            sys.exit(1)

        batch = data.get("results", [])
        if not batch:
            if isinstance(data, list):
                return data
            break

        # Calcul du nombre total de pages depuis le premier appel
        if expected_pages is None:
            total_count = data.get("count", 0)
            expected_pages = math.ceil(total_count / PAGE_SIZE) if total_count else None
            if expected_pages:
                print(f"[api] ~{expected_pages} pages attendues ({total_count} items)")

        results.extend(batch)
        print(f"[api] page {page}: {len(batch)} entrées (total {len(results)})")

        # Arrêt si on a atteint le nombre de pages théorique
        if expected_pages and page >= expected_pages:
            break

        # Arrêt si l'API indique qu'il n'y a pas de page suivante
        if not data.get("next"):
            break

        page += 1

    return results


def api_get_one(url: str, key: str, value) -> dict | None:
    """Récupère une entrée unique via `?key=value`."""
    sep = "&" if "?" in url else "?"
    full_url = f"{url}{sep}{key}={value}"
    try:
        req = urllib.request.Request(full_url, headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(req, timeout=30) as resp:
            data = json.loads(resp.read().decode("utf-8"))
    except Exception as e:
        print(f"[err] {full_url}: {e}", file=sys.stderr)
        return None
    results = data.get("results", [])
    return results[0] if results else None


ELEMENT_MAP = {"Water": 1, "Fire": 2, "Wind": 3, "Light": 4, "Dark": 5}
ARCHETYPE_MAP = {"Attack": 1, "Defense": 2, "HP": 3, "Support": 4, "Material": 5}


def build_monsters(raw_monsters: list[dict]) -> dict:
    """Transforme la liste API en dict keyed by com2us_id, au format bestiary.json."""
    monsters: dict[str, dict] = {}
    skipped = 0
    for m in raw_monsters:
        cid = m.get("com2us_id")
        if cid is None:
            skipped += 1
            continue
        element_raw = m.get("element", "")
        archetype_raw = m.get("archetype", "")
        entry = {
            "name": m.get("name", ""),
            "slug": m.get("bestiary_slug", ""),
            "element": ELEMENT_MAP.get(element_raw, 0),
            "archetype": ARCHETYPE_MAP.get(archetype_raw, 0),
            "base_stars": m.get("base_stars") or m.get("natural_stars") or 0,
            "base_hp": m.get("base_hp") or 0,
            "base_attack": m.get("base_attack") or 0,
            "base_defense": m.get("base_defense") or 0,
            "speed": m.get("speed") or 0,
            "crit_rate": m.get("crit_rate") or 0,
            "crit_damage": m.get("crit_damage") or 0,
            "resistance": m.get("resistance") or 0,
            "accuracy": m.get("accuracy") or 0,
            "max_lvl_hp": m.get("max_lvl_hp") or 0,
            "max_lvl_attack": m.get("max_lvl_attack") or 0,
            "max_lvl_defense": m.get("max_lvl_defense") or 0,
            "skills": m.get("skills", []) or [],
            "leader_skill": m.get("leader_skill"),
        }
        fn = m.get("image_filename")
        if fn:
            entry["image_filename"] = fn
        monsters[str(cid)] = entry
    if skipped:
        print(f"[warn] {skipped} monstres ignorés (sans com2us_id)")
    return monsters


def _effect_names(raw_effects) -> list[str]:
    """Extrait les noms des effets d'une compétence depuis la réponse API."""
    names: list[str] = []
    for eff in raw_effects or []:
        if not isinstance(eff, dict):
            continue
        effect_obj = eff.get("effect")
        if isinstance(effect_obj, dict) and effect_obj.get("name"):
            names.append(effect_obj["name"])
    return names


def build_skills(raw_skills: list[dict]) -> dict:
    """Transforme la liste API skills en dict keyed by l'id interne SWFarm.

    Les tableaux `skills` des monstres référencent cet id interne (et non le
    `com2us_id`), donc la clé doit être `id` pour que `Bestiary::skill()`
        puisse résoudre chaque compétence.

    Les champs `description`, `levelup` et `effects` sont remplis depuis
    l'endpoint de liste de l'API SWFarm (qui les retourne déjà).
    """
    skills: dict[str, dict] = {}
    for s in raw_skills:
        sid = s.get("id")
        if sid is None:
            continue
        entry = {
            "name": s.get("name", ""),
            "slot": s.get("slot", -1),
            "passive": bool(s.get("passive", False)),
            "cooltime": s.get("cooltime"),
            "max_level": s.get("max_level", 0),
            "multiplier": s.get("multiplier_formula") or None,
            "description": s.get("description", "") or "",
            "levelup": s.get("level_progress_description") or [],
            "effects": _effect_names(s.get("effects")),
        }
        raw = s.get("multiplier_formula_raw")
        if raw:
            entry["multiplier_raw"] = raw if isinstance(raw, str) else json.dumps(raw)
        if s.get("scales_with"):
            entry["scales_with"] = s["scales_with"]
        skills[str(sid)] = entry
    return skills


def build_leader_skills(raw_leaders: list[dict]) -> list[dict]:
    """Normalise la table des leader skills."""
    out = []
    for l in raw_leaders:
        out.append({
            "attribute": l.get("attribute", ""),
            "amount": l.get("amount", 0),
            "area": l.get("area", ""),
            "element": l.get("element"),
        })
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dry-run", action="store_true",
                    help="interroge l'API et affiche les compteurs sans réécrire le fichier")
    ap.add_argument("--output", default=os.path.abspath(DEFAULT_OUTPUT),
                    help=f"chemin de sortie (défaut: {DEFAULT_OUTPUT})")
    args = ap.parse_args()

    # Découverte des ressources via GET /api/v2/
    resources = api_discover()
    print(f"[api] ressources découvertes: {list(resources.keys())}")

    monsters_url = resources.get("monsters")
    skills_url = resources.get("skills")
    leaders_url = resources.get("leader-skills")

    if not monsters_url:
        print("[err] ressource 'monsters' introuvable dans l'API racine", file=sys.stderr)
        sys.exit(1)

    print("[api] récupération des monstres (monsters)...")
    raw_monsters = api_get_all(monsters_url)
    print(f"[api] {len(raw_monsters)} monstres reçus")

    raw_skills: list[dict] = []
    if skills_url:
        print("[api] récupération des skills (skills)...")
        raw_skills = api_get_all(skills_url)
        print(f"[api] {len(raw_skills)} skills reçus")

    raw_leaders: list[dict] = []
    if leaders_url:
        print("[api] récupération des leader skills (leader-skills)...")
        raw_leaders = api_get_all(leaders_url)
        print(f"[api] {len(raw_leaders)} leader skills reçus")

    bestiary = {
        "monsters": build_monsters(raw_monsters),
        "skills": build_skills(raw_skills),
        "leader_skills": build_leader_skills(raw_leaders),
    }

    n_monsters = len(bestiary["monsters"])
    n_skills = len(bestiary["skills"])
    n_leaders = len(bestiary["leader_skills"])
    n_with_img = sum(1 for e in bestiary["monsters"].values() if e.get("image_filename"))
    print(f"[build] monsters={n_monsters} (dont {n_with_img} avec image_filename), "
          f"skills={n_skills}, leader_skills={n_leaders}")

    if args.dry_run:
        print("[dry-run] fichier non modifié")
        return

    out = os.path.abspath(args.output)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    tmp = out + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(bestiary, f, ensure_ascii=False, separators=(",", ":"))
    os.replace(tmp, out)
    size_kb = os.path.getsize(out) / 1024
    print(f"[ok] réécrit: {out} ({size_kb:.0f} Ko)")
    print("[next] lancez : python3 scripts/download_monster_images.py")


if __name__ == "__main__":
    main()
