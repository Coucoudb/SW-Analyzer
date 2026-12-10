#!/usr/bin/env python3
"""Télécharge toutes les images de monstres SWARFARM en local.

Au lieu de dépendre de swarfarm.com à chaque chargement de page, ce script
télécharge une fois pour toutes les icônes des monstres dans `public/monsters/`
(racine du projet). Trunk copie ensuite ce dossier dans `dist/monsters/` lors
du build, et l'app les sert en statique, 100 % hors-ligne.

Source des images :
    https://swarfarm.com/static/herders/images/monsters/<image_filename>

Le `image_filename` de chaque monstre est lu dans `bestiary.json` (champ
`image_filename` ajouté par `scripts/update_bestiary.py`).

Usage :
    python3 scripts/download_monster_images.py [--dry-run] [--force]
                                                  [--bestiary PATH] [--out DIR]

Options :
    --dry-run       Liste les images à télécharger sans rien écrire.
    --force         Retélécharge même les images déjà présentes.
    --bestiary      Chemin de bestiary.json (défaut: crates/data/bestiary.json).
    --out           Dossier de sortie (défaut: public/monsters).
    --concurrency   Nombre de téléchargements parallèles (défaut: 8).
"""

import argparse
import concurrent.futures
import json
import os
import sys
import urllib.request

SWARFARM_IMG_BASE = "https://swarfarm.com/static/herders/images/monsters/"

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
DEFAULT_BESTIARY = os.path.join(SCRIPT_DIR, "..", "crates", "data", "bestiary.json")
DEFAULT_OUT = os.path.join(SCRIPT_DIR, "..", "public", "monsters")

USER_AGENT = "sw-optimizer-image-fetcher/1.0"


def collect_image_filenames(bestiary_path: str) -> list[str]:
    """Retourne la liste dédupliquée des `image_filename` présents dans bestiary.json."""
    with open(bestiary_path, "r", encoding="utf-8") as f:
        bestiary = json.load(f)
    monsters = bestiary.get("monsters", {})
    filenames: set[str] = set()
    missing = 0
    for key, entry in monsters.items():
        fn = entry.get("image_filename")
        if fn:
            # Sécurité : nom de fichier simple, pas de chemin
            if "/" in fn or ".." in fn or fn.startswith("."):
                print(f"[warn] image_filename invalide ignoré pour {key}: {fn!r}", file=sys.stderr)
                continue
            filenames.add(fn)
        else:
            missing += 1
    print(f"[json] {len(monsters)} monstres, {len(filenames)} images uniques, {missing} sans image_filename")
    return sorted(filenames)


def download_one(filename: str, out_dir: str, force: bool) -> tuple[str, str]:
    """Télécharge une image. Retourne (filename, statut) où statut ∈ {ok, exists, error}."""
    dest = os.path.join(out_dir, filename)
    if os.path.exists(dest) and not force:
        # Vérifie que le fichier n'est pas vide (téléchargement interrompu)
        if os.path.getsize(dest) > 0:
            return (filename, "exists")
    url = SWARFARM_IMG_BASE + filename
    try:
        req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(req, timeout=30) as resp:
            body = resp.read()
        if not body:
            return (filename, "error:empty")
        with open(dest, "wb") as f:
            f.write(body)
        return (filename, "ok")
    except Exception as e:
        return (filename, f"error:{e}")


def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dry-run", action="store_true",
                    help="liste les images à télécharger sans rien écrire")
    ap.add_argument("--force", action="store_true",
                    help="retélécharge même les images déjà présentes")
    ap.add_argument("--bestiary", default=os.path.abspath(DEFAULT_BESTIARY),
                    help=f"chemin de bestiary.json (défaut: {DEFAULT_BESTIARY})")
    ap.add_argument("--out", default=os.path.abspath(DEFAULT_OUT),
                    help=f"dossier de sortie (défaut: {DEFAULT_OUT})")
    ap.add_argument("--concurrency", type=int, default=8,
                    help="nombre de téléchargements parallèles (défaut: 8)")
    args = ap.parse_args()

    filenames = collect_image_filenames(args.bestiary)
    if not filenames:
        print("[err] aucune image à télécharger (bestiary.json sans image_filename ?)", file=sys.stderr)
        print("       lancez d'abord : python3 scripts/update_bestiary.py", file=sys.stderr)
        sys.exit(1)

    out_dir = os.path.abspath(args.out)
    os.makedirs(out_dir, exist_ok=True)

    # Filtre les images déjà présentes (sauf --force)
    if args.force:
        todo = filenames
    else:
        todo = [fn for fn in filenames if not os.path.exists(os.path.join(out_dir, fn))
                or os.path.getsize(os.path.join(out_dir, fn)) == 0]

    already = len(filenames) - len(todo)
    print(f"[dl] {len(todo)} à télécharger, {already} déjà présentes -> {out_dir}")

    if args.dry_run:
        for fn in todo[:50]:
            print(f"  {SWARFARM_IMG_BASE}{fn}")
        if len(todo) > 50:
            print(f"  ... et {len(todo) - 50} autres")
        print("[dry-run] aucun fichier écrit")
        return

    ok = 0
    exists = 0
    errors = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.concurrency) as pool:
        futures = {pool.submit(download_one, fn, out_dir, args.force): fn for fn in todo}
        done = 0
        for fut in concurrent.futures.as_completed(futures):
            fn = futures[fut]
            _, status = fut.result()
            done += 1
            if status == "ok":
                ok += 1
            elif status == "exists":
                exists += 1
            else:
                errors += 1
                print(f"[err] {fn}: {status}", file=sys.stderr)
            if done % 100 == 0 or done == len(todo):
                print(f"[dl] {done}/{len(todo)} traités (ok={ok}, déjà là={exists}, erreurs={errors})")

    total_size = 0
    for fn in os.listdir(out_dir):
        p = os.path.join(out_dir, fn)
        if os.path.isfile(p):
            total_size += os.path.getsize(p)
    print(f"[ok] terminé: {ok} téléchargées, {exists} déjà présentes, {errors} erreurs")
    print(f"[ok] {len(os.listdir(out_dir))} fichiers dans {out_dir} ({total_size / 1024 / 1024:.1f} Mo)")
    if errors:
        print(f"[warn] {errors} images n'ont pas pu être téléchargées (elles resteront indisponibles)", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
