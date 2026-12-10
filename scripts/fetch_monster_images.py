#!/usr/bin/env python3
"""Ajoute le champ `image_filename` (SWARFARM) à chaque entrée de bestiary.json.

L'API SWARFARM `https://swarfarm.com/api/v2/monsters/?com2us_id=<id>` renvoie
`image_filename` (ex. `unit_icon_0065_1_4.png`). L'URL complète de l'image est :

    https://swarfarm.com/static/herders/images/monsters/<image_filename>

Ce script :
  1. charge bestiary.json (clé = com2us_id / unit_master_id),
  2. interroge l'API paginée (page=1..N, 3142 monstres) pour construire un
     mapping com2us_id -> image_filename,
  3. injecte `image_filename` dans chaque entrée `monsters` de bestiary.json,
  4. réécrit bestiary.json (indent=compact, même ordre de clés).

Usage :
    python3 scripts/fetch_monster_images.py [--dry-run] [--bestiary PATH]
"""

import argparse
import json
import os
import sys
import urllib.request

API = "https://swarfarm.com/api/v2/monsters/"
DEFAULT_BESTIARY = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "..", "crates", "data", "bestiary.json"
)


def fetch_image_map() -> dict:
    """Récupère com2us_id -> image_filename pour tous les monstres (paginé)."""
    mapping: dict[int, str] = {}
    page = 1
    while True:
        url = f"{API}?limit=100&page={page}"
        try:
            with urllib.request.urlopen(url, timeout=30) as resp:
                data = json.loads(resp.read().decode("utf-8"))
        except Exception as e:
            print(f"[err] page {page}: {e}", file=sys.stderr)
            sys.exit(1)
        results = data.get("results", [])
        if not results:
            break
        for m in results:
            cid = m.get("com2us_id")
            fn = m.get("image_filename")
            if cid is not None and fn:
                mapping[cid] = fn
        print(f"[api] page {page}: {len(results)} monstres (total {len(mapping)})")
        if not data.get("next"):
            break
        page += 1
    return mapping


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--dry-run", action="store_true",
                    help="ne réécrit pas le fichier, affiche seulement les stats")
    ap.add_argument("--bestiary", default=DEFAULT_BESTIARY,
                    help=f"chemin de bestiary.json (défaut: {DEFAULT_BESTIARY})")
    args = ap.parse_args()

    with open(args.bestiary, "r", encoding="utf-8") as f:
        bestiary = json.load(f)

    monsters = bestiary.get("monsters", {})
    print(f"[json] {len(monsters)} entrées dans bestiary.json")

    mapping = fetch_image_map()
    print(f"[api] mapping com2us_id -> image_filename: {len(mapping)} entrées")

    added = 0
    missing = []
    for key, entry in monsters.items():
        try:
            cid = int(key)
        except (ValueError, TypeError):
            continue
        fn = mapping.get(cid)
        if fn:
            entry["image_filename"] = fn
            added += 1
        else:
            missing.append(cid)

    print(f"[json] image_filename ajouté: {added}/{len(monsters)}")
    if missing:
        print(f"[warn] sans image_filename ({len(missing)}): {missing[:20]} ...")

    if args.dry_run:
        print("[dry-run] fichier non modifié")
        return

    out = os.path.abspath(args.bestiary)
    with open(out, "w", encoding="utf-8") as f:
        json.dump(bestiary, f, ensure_ascii=False, separators=(",", ":"))
    print(f"[ok] réécrit: {out}")


if __name__ == "__main__":
    main()
