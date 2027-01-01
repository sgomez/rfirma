"""Los verbos de `app_version.py` sobre un árbol temporal con su propio git."""

from __future__ import annotations

import datetime
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "app_version.py"

CARGO_TOML = """[package]
name = "rfirma"
version = "0.3.0"
edition = "2021"

[dependencies]
serde = { version = "1.0.200" }
"""

CARGO_LOCK = """version = 4

[[package]]
name = "serde"
version = "1.0.200"

[[package]]
name = "rfirma"
version = "0.3.0"
dependencies = [
 "serde",
]
"""

METAINFO = """<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>me.sgomez.rfirma</id>
  <name>rFirma</name>
  <releases>
    <release version="0.3.0" date="2026-01-01">
      <url type="details">https://github.com/sgomez/rfirma/blob/main/CHANGELOG.md</url>
    </release>
  </releases>
</component>
"""

CHANGELOG = """# Changelog

## [0.3.0] - 2026-01-01

### Fixed
- Algo arreglado (#3).

## [0.2.0] - 2025-12-01

### Added
- Algo nuevo (#2).
"""

TAURI_CONF = {"productName": "rfirma", "app": {"windows": [{"title": "rFirma"}]}}

README = "Descarga: https://github.com/sgomez/rfirma/releases/latest/download/rfirma.flatpak\n"

TODAY = datetime.datetime.now(datetime.UTC).date().isoformat()


class AppVersionTree(unittest.TestCase):
    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        self.write("rfirma-app/src-tauri/Cargo.toml", CARGO_TOML)
        self.write("rfirma-app/src-tauri/Cargo.lock", CARGO_LOCK)
        self.write("rfirma-app/src-tauri/tauri.conf.json", json.dumps(TAURI_CONF))
        self.write("packaging/flatpak/me.sgomez.rfirma.metainfo.xml", METAINFO)
        self.write("packaging/flatpak/sources.lock", "")
        self.write("CHANGELOG.md", CHANGELOG)
        self.write("README.md", README)
        self.git("init", "--quiet", "--initial-branch=main")
        self.git("add", "-A")
        self.git("commit", "--quiet", "-m", "chore: version 0.3.0")
        self.git("tag", "v0.3.0")

    def write(self, relative: str, content: str) -> None:
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")

    def read(self, relative: str) -> str:
        return (self.root / relative).read_text(encoding="utf-8")

    def replace(self, relative: str, old: str, new: str) -> None:
        self.write(relative, self.read(relative).replace(old, new, 1))

    def git(self, *args: str) -> None:
        subprocess.run(
            [
                "git",
                "-C",
                str(self.root),
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "tag.gpgsign=false",
                *args,
            ],
            check=True,
            capture_output=True,
        )

    def merge_pr(self, number: int, title: str) -> None:
        self.git(
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            f"Merge pull request #{number} from sgomez/rama",
            "-m",
            title,
        )

    def run_verb(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(SCRIPT), "--root", str(self.root), *args],
            capture_output=True,
            text=True,
            check=False,
        )


class Check(AppVersionTree):
    def assert_check_fails_with(self, fragment: str, *args: str) -> None:
        result = self.run_verb("check", *args)
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn(fragment, result.stderr)

    def test_prints_the_version_when_every_site_agrees(self) -> None:
        result = self.run_verb("check")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "0.3.0")

    def test_accepts_the_expected_version_with_or_without_the_tag_prefix(self) -> None:
        self.assertEqual(self.run_verb("check", "--expected", "0.3.0").returncode, 0)
        self.assertEqual(self.run_verb("check", "--expected", "v0.3.0").returncode, 0)

    def test_rejects_a_tree_that_is_not_the_expected_version(self) -> None:
        self.assert_check_fails_with("esperaba '0.4.0'", "--expected", "v0.4.0")

    def test_detects_a_cargo_lock_out_of_step(self) -> None:
        self.replace(
            "rfirma-app/src-tauri/Cargo.lock",
            'name = "rfirma"\nversion = "0.3.0"',
            'name = "rfirma"\nversion = "0.2.0"',
        )
        self.assert_check_fails_with("Cargo.lock dice '0.2.0'")

    def test_detects_a_metainfo_out_of_step(self) -> None:
        self.replace(
            "packaging/flatpak/me.sgomez.rfirma.metainfo.xml",
            'version="0.3.0"',
            'version="0.2.0"',
        )
        self.assert_check_fails_with("publica la versión '0.2.0'")

    def test_detects_a_changelog_without_the_section_of_the_version(self) -> None:
        self.replace(
            "CHANGELOG.md", "## [0.3.0] - 2026-01-01", "## [0.2.1] - 2026-01-01"
        )
        self.assert_check_fails_with(
            "la sección más reciente de CHANGELOG.md es '0.2.1'"
        )

    def test_detects_a_version_declared_in_tauri_conf(self) -> None:
        self.write(
            "rfirma-app/src-tauri/tauri.conf.json",
            json.dumps({**TAURI_CONF, "version": "0.3.0"}),
        )
        self.assert_check_fails_with("tauri.conf.json declara `version`")

    def test_detects_release_notes_copied_into_the_metainfo(self) -> None:
        self.replace(
            "packaging/flatpak/me.sgomez.rfirma.metainfo.xml",
            "</url>",
            "</url>\n      <description><p>Notas</p></description>",
        )
        self.assert_check_fails_with("copia las notas en <description>")

    def test_detects_a_versioned_download_link_in_the_readme(self) -> None:
        self.write("README.md", README + "releases/download/v0.3.0/rfirma.deb\n")
        self.assert_check_fails_with("descarga con versión dentro")

    def test_detects_a_product_name_written_as_prose(self) -> None:
        self.write(
            "rfirma-app/src-tauri/tauri.conf.json",
            json.dumps({**TAURI_CONF, "productName": "rFirma"}),
        )
        self.assert_check_fails_with("productName es 'rFirma'")


class Bump(AppVersionTree):
    def test_leaves_every_site_in_step(self) -> None:
        result = self.run_verb("bump", "0.4.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "0.4.0")
        self.assertIn(
            'version = "0.4.0"\nedition', self.read("rfirma-app/src-tauri/Cargo.toml")
        )
        self.assertIn(
            'serde = { version = "1.0.200" }',
            self.read("rfirma-app/src-tauri/Cargo.toml"),
        )
        lock = self.read("rfirma-app/src-tauri/Cargo.lock")
        self.assertIn('name = "rfirma"\nversion = "0.4.0"', lock)
        self.assertIn('name = "serde"\nversion = "1.0.200"', lock)
        self.assertIn(
            f'<release version="0.4.0" date="{TODAY}">',
            self.read("packaging/flatpak/me.sgomez.rfirma.metainfo.xml"),
        )
        self.assertTrue(
            self.read("CHANGELOG.md").split("## [")[1].startswith(f"0.4.0] - {TODAY}")
        )
        digest = hashlib.sha256(
            (self.root / "rfirma-app/src-tauri/Cargo.lock").read_bytes()
        )
        self.assertEqual(
            self.read("packaging/flatpak/sources.lock"),
            f"{digest.hexdigest()}  rfirma-app/src-tauri/Cargo.lock\n",
        )

    def test_writes_the_changelog_from_the_titles_of_the_merged_prs(self) -> None:
        self.merge_pr(10, "feat(ui): firma con rúbrica")
        self.merge_pr(11, "ci: cachea maven")
        self.merge_pr(12, "fix(ci): repara el carril")
        self.merge_pr(13, "fix: no se cuelga al cancelar.")
        self.merge_pr(14, "perf: arranca antes")
        self.assertEqual(self.run_verb("bump", "0.4.0").returncode, 0)
        self.assertEqual(
            self.run_verb("changelog", "0.4.0").stdout.strip(),
            "### Added\n- Firma con rúbrica (#10).\n\n"
            "### Changed\n- Arranca antes (#14).\n\n"
            "### Fixed\n- No se cuelga al cancelar (#13).",
        )

    def test_thanks_whoever_the_commits_of_a_pr_name_as_reporter(self) -> None:
        self.git("branch", "-M", "main")
        self.git("switch", "--quiet", "-c", "rama")
        for reporters in (["@ana"], ["@ana", "@luis"]):
            trailers = "\n".join(f"Reported-by: {name}" for name in reporters)
            self.git("commit", "--allow-empty", "-m", "fix: un paso", "-m", trailers)
        self.git("switch", "--quiet", "main")
        self.merge_pr(9, "fix: otra cosa")
        self.git(
            *("merge", "--no-ff", "rama"),
            *("-m", "Merge pull request #10 from sgomez/rama"),
            *("-m", "fix: no se cuelga"),
        )
        self.assertEqual(self.run_verb("bump", "0.4.0").returncode, 0)
        self.assertEqual(
            self.run_verb("changelog", "0.4.0").stdout.strip(),
            "### Fixed\n- Otra cosa (#9).\n"
            "- No se cuelga (#10). Gracias a @ana y @luis.",
        )

    def test_says_so_when_nothing_visible_changed(self) -> None:
        self.merge_pr(11, "ci: cachea maven")
        self.run_verb("bump", "0.3.1")
        self.assertEqual(
            self.run_verb("changelog", "0.3.1").stdout.strip(),
            "Sin cambios visibles para quien usa rFirma.",
        )

    def test_refuses_a_version_the_changelog_already_has_and_touches_nothing(
        self,
    ) -> None:
        result = self.run_verb("bump", "0.2.0")
        self.assertEqual(result.returncode, 1)
        self.assertIn("ya tiene una sección para 0.2.0", result.stderr)
        self.assertEqual(self.read("rfirma-app/src-tauri/Cargo.toml"), CARGO_TOML)

    def test_refuses_something_that_is_not_a_version(self) -> None:
        result = self.run_verb("bump", "v0.4")
        self.assertEqual(result.returncode, 1)
        self.assertIn("X.Y.Z", result.stderr)
        self.assertEqual(self.read("CHANGELOG.md"), CHANGELOG)

    def test_refuses_a_repository_without_a_previous_tag(self) -> None:
        self.git("tag", "-d", "v0.3.0")
        result = self.run_verb("bump", "0.4.0")
        self.assertEqual(result.returncode, 1)
        self.assertIn("etiqueta v*", result.stderr)
        self.assertEqual(self.read("rfirma-app/src-tauri/Cargo.lock"), CARGO_LOCK)


class Propose(AppVersionTree):
    """La versión de main, 0.3.0, ya tiene Release salvo que la prueba diga otra cosa."""

    def setUp(self) -> None:
        super().setUp()
        self.body = ""

    def propose(
        self,
        titles: dict[int, str] | None = None,
        *,
        releases: str = "v0.3.0\nv0.2.0\n",
        choose: str = "",
    ) -> subprocess.CompletedProcess[str]:
        data = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, data)
        (data / "titles.json").write_text(
            json.dumps(
                [{"number": n, "title": title} for n, title in (titles or {}).items()]
            ),
            encoding="utf-8",
        )
        (data / "releases").write_text(releases, encoding="utf-8")
        (data / "open-body.md").write_text(self.body, encoding="utf-8", newline="")
        result = self.run_verb(
            "propose",
            *("--titles", str(data / "titles.json")),
            *("--releases", str(data / "releases")),
            *("--open-body", str(data / "open-body.md")),
            *("--body", str(data / "body.md")),
            *("--choose", choose),
        )
        if (data / "body.md").exists():
            self.body = (data / "body.md").read_text(encoding="utf-8")
        return result

    def assert_proposes(
        self, version: str, *args: dict[int, str], **options: str
    ) -> None:
        result = self.propose(*args, **options)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), version)

    def back_to_main(self) -> None:
        self.git("checkout", "--quiet", "--", ".")

    def merge_version_pr(self, number: int, version: str) -> None:
        self.git("add", "-A")
        self.merge_pr(number, f"chore: version {version}")

    def section(self, version: str) -> str:
        return self.run_verb("changelog", version).stdout.strip()


class ProposedVersion(Propose):
    def test_raises_the_minor_with_a_feat(self) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        self.merge_pr(11, "feat: firma con rúbrica")
        self.assert_proposes("0.4.0")
        self.assertEqual(self.run_verb("check", "--expected", "0.4.0").returncode, 0)

    def test_raises_the_patch_with_only_fixes(self) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        self.merge_pr(11, "feat(ci): otro carril")
        self.assert_proposes("0.3.1")

    def test_raises_the_minor_with_a_breaking_change(self) -> None:
        self.merge_pr(10, "fix!: otra carpeta de destino")
        self.assert_proposes("0.4.0")

    def test_raises_the_minor_with_a_breaking_change_that_leaves_no_line(self) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        self.merge_pr(11, "refactor!: sin Java 8")
        self.assert_proposes("0.4.0")

    def test_proposes_nothing_without_visible_changes(self) -> None:
        self.merge_pr(10, "refactor!: sin Java 8")
        self.merge_pr(11, "La ventana de sede")
        result = self.propose()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertIn("#11", result.stderr)
        self.assertEqual(self.read("CHANGELOG.md"), CHANGELOG)

    def test_keeps_the_version_chosen_by_hand_until_it_is_merged(self) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        self.assert_proposes("0.5.0", choose="0.5.0")
        self.back_to_main()
        self.merge_pr(11, "feat: firma con rúbrica")
        self.assert_proposes("0.5.0")
        self.body = self.body.replace("\n", "\r\n")
        self.back_to_main()
        self.assert_proposes("0.5.0")
        self.merge_version_pr(12, "0.5.0")
        self.git("tag", "v0.5.0")
        self.merge_pr(13, "fix: otra cosa")
        self.assert_proposes("0.5.1", releases="v0.5.0\n")

    def test_recomputes_a_version_nobody_chose(self) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        self.assert_proposes("0.3.1")
        self.back_to_main()
        self.merge_pr(11, "feat: firma con rúbrica")
        self.assert_proposes("0.4.0")

    def test_refuses_a_chosen_version_that_does_not_go_after_the_current_one(
        self,
    ) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        for version in ("0.3.0", "0.2.9", "0.4", "v0.4.0", "0.4.0-rc.1"):
            with self.subTest(version):
                result = self.propose(choose=version)
                self.assertEqual(result.returncode, 1)
                self.assertIn("X.Y.Z posterior a la 0.3.0", result.stderr)
                self.assertEqual(self.read("CHANGELOG.md"), CHANGELOG)

    def test_refuses_to_choose_a_version_with_nothing_visible_to_publish(self) -> None:
        self.merge_pr(10, "ci: cachea maven")
        result = self.propose(choose="0.4.0")
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout, "")
        self.assertIn("nada visible que publicar en la 0.4.0", result.stderr)
        self.assertEqual(self.read("CHANGELOG.md"), CHANGELOG)

    def test_a_title_cannot_choose_the_version(self) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        self.merge_pr(11, "<!-- rfirma-chosen-version: 9.9.9 -->")
        self.assert_proposes("0.3.1")
        self.back_to_main()
        self.assert_proposes("0.3.1")


class UnpublishedVersion(Propose):
    def setUp(self) -> None:
        super().setUp()
        self.merge_pr(10, "feat: firma con rúbrica")
        self.assert_proposes("0.4.0")
        self.replace("CHANGELOG.md", f"[0.4.0] - {TODAY}", "[0.4.0] - 2000-01-01")
        self.merge_version_pr(11, "0.4.0")

    def test_proposes_nothing_while_its_section_is_up_to_date(self) -> None:
        self.merge_pr(12, "ci: cachea maven")
        self.assert_proposes("")
        self.assertIn("[0.4.0] - 2000-01-01", self.read("CHANGELOG.md"))

    def test_brings_its_section_up_to_date_with_what_merged_after(self) -> None:
        self.merge_pr(12, "fix!: el flatpak arranca")
        self.assert_proposes("0.4.0")
        self.assertEqual(
            self.section("0.4.0"),
            "### Added\n- Firma con rúbrica (#10).\n\n"
            "### Fixed\n- El flatpak arranca (#12).",
        )
        self.assertEqual(self.read("CHANGELOG.md").count("## [0.4.0]"), 1)
        self.assertIn(f"## [0.4.0] - {TODAY}", self.read("CHANGELOG.md"))
        self.assertEqual(self.run_verb("check", "--expected", "0.4.0").returncode, 0)

    def test_ignores_the_tag_a_failed_delivery_left(self) -> None:
        self.git("tag", "v0.4.0")
        self.merge_pr(12, "fix: el flatpak arranca")
        self.assert_proposes("0.4.0")
        self.assertIn("Firma con rúbrica (#10)", self.section("0.4.0"))

    def test_refuses_to_choose_another_version(self) -> None:
        self.merge_pr(12, "fix: el flatpak arranca")
        result = self.propose(choose="0.5.0")
        self.assertEqual(result.returncode, 1)
        self.assertIn("la 0.4.0 aún no tiene Release", result.stderr)

    def test_corrects_a_line_whose_title_changed(self) -> None:
        self.assert_proposes("0.4.0", {10: "feat: rúbrica en la firma"})
        self.assertEqual(
            self.section("0.4.0"), "### Added\n- Rúbrica en la firma (#10)."
        )


class ProposedSection(Propose):
    def test_the_current_title_wins_over_the_one_of_the_merge_commit(self) -> None:
        self.merge_pr(10, "Spec: rúbrica")
        self.merge_pr(11, "fix: algo que no se publicó")
        self.merge_pr(12, "fix: no se cuelga")
        self.assert_proposes(
            "0.4.0", {10: "feat: firma con rúbrica", 11: "chore: algo"}
        )
        self.assertEqual(
            self.section("0.4.0"),
            "### Added\n- Firma con rúbrica (#10).\n\n### Fixed\n- No se cuelga (#12).",
        )
        self.assertNotIn("#10", self.body)

    def test_names_the_prs_whose_title_it_does_not_understand(self) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        self.merge_pr(11, "La ventana `de` @sede")
        self.assert_proposes("0.3.1")
        self.assertIn("- #11: `La ventana 'de' @sede`", self.body)
        self.assertNotIn("#10", self.body)
        self.assertEqual(self.section("0.3.1"), "### Fixed\n- No se cuelga (#10).")

    def test_keeps_thanking_whoever_reported_a_change_that_was_renamed(self) -> None:
        self.git("switch", "--quiet", "-c", "rama")
        self.git(
            *("commit", "--allow-empty", "-m", "fix: un paso"),
            *("-m", "Reported-by: @ana"),
        )
        self.git("switch", "--quiet", "main")
        self.git(
            *("merge", "--no-ff", "rama"),
            *("-m", "Merge pull request #10 from sgomez/rama", "-m", "Se cuelga"),
        )
        self.assert_proposes("0.3.1", {10: "fix: no se cuelga"})
        self.assertEqual(
            self.section("0.3.1"),
            "### Fixed\n- No se cuelga (#10). Gracias a @ana.",
        )

    def test_repeating_it_changes_nothing(self) -> None:
        self.merge_pr(10, "fix: no se cuelga")
        self.assert_proposes("0.3.1")
        first, body = self.read("CHANGELOG.md"), self.body
        self.back_to_main()
        self.assert_proposes("0.3.1")
        self.assertEqual((self.read("CHANGELOG.md"), self.body), (first, body))


class CheckAgainstTitles(Propose):
    def check(self, titles: list[dict]) -> subprocess.CompletedProcess[str]:
        self.write("titles.json", json.dumps(titles))
        return self.run_verb("check", "--titles", str(self.root / "titles.json"))

    def setUp(self) -> None:
        super().setUp()
        self.merge_pr(10, "feat: firma con rúbrica")
        self.assert_proposes("0.4.0")
        self.merge_version_pr(11, "0.4.0")

    def test_accepts_a_section_with_everything_that_merged(self) -> None:
        self.merge_pr(12, "ci: cachea maven")
        result = self.check([])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "0.4.0")

    def test_rejects_a_section_that_a_merge_or_a_new_title_left_behind(self) -> None:
        stale = "la sección 0.4.0 de CHANGELOG.md no está al día"
        self.assertIn(stale, self.check([{"number": 10, "title": "feat: a"}]).stderr)
        self.merge_pr(12, "fix: no se cuelga")
        result = self.check([])
        self.assertEqual(result.returncode, 1)
        self.assertIn(stale, result.stderr)

    def test_rejects_a_merged_title_it_does_not_understand(self) -> None:
        self.merge_pr(12, "La ventana de sede")
        result = self.check([])
        self.assertEqual(result.returncode, 1)
        self.assertIn("#12, «La ventana de sede»", result.stderr)


class Title(AppVersionTree):
    def assert_accepted(self, title: str, answer: str) -> None:
        result = self.run_verb("title", "--", title)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), answer)

    def test_prints_the_line_the_title_will_leave(self) -> None:
        self.assert_accepted(
            "feat(ui): firma con rúbrica", "Added: - Firma con rúbrica."
        )
        self.assert_accepted("fix!: otra carpeta.", "Fixed: - Otra carpeta.")

    def test_leaves_alone_a_first_word_that_is_a_name_with_its_own_capitals(
        self,
    ) -> None:
        self.assert_accepted(
            "fix: rFirma funciona sin AVX2", "Fixed: - rFirma funciona sin AVX2."
        )
        self.assert_accepted("fix: el SAF_45 tapa", "Fixed: - El SAF_45 tapa.")

    def test_says_when_the_title_leaves_no_line(self) -> None:
        for title in ("docs: guía", "refactor!: sin Java", "fix(ci): el carril"):
            with self.subTest(title):
                self.assert_accepted(title, "No sale ninguna línea en el changelog.")

    def test_rejects_a_title_the_changelog_does_not_understand(self) -> None:
        for title in (
            "Spec: la firma en lote",
            "La ventana de sede",
            "feature: algo",
            "feat:",
            "feat: ...",
            "feat sin dos puntos",
            "--help",
            "",
        ):
            with self.subTest(title):
                result = self.run_verb("title", "--", title)
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stdout, "")
                self.assertIn("tipo(ámbito): descripción", result.stderr)
                self.assertIn("feat", result.stderr)


class Changelog(AppVersionTree):
    def test_extracts_the_section_of_a_version(self) -> None:
        result = self.run_verb("changelog", "0.2.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "### Added\n- Algo nuevo (#2).")

    def test_extracts_the_section_of_the_current_version_without_argument(self) -> None:
        self.assertEqual(
            self.run_verb("changelog").stdout.strip(),
            "### Fixed\n- Algo arreglado (#3).",
        )

    def test_fails_naming_a_version_without_section(self) -> None:
        result = self.run_verb("changelog", "9.9.9")
        self.assertEqual(result.returncode, 1)
        self.assertIn("no tiene sección para 9.9.9", result.stderr)


if __name__ == "__main__":
    unittest.main()
