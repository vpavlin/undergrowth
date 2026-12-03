#!/usr/bin/env python3
"""Build a Basecamp package repository (the format of logos-modules-release) for Undergrowth.

  make-catalog.py --base-url URL --out DIR [--signer DID ...] pkg.lgx [pkg.lgx ...]

Writes DIR/index.json (all packages; each .lgx is expected at BASE_URL/<file name>) and
DIR/logos-repo.json (the descriptor players add in Basecamp: Package Manager → Manage
Repositories). Host index.json and the .lgx files as release assets (e.g. a GitHub release) and
logos-repo.json anywhere public; its indexUrl points at BASE_URL/index.json.
"""
import argparse, datetime, hashlib, json, os, tarfile

ap = argparse.ArgumentParser()
ap.add_argument("--base-url", required=True)
ap.add_argument("--out", required=True)
ap.add_argument("--signer", action="append", default=[], help="trusted signer DID (repeatable)")
ap.add_argument("--index-url", help="where index.json will live (default BASE_URL/index.json); keep it stable, e.g. a 'catalog' release")
ap.add_argument("--name", default="undergrowth")
ap.add_argument("--display-name", default="Undergrowth")
ap.add_argument("--homepage", default="https://github.com/vpavlin/undergrowth")
ap.add_argument("lgx", nargs="+")
a = ap.parse_args()
base = a.base_url.rstrip("/")
now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
packages = {}
for path in a.lgx:
    with tarfile.open(path, "r:gz") as t:
        manifest = json.load(t.extractfile("manifest.json"))
    data = open(path, "rb").read()
    name, version = manifest["name"], manifest["version"]
    url = f"{base}/{os.path.basename(path)}"
    entry = {
        "releasedAt": now,
        "publisherRef": f"{name}-v{version}",
        "url": url,
        "urls": [url],
        "size": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        "rootHash": (manifest.get("hashes") or {}).get("root", ""),
        "manifest": manifest,
    }
    packages.setdefault(name, {"name": name, "versions": []})["versions"].insert(0, entry)
os.makedirs(a.out, exist_ok=True)
index = {"schemaVersion": 1, "repositoryName": a.name, "generatedAt": now, "packages": list(packages.values())}
json.dump(index, open(os.path.join(a.out, "index.json"), "w"), indent=1)
repo = {
    "schemaVersion": 1, "name": a.name, "displayName": a.display_name,
    "description": "Undergrowth — a turn-based game of building a parallel society against the Concord, on Logos.",
    "homepage": a.homepage, "indexUrl": a.index_url or f"{base}/index.json", "trustedSigners": a.signer,
}
json.dump(repo, open(os.path.join(a.out, "logos-repo.json"), "w"), indent=1)
print(f"{len(packages)} packages → {a.out}/index.json, {a.out}/logos-repo.json (indexUrl {repo['indexUrl']})")
