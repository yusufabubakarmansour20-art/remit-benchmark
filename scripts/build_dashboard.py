"""Builds web/index.html with the snapshot inlined, so it opens with no server and no network."""
import json, pathlib
root = pathlib.Path(__file__).resolve().parent.parent
snap = (root / "web" / "snapshot.json").read_text()
tpl = (root / "web" / "template.html").read_text()
(root / "web" / "index.html").write_text(tpl.replace("/*__SNAPSHOT__*/null", snap))
print("wrote web/index.html")
