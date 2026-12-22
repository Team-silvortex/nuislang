"""Exercise the static site as a standalone, relocatable publication."""

from html.parser import HTMLParser
from pathlib import Path
import re
import struct
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.ids = set()
        self.references = []
        self.preview = None
        self.feed(path.read_text(encoding="utf-8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.add(attrs["id"])
        if attrs.get("property") == "og:image":
            self.preview = attrs["content"]
        for name in ("href", "src"):
            if name in attrs and not (tag == "a" and attrs[name].startswith("https://")):
                self.references.append(attrs[name])
        if "aria-controls" in attrs:
            self.references.append("#" + attrs["aria-controls"])


class PublicSite(unittest.TestCase):
    def test_staged_pages_resolve_below_their_own_root(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp).resolve() / "project subpath"
            command = ["bash", str(ROOT / "scripts/stage-site.sh"), str(out)]
            subprocess.run(command, cwd=tmp, check=True, timeout=10)
            pages = {path: Page(path) for path in out.glob("*.html")}
            self.assertIn(out / "index.html", pages)
            self.assertNotIn(out / "social.html", pages)
            self.assertEqual((out / "nuis-logo/Nuis_Social.png").read_bytes(),
                             (ROOT / "nuis-logo/Nuis_Social.png").read_bytes())
            for path, page in pages.items():
                self.assertEqual(page.preview, "https://team-silvortex.github.io/nuislang/nuis-logo/Nuis_Social.png")
                for reference in page.references:
                    with self.subTest(page=path.name, reference=reference):
                        name, _, anchor = reference.partition("#")
                        target = (path.parent / name).resolve() if name else path
                        self.assertIn(out, target.parents)
                        self.assertTrue(target.is_file())
                        if anchor:
                            self.assertIn(anchor, pages[target].ids)
            self.assertNotEqual(subprocess.run(command, cwd=tmp, capture_output=True,
                                               timeout=10).returncode, 0)

    def test_social_card_is_a_repository_preview_sized_png(self):
        image = ROOT / "nuis-logo/Nuis_Social.png"
        self.assertLess(image.stat().st_size, 1_000_000)
        with image.open("rb") as stream:
            header = stream.read(24)
        self.assertEqual(header[:8], b"\x89PNG\r\n\x1a\n")
        self.assertEqual(struct.unpack(">II", header[16:]), (1280, 640))

    def test_featured_release_points_to_the_dated_source_checkpoint(self):
        homepage = Page(ROOT / "site/index.html")
        releases = {link for link in homepage.references
                    if re.fullmatch(r"[a-z]+-\d+\.\d+\.\d+\.html", link)}
        self.assertEqual(len(releases), 1)
        page = releases.pop()
        release = Path(page).stem
        series = release.rsplit(".", 1)[0]
        notes = (ROOT / "site" / page).read_text(encoding="utf-8")
        self.assertIn(f"<title>Nuis {release} | Release notes</title>", notes)
        self.assertIn(f"<h1>Nuis <em>{release}</em></h1>", notes)
        self.assertIn(f'href="{page}" aria-current="page"', notes)
        snapshot = ROOT / "docs/versioning" / f"nuis-{series}.0-snapshot.md"
        identity = re.search(rf", {re.escape(release)} \| `([0-9a-f]+)`",
                             snapshot.read_text(encoding="utf-8"))
        self.assertIsNotNone(identity, release)
        self.assertIn("/commit/" + identity[1], notes)
        self.assertIn(snapshot.name, notes)


if __name__ == "__main__":
    unittest.main()
