"""Keep source checkouts clean and their current entrypoints discoverable."""

from datetime import date
from hashlib import sha256
from html.parser import HTMLParser
from pathlib import Path
import os
import re
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[2]
ENTRY_ROUTERS = ("README.md", "docs/README.md", "docs/current-mainline-map.md")


class ReadmeAssets(HTMLParser):
    """Collect HTML links and images missed by the Markdown link checker."""

    def __init__(self):
        super().__init__()
        self.links = []
        self.images = []
        self.sources = {}

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "a" and "href" in attrs:
            self.links.append(attrs["href"])
        elif tag == "img":
            self.images.append(attrs["src"])
        elif tag == "source" and "srcset" in attrs:
            self.sources[attrs.get("media")] = attrs["srcset"]


def local_markdown_targets(relative):
    source = ROOT / relative
    targets = set()
    for target in re.findall(r"\[[^\]]*\]\(([^)\s]+)\)", source.read_text(encoding="utf-8")):
        target = target.split("#", 1)[0]
        if target and ":" not in target:
            targets.add((source.parent / target).resolve())
    return targets


class RepositoryHygiene(unittest.TestCase):
    def test_logo_variants_and_navigation_resolve_from_each_entrypoint(self):
        for directory in ("", "docs", "examples", "stdlib", "nuis-logo"):
            with self.subTest(directory=directory):
                base = ROOT / directory
                assets = ReadmeAssets()
                assets.feed((base / "README.md").read_text(encoding="utf-8"))
                assets.close()
                self.assertTrue(assets.images)
                local_links = [link for link in assets.links if not link.startswith("https://")]
                for target in (*local_links, *assets.images, *assets.sources.values()):
                    path = target.split("#", 1)[0]
                    if path:
                        self.assertFalse(Path(path).is_absolute(), target)
                        self.assertTrue((base / path).is_file(), target)
                if not directory:
                    self.assertIn("https://team-silvortex.github.io/nuislang/", assets.links)
                    self.assertIn("nuis-logo/README.md", assets.links)
                    self.assertIn("nuis-logo/Nuis_Logo_Transparent.png", assets.images)
                    for scheme, suffix in (("dark", "_Dark"), ("light", "")):
                        self.assertEqual(assets.sources[f"(prefers-color-scheme: {scheme})"],
                                         f"nuis-logo/Nuis_Logo{suffix}.svg")
                elif directory != "nuis-logo":
                    self.assertIn("../README.md", assets.links)
                    self.assertIn("../nuis-logo/Nuis_Logo.svg", assets.images)

    def test_aot_packer_frontdoor_does_not_absorb_source_generators(self):
        root = ROOT / "tools/yir-pack-aot/src"
        source = (root / "main.rs").read_text(encoding="utf-8")
        for module in ("backend_artifacts", "shader_codegen", "host_ffi", "host_objc", "host_compile"):
            self.assertIn("mod " + module + ";", source)
            self.assertTrue((root / (module + ".rs")).is_file())
        for implementation in (
            "fn objc_host_source(", "fn render_shader_glsl_scaffold(",
            "fn collect_host_ffi_symbols(", "PACKER_BUILTIN_HOST_FFI_REGISTRY_LINES",
            "#include <",
        ):
            self.assertNotIn(implementation, source,
                             "the packager entrypoint must delegate backend and host details")

    def test_entry_routers_stay_short_and_link_to_the_proof_catalog(self):
        catalog = (ROOT / "docs/reference/nuis-native-session-proof-index.md").resolve()
        for relative in ENTRY_ROUTERS:
            with self.subTest(path=relative):
                text = (ROOT / relative).read_text(encoding="utf-8")
                self.assertLessEqual(len(text.splitlines()), 300,
                                     "proof narratives belong in focused references, not routers")
                self.assertIn(catalog, local_markdown_targets(relative))

    def test_native_receipts_remain_reachable_from_the_proof_catalog(self):
        relative = "docs/reference/nuis-native-session-proof-index.md"
        catalog = (ROOT / relative).resolve()
        receipts = {p.resolve() for p in catalog.parent.glob("nuis-native-*.md")} - {catalog}
        self.assertTrue(receipts)
        missing = receipts - local_markdown_targets(relative)
        self.assertEqual(sorted(p.name for p in missing), [],
                         "keep native receipts discoverable when shortening entrypoints")

    def test_tensor_session_history_is_intact_and_separate_from_live_instructions(self):
        contract = (ROOT / "tools/nuis/src/dev_tensor_history.rs").read_text(encoding="utf-8")
        history = ROOT / "docs/reference/nuis-development-tensor.session-history-v1.txt"
        self.assertIn(history.relative_to(ROOT).as_posix(), contract)
        digest = sha256(history.read_bytes()).hexdigest()
        self.assertEqual(re.findall(r'"file-sha256:([0-9a-f]{64})"', contract), [digest])
        live = (ROOT / "tools/nuis/src/dev_tensor_data.rs").read_text(encoding="utf-8")
        self.assertNotIn("Previous direct-entry", live)
        self.assertNotIn("NUIS_TENSOR_RECALIBRATION_20261113_DIRECT_HISTORY", live)

    def test_showcase_receipt_bookmarks_forward_to_their_owners(self):
        reference = ROOT / "docs/reference"
        guide = (reference / "nuis-bootstrap-token-hex.md").read_text(encoding="utf-8")
        redirects = re.findall(
            r"^#{3,4} (.+)\n\nSee \[[^\]]+\]\((nuis-bootstrap-showcase-[a-z]+\.md)#([^)]+)\)",
            guide, re.MULTILINE,
        )
        owners = {"nuis-bootstrap-showcase-window.md", "nuis-bootstrap-showcase-bindings.md"}
        self.assertEqual({owner for _, owner, _ in redirects}, owners)
        self.assertGreaterEqual(len({anchor for _, _, anchor in redirects}), 20)
        documents = {owner: (reference / owner).read_text(encoding="utf-8") for owner in owners}
        documents["nuis-bootstrap-token-hex.md"] = guide
        anchors = {
            name: {title.lower().replace(" ", "-")
                   for title in re.findall(r"^#{2,4} (.+)$", content, re.MULTILINE)}
            for name, content in documents.items()
        }
        for title, owner, anchor in redirects:
            with self.subTest(bookmark=anchor):
                self.assertEqual(anchor, title.lower().replace(" ", "-"))
                self.assertIn(anchor, anchors[owner])
        for relative in ("README.md", "docs/current-mainline-map.md", "docs/reference/README.md",
                         "docs/reference/nuis-development-tensor-mainline.md"):
            router = (ROOT / relative).read_text(encoding="utf-8")
            for owner, anchor in re.findall(r"(nuis-bootstrap-[a-z-]+\.md)#([a-z0-9-]+)", router):
                if owner in anchors:
                    self.assertIn(anchor, anchors[owner], f"{relative}: {owner}#{anchor}")

    def test_native_resource_examples_have_local_guides_and_one_ladder(self):
        domains = ROOT / "examples/projects/domains"
        ladder = local_markdown_targets("examples/projects/domains/README.md")
        examples = sorted(domains.glob("native*canvas_session_demo"))
        self.assertTrue(examples)
        for example in examples:
            with self.subTest(example=example.name):
                guide = example / "README.md"
                self.assertTrue(guide.is_file())
                self.assertIn(guide.resolve(), ladder)
                manifest = (example / "nuis.toml").read_text(encoding="utf-8")
                self.assertIn('packaging_mode = "native-resource-session-aot-bundle:canvas"',
                              manifest)
                text = guide.read_text(encoding="utf-8")
                self.assertIn("--resource-session canvas", text)
                self.assertIn("--resource-frame-output", text)
                self.assertIn("examples/projects/domains/" + example.name, text)

    def test_resource_owner_map_keeps_contract_lowering_host_and_delivery_separate(self):
        owners = local_markdown_targets("docs/repo-layout.md")
        for relative in (
            "crates/yir-core/src/native_resource_session.rs",
            "tools/nuisc/src/lowering/guarded_owned_returns.rs",
            "crates/yir-lower-llvm/src/native_resource_session.rs",
            "crates/yir-runtime-host/src/native_resource_session.rs",
            "tools/nuisc/src/aot_resource_session.rs",
            "tools/nuisc/tests/native_resource_session.rs",
            "tools/nuis/tests/native_resource_session_workflow.rs",
        ):
            with self.subTest(owner=relative):
                self.assertTrue((ROOT / relative).is_file())
                self.assertIn((ROOT / relative).resolve(), owners)

    def test_current_series_routers_agree_on_snapshot_and_checklist(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        series = re.search(r"repository is on `([^`\s]+)\.\*`", readme)
        self.assertIsNotNone(series, "README must identify the current Git minor series")
        prefix = "nuis-" + series.group(1) + ".0-"
        expected = {(ROOT / "docs/versioning" / (prefix + suffix)).resolve()
                    for suffix in ("snapshot.md", "release-checklist.md")}
        for path in expected:
            self.assertTrue(path.is_file(), path.name)
        for relative in (*ENTRY_ROUTERS, "docs/reference/README.md", "docs/versioning/README.md",
                         "examples/README.md"):
            with self.subTest(path=relative):
                self.assertTrue(expected <= local_markdown_targets(relative),
                                "current routers must not point at an earlier minor's operating gates")

    def test_source_checkout_does_not_ship_generated_outputs(self):
        paths = subprocess.run(
            ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"],
            cwd=ROOT, capture_output=True, check=True, timeout=30,
        ).stdout.split(b"\0")
        rejected = []
        for raw in paths:
            if not raw:
                continue
            relative = Path(os.fsdecode(raw))
            if not (ROOT / relative).is_file():
                continue
            generated = any(part in {"target", ".nuis", "__pycache__"} for part in relative.parts)
            generated |= relative.name == ".DS_Store" or relative.suffix in {".pyc", ".pyo"}
            generated |= relative.parts[:3] == ("tools", "yir-preview-macos", "build")
            generated |= relative.parts[:2] == ("examples", "bins") and relative != Path("examples/bins/README.md")
            if generated:
                rejected.append(relative.as_posix())
        self.assertEqual(rejected, [], "generated outputs belong in ignored local build directories")

    def audited_patch(self, snapshot):
        audits = re.findall(r"^Audit date: (\d{4}-\d{2}-\d{2})\.", snapshot, re.MULTILINE)
        releases = re.findall(
            r"^\| Latest committed patch at this audit, ((?:alpha|beta|gamma|delta)-\d+\.\d+\.\d+) \| "
            r"`([0-9a-f]{7,40})` \| (\d{4}-\d{2}-\d{2}) \|$",
            snapshot, re.MULTILINE,
        )
        self.assertEqual(len(audits), 1, "the rolling minor snapshot needs one dated audit")
        self.assertEqual(len(releases), 1, "keep exactly one committed identity in the snapshot")
        self.assertEqual(snapshot.count("| Latest committed patch at this audit,"), 1)
        self.assertLessEqual(date.fromisoformat(releases[0][2]), date.fromisoformat(audits[0]))
        return releases[0]

    def check_snapshot_identity(self, series, snapshot):
        release = self.audited_patch(snapshot)
        committed_series = release[0].rsplit(".", 1)[0]
        if committed_series == series:
            self.assertNotIn("Development entry:", snapshot,
                             "retire the development marker after the first version commit")
            return

        self.assertEqual(snapshot.count("Development entry:"), 1,
                         "a different minor's commit is only valid for an unreleased entry")
        self.assertRegex(snapshot, rf"(?m)^Development entry: `{re.escape(series)}\.\d+` \(unreleased\)\.$")
        previous = f"nuis-{committed_series}.0-snapshot.md"
        self.assertRegex(snapshot, rf"\]\({re.escape(previous)}(?:#[^)]+)?\)")
        versioning = ROOT / "docs/versioning"
        index = (versioning / "README.md").read_text(encoding="utf-8")
        history = index.split("### Previous Minor Checkpoints", 1)[1]
        self.assertIn(f"]({previous})", next(row for row in history.splitlines() if row.startswith("| [")))
        self.assertEqual(release, self.audited_patch((versioning / previous).read_text(encoding="utf-8")),
                         "an unreleased line must reproduce the previous tip, not borrow its hash")

    def test_patch_identity_is_dated_and_owned_by_snapshot(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        series = re.search(r"repository is on `([^`\s]+)\.\*`", readme)
        self.assertIsNotNone(series)
        snapshot = (ROOT / "docs/versioning" /
                    ("nuis-" + series.group(1) + ".0-snapshot.md")).read_text(encoding="utf-8")
        self.check_snapshot_identity(series.group(1), snapshot)
        homepage = (ROOT / "site/index.html").read_text(encoding="utf-8")
        release, commit, _ = self.audited_patch(snapshot)
        self.assertIn(f'href="{release}.html"', homepage)
        dev = re.search(r"^Development entry: `([^`]+)`", snapshot, re.MULTILINE)
        if dev:
            self.assertIn(f">{dev[1]} <span>In development</span>", homepage)
            self.assertNotIn(f'href="{dev[1]}.html"', homepage)
            with self.assertRaises(AssertionError):
                other = "0" * len(commit) if int(commit, 16) else "a" * len(commit)
                self.check_snapshot_identity(series.group(1), snapshot.replace(commit, other))
        else:
            self.assertIn(f'href="{release}.html">{release} ', homepage)
            self.assertNotIn("<span>In development</span>", homepage)
        for relative in (*ENTRY_ROUTERS, "docs/reference/README.md", "docs/versioning/README.md"):
            with self.subTest(path=relative):
                text = (ROOT / relative).read_text(encoding="utf-8")
                copied_patch = (r"(?is)latest committed (?:patch|release)[^\n]*\n?[^\n]*"
                                r"`(?:alpha|beta|gamma|delta)-\d+\.\d+\.\d+`")
                self.assertNotRegex(text, copied_patch,
                                    "undated routers should link to the snapshot, not copy patch identity")
                if relative in ENTRY_ROUTERS:
                    self.assertNotRegex(text, r"`(?:alpha|beta|gamma|delta)-\d+\.\d+\.\d+`",
                                        "short current routers should not repeat exact phase patches")

    def test_snapshot_does_not_promote_an_unreleased_patch(self):
        marker = "Development entry: `gamma-0.0.1` (unreleased)."
        release = ("Audit date: 2026-12-21.\n"
                   "| Latest committed patch at this audit, beta-0.20.9 | `04169ec6` | 2026-12-21 |\n")
        self.check_snapshot_identity("beta-0.20", release)
        for series, invalid in (
            ("gamma-0.0", release),
            ("gamma-0.0", release + marker),
            ("beta-0.20", release + marker),
            ("gamma-0.0", release.replace("beta-0.20.9", "gamma-0.0.1") + marker),
            ("beta-0.20", release + release),
        ):
            with self.subTest(series=series, invalid=invalid), self.assertRaises(AssertionError):
                self.check_snapshot_identity(series, invalid)

    def test_stdlib_import_policy_docs_match_manifests(self):
        root = ROOT / "stdlib"
        index = re.search(r"^modules\s*=\s*\[([^\]]*)\]",
                          (root / "index.toml").read_text(encoding="utf-8"), re.MULTILINE)
        self.assertIsNotNone(index)
        modules = re.findall(r'"([^"\\]+)"', re.sub(r"#.*", "", index.group(1)))
        self.assertTrue(modules)
        self.assertEqual(len(modules), len(set(modules)))
        documented = {}
        for line in (root / "README.md").read_text(encoding="utf-8").splitlines():
            if not line.startswith("| ["):
                continue
            columns = [column.strip() for column in line.split("|")[1:-1]]
            name = re.match(r"\[([^\]]+)\]\(", columns[0])
            self.assertIsNotNone(name)
            self.assertEqual(len(columns), 4)
            self.assertNotIn(name.group(1), documented)
            documented[name.group(1)] = columns[2].strip("`")
        self.assertEqual(set(documented), set(modules))
        for name in modules:
            with self.subTest(package=name):
                policy = re.search(r'^library_import_policy = "([^"]+)"$',
                                   (root / name / "module.toml").read_text(encoding="utf-8"),
                                   re.MULTILINE)
                self.assertIsNotNone(policy)
                self.assertEqual(documented[name], policy.group(1))


if __name__ == "__main__":
    unittest.main()
