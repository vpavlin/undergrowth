"""Build index.html (the clickable issue tree) from template.html and issue-tree.json.
Usage: python3 build-html.py   (run validate.py first)"""
import json, pathlib
here = pathlib.Path(__file__).parent
tree = (here / "issue-tree.json").read_text()
json.loads(tree)
(here / "index.html").write_text((here / "template.html").read_text().replace("/*TREE*/null", tree.strip()))
print("index.html written")
