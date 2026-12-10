#!/usr/bin/env python3
"""Met à jour `bestiary.json` depuis l'API publique SWARFARM.

Ce script interroge l'API paginée `https://swarfarm.com/api/v2/` pour
reconstruire entièrement `crates/data/bestiary.json` :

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
import os
import sys
import urllib.request

API_BASE = "https://swarfarm.com/api/v2"
PAGE_SIZE = 100
USER_AGENT = "sw-optimizer-bestiary-updater/1.0"

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OUTPUT = os.path.join(SCRIPT_DIR, "..", "crates", "data", "bestiary.json")


def api_get_all(endpoint: str) -> list[dict]:
    """Récupère tous les résultats d'un endpoint paginé de l'API SWARFARM."""
    results: list[dict] = []
    page = 1
    while True:
        url = f"{API_BASE}/{endpoint}/?limit={PAGE_SIZE}&page={page}"
        try:
            req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=60) as resp:
                data = json.loads(resp.read().decode("utf-8"))
        except Exception as e:
            print(f"[err] {endpoint} page {page}: {e}", file=sys.stderr)
            sys.exit(1)
        batch = data.get("results", [])
        if not batch:
            break
        results.extend(batch)
        print(f"[api] {endpoint} page {page}: {len(batch)} entrées (total {len(results)})")
        if not data.get("next"):
            break
        page += 1
    return results


def api_get_one(endpoint: str, key: str, value) -> dict | None:
    """Récupère une entrée unique via `?key=value` (ex. monsters/?com2us_id=...)."""
    url = f"{API_BASE}/{endpoint}/?{key}={value}"
    try:
        req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(req, timeout=30) as resp:
            data = json.loads(resp.read().decode("utf-8"))
    except Exception as e:
        print(f"[err] {endpoint}?{key}={value}: {e}", file=sys.stderr)
        return None
    results = data.get("results", [])
    return results[0] if results else None


ELEMENT_MAP = {"Water": 1, "Fire": 2, "Wind": 3, "Light": 4, "Dark": 5}
ARCHETYPE_MAP = {"Attack": 1, "Defense": 2, "HP": 3, "Support": 4, "Material": 5}


def build_monsters(raw_monsters: list[dict]) -> dict:
    """Transforme la liste API en dict keyed by com2us_id, au format bestiary.json.

    L'API renvoie `element`/`archetype` sous forme de chaînes ("Fire", "Defense") :
    on les convertit en codes numériques attendus par le crate `data`
    (1=Water, 2=Fire, 3=Wind, 4=Light, 5=Dark ; 1=Attack, 2=Defense, 3=HP, 4=Support, 5=Material).
    """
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
            "base_stars": m.get("base_stars", 0) or m.get("natural_stars", 0),
            "base_hp": m.get("base_hp", 0),
            "base_attack": m.get("base_attack", 0),
            "base_defense": m.get("base_defense", 0),
            "speed": m.get("speed", 0),
            "crit_rate": m.get("crit_rate", 0),
            "crit_damage": m.get("crit_damage", 0),
            "resistance": m.get("resistance", 0),
            "accuracy": m.get("accuracy", 0),
            "max_lvl_hp": m.get("max_lvl_hp", 0),
            "max_lvl_attack": m.get("max_lvl_attack", 0),
            "max_lvl_defense": m.get("max_lvl_defense", 0),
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


def build_skills(raw_skills: list[dict]) -> dict:
    """Transforme la liste API skills en dict keyed by com2us_id.

    L'API renvoie `multiplier_formula` (lisible) et `multiplier_formula_raw`
    (JSON stringifié, ex. `"[[\\"ATK\\",\\"*\\",3.8]]"`) : on parse le raw en
    objet JSON pour `multiplier_raw`.
    """
    skills: dict[str, dict] = {}
    for s in raw_skills:
        sid = s.get("com2us_id") or s.get("id")
        if sid is None:
            continue
        entry = {
            "name": s.get("name", ""),
            "slot": s.get("slot", -1),
            "passive": bool(s.get("passive", False)),
            "cooltime": s.get("cooltime"),
            "max_level": s.get("max_level", 0),
            "multiplier": s.get("multiplier_formula") or None,
        }
        raw = s.get("multiplier_formula_raw")
        if raw:
            # On garde la forme stringifiée (comme dans le bestiary.json
            # original) pour rester compact ; le crate `data` la parse à la volée.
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

    print("[api] récupération des monstres...")
    raw_monsters = api_get_all("monsters")
    print(f"[api] {len(raw_monsters)} monstres reçus")

    print("[api] récupération des skills...")
    raw_skills = api_get_all("skills")
    print(f"[api] {len(raw_skills)} skills reçus")

    print("[api] récupération des leader skills...")
    raw_leaders = api_get_all("leader-skills")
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
