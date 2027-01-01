#!/usr/bin/env python3
"""Met à jour `skill.json` depuis l'API publique SWARFARM (v2).

Ce script interroge l'API `https://swarfarm.com/api/v2/` (découverte des
ressources via `GET /api/v2/`) pour reconstruire entièrement
`crates/data/skill.json` :

  - `skills` : nom, slot, passif, cooltime, niveau max, multiplicateur
               (lisible + machine), scales_with.

Les champs `description`, `levelup` et `effects` sont laissés vides dans le
fichier généré : l'endpoint de liste `/api/v2/skills/` ne les contient pas et
l'appel détail par skill ID (`/skills/{id}/`) retourne les mêmes données
(il est donc inutile de l'appeler). Complétez-les manuellement si nécessaire.

Le fichier est réécrit en JSON indenté pour rester lisible et éditable à la main.

Usage :
    python3 scripts/update_skills.py [--dry-run] [--output PATH]

Options :
    --dry-run   Interroge l'API et affiche les compteurs sans réécrire le fichier.
    --output    Chemin de sortie (défaut: crates/data/skill.json).
"""

import argparse
import json
import math
import os
import sys
import urllib.request

API_ROOT = "https://swarfarm.com/api/v2/"
PAGE_SIZE = 100
USER_AGENT = "sw-optimizer-skill-updater/1.0"

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OUTPUT = os.path.join(SCRIPT_DIR, "..", "crates", "data", "skill.json")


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
    """Transforme la liste API skills en dict keyed par l'id interne SWFarm.

    Les tableaux `skills` des monstres (dans bestiary.json) référencent cet
    id interne, et non le `com2us_id`.

    Les champs `description`, `levelup` et `effects` sont remplis depuis
    l'endpoint de liste de l'API SWFarm (qui les retourne déjà).
    """
    skills: dict[str, dict] = {}
    for s in raw_skills:
        sid = s.get("id")
        if sid is None:
            continue
        multiplier = s.get("multiplier_formula") or None
        entry = {
            "name": s.get("name", ""),
            "description": s.get("description", "") or "",
            "slot": s.get("slot", -1),
            "passive": bool(s.get("passive", False)),
            "cooltime": s.get("cooltime"),
            "max_level": s.get("max_level", 0),
            "multiplier": multiplier,
            "scales_with": s.get("scales_with") or [],
            "levelup": s.get("level_progress_description") or [],
            "effects": _effect_names(s.get("effects")),
        }
        skills[str(sid)] = entry
    return skills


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

    skill_url = resources.get("skills")
    if not skill_url:
        print("[err] ressource 'skills' introuvable dans l'API racine", file=sys.stderr)
        sys.exit(1)

    print(f"[api] récupération des skills (liste) depuis {skill_url}...")
    raw_skills = api_get_all(skill_url)
    print(f"[api] {len(raw_skills)} skills reçus")

    print("[build] construction...")
    skills = build_skills(raw_skills)

    n_skills = len(skills)
    print(f"[build] skills={n_skills}")

    if args.dry_run:
        print("[dry-run] fichier non modifié")
        return

    out = os.path.abspath(args.output)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    skill_file = {"skills": skills}
    tmp = out + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(skill_file, f, ensure_ascii=False, indent=1)
    os.replace(tmp, out)
    size_kb = os.path.getsize(out) / 1024
    print(f"[ok] réécrit: {out} ({size_kb:.0f} Ko)")
    print("[info] éditez le fichier pour compléter description / levelup / effects manquants")


if __name__ == "__main__":
    main()
