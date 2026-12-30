#!/usr/bin/env python3
"""La versión de la aplicación y su changelog, que sale de los títulos de las PR; no la de las herramientas fijadas."""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path

import tomllib

DEFAULT_ROOT = Path(__file__).resolve().parent.parent

TAURI_CONF = "rfirma-app/src-tauri/tauri.conf.json"
CARGO_TOML = "rfirma-app/src-tauri/Cargo.toml"
CARGO_LOCK = "rfirma-app/src-tauri/Cargo.lock"
METAINFO = "packaging/flatpak/me.sgomez.rfirma.metainfo.xml"
SOURCES_LOCK = "packaging/flatpak/sources.lock"
CHANGELOG = "CHANGELOG.md"
README = "README.md"

SEMVER = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?$")
SECTION_HEADING = re.compile(r"^## \[([^\]]+)\]", re.MULTILINE)
LOCK_ENTRY = re.compile(r'(\[\[package\]\]\nname = "rfirma"\nversion = ")([^"]+)(")')
METAINFO_RELEASE = re.compile(r'<release version="[^"]+" date="[^"]+">')

CATEGORY_BY_TYPE = {"feat": "Added", "perf": "Changed", "fix": "Fixed"}
SILENT_TYPES = ["build", "chore", "ci", "docs", "refactor", "revert", "style", "test"]
CATEGORY_ORDER = ["Added", "Changed", "Fixed"]
INTERNAL_SCOPES = {
    "agents",
    "ci",
    "conformance",
    "just",
    "pr",
    "probe",
    "site-driver",
    "suite",
    "test",
    "testbench",
}
FINAL_VERSION = re.compile(r"^(\d+)\.(\d+)\.(\d+)$")
MERGE_SUBJECT = re.compile(r"^Merge pull request #(\d+) from ")
SQUASH_SUBJECT = re.compile(r"^.* \(#(\d+)\)$")
CHOSEN_VERSION = re.compile(r"^<!-- rfirma-chosen-version: (\S+) -->\r?$", re.MULTILINE)
NO_VISIBLE_CHANGES = "Sin cambios visibles para quien usa rFirma."
CONVENTIONAL = re.compile(r"^(\w+)(?:\(([^)]+)\))?(!?): +(.*[^\s.])[\s.]*$")


class VersionError(Exception):
    pass


@dataclass(frozen=True)
class Title:
    kind: str
    scope: str | None
    breaking: bool
    description: str

    @property
    def category(self) -> str | None:
        return (
            None if self.scope in INTERNAL_SCOPES else CATEGORY_BY_TYPE.get(self.kind)
        )

    def line(self, reference: str = "") -> str:
        first_word = self.description.split()[0]
        is_a_name = any(letter.isupper() for letter in first_word[1:])
        initial = self.description[0] if is_a_name else self.description[0].upper()
        return f"- {initial}{self.description[1:]}{reference}."


def parse_title(title: str) -> Title | None:
    parsed = CONVENTIONAL.match(title.strip())
    if not parsed or parsed.group(1) not in [*CATEGORY_BY_TYPE, *SILENT_TYPES]:
        return None
    kind, scope, breaking, description = parsed.groups()
    return Title(kind, scope, bool(breaking), description)


@dataclass(frozen=True)
class Change:
    commit: str
    pr: int | None
    title: str

    @property
    def parsed(self) -> Title | None:
        return parse_title(self.title)

    @property
    def visible(self) -> bool:
        return self.parsed is not None and self.parsed.category is not None

    @property
    def raises_minor(self) -> bool:
        parsed = self.parsed
        if parsed is None or parsed.scope in INTERNAL_SCOPES:
            return False
        return parsed.kind == "feat" or parsed.breaking


def explain_title(title: str) -> str:
    parsed = parse_title(title)
    if parsed is None:
        raise VersionError(
            f"El changelog no entiende el título «{title}».\n"
            f"Se espera `tipo(ámbito): descripción`, con el ámbito opcional y `!` "
            f"delante de los dos puntos si el cambio es incompatible.\n"
            f"Salen en el changelog: {', '.join(CATEGORY_BY_TYPE)}. "
            f"No salen: {', '.join(SILENT_TYPES)}."
        )
    if parsed.category is None:
        return "No sale ninguna línea en el changelog."
    return f"{parsed.category}: {parsed.line()}"


def read(root: Path, relative: str) -> str:
    return (root / relative).read_text(encoding="utf-8")


def write(root: Path, relative: str, text: str) -> None:
    (root / relative).write_text(text, encoding="utf-8")


def cargo_version(root: Path) -> str:
    package = tomllib.loads(read(root, CARGO_TOML)).get("package", {})
    if "version" not in package:
        raise VersionError(f"{CARGO_TOML}: no hay version en [package]")
    return package["version"]


def cargo_lock_version(root: Path) -> str | None:
    match = LOCK_ENTRY.search(read(root, CARGO_LOCK))
    return match.group(2) if match else None


def changelog_versions(root: Path) -> list[str]:
    return SECTION_HEADING.findall(read(root, CHANGELOG))


def check(root: Path, expected: str | None = None) -> list[str]:
    version = cargo_version(root)
    failures: list[str] = []
    if expected is not None and expected.removeprefix("v") != version:
        failures.append(
            f"{CARGO_TOML} dice {version!r} y quien llama esperaba "
            f"{expected.removeprefix('v')!r}"
        )
    lock = cargo_lock_version(root)
    if lock != version:
        failures.append(f"{CARGO_LOCK} dice {lock!r} y {CARGO_TOML} dice {version!r}")
    newest = next(iter(changelog_versions(root)), None)
    if newest != version:
        failures.append(
            f"la sección más reciente de {CHANGELOG} es {newest!r} y "
            f"{CARGO_TOML} dice {version!r}"
        )
    conf = json.loads(read(root, TAURI_CONF))
    if "version" in conf:
        failures.append(f"{TAURI_CONF} declara `version`: la fuente es {CARGO_TOML}")
    failures += check_product_name(conf)
    failures += check_metainfo(root, version)
    failures += check_readme(root)
    if failures:
        failures.append(f"la fuente es {CARGO_TOML}: `just bump-version <versión>`")
    return failures


def check_product_name(conf: dict) -> list[str]:
    failures = []
    if conf.get("productName") != "rfirma":
        failures.append(
            f"{TAURI_CONF}: productName es {conf.get('productName')!r}; es el "
            f"identificador del binario y del paquete, `rfirma`"
        )
    for window in conf.get("app", {}).get("windows", []):
        if window.get("title") != "rFirma":
            failures.append(
                f"{TAURI_CONF}: el título de la ventana es {window.get('title')!r}; "
                f"lo lee la persona usuaria, `rFirma`"
            )
    return failures


def check_metainfo(root: Path, version: str) -> list[str]:
    tree = ET.fromstring(read(root, METAINFO))
    failures = []
    name = tree.find("name")
    shown = None if name is None else (name.text or "").strip()
    if shown != "rFirma":
        failures.append(f"{METAINFO}: <name> es {shown!r}; es prosa, `rFirma`")
    releases = tree.find("releases")
    release = None if releases is None else releases.find("release")
    if release is None:
        return [*failures, f"{METAINFO} no declara ninguna <release>"]
    if release.get("version") != version:
        failures.append(
            f"{METAINFO} publica la versión {release.get('version')!r} y "
            f"{CARGO_TOML} dice {version!r}"
        )
    if not release.get("date"):
        failures.append(f"{METAINFO}: la <release> no lleva `date`")
    details = [
        u.text or "" for u in release.findall("url") if u.get("type") == "details"
    ]
    if not any("CHANGELOG" in url for url in details):
        failures.append(
            f'{METAINFO}: la <release> no lleva <url type="details"> al CHANGELOG'
        )
    if release.find("description") is not None:
        failures.append(
            f"{METAINFO}: la <release> copia las notas en <description>; "
            f"se referencia el CHANGELOG, no se duplica"
        )
    return failures


def check_readme(root: Path) -> list[str]:
    readme = read(root, README)
    failures = []
    versioned = re.search(r"releases/download/[^)\s]+", readme)
    if versioned:
        failures.append(
            f"{README} enlaza a una descarga con versión dentro "
            f"({versioned.group(0)}); usa releases/latest/download/"
        )
    if "releases/latest/download/" not in readme:
        failures.append(f"{README} no enlaza a releases/latest/download/")
    return failures


def changelog_section(root: Path, version: str) -> str:
    changelog = read(root, CHANGELOG)
    headings = list(SECTION_HEADING.finditer(changelog))
    for index, heading in enumerate(headings):
        if heading.group(1) == version:
            body_start = changelog.index("\n", heading.end()) + 1
            end = (
                headings[index + 1].start()
                if index + 1 < len(headings)
                else len(changelog)
            )
            return changelog[body_start:end].strip()
    raise VersionError(f"{CHANGELOG} no tiene sección para {version}")


def git(root: Path, *args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(root), *args], check=True, capture_output=True, text=True
    ).stdout


def previous_tag(root: Path, version: str) -> str:
    try:
        return git(
            root,
            "describe",
            "--tags",
            "--abbrev=0",
            "--match",
            "v*",
            "--exclude",
            f"v{version}",
        ).strip()
    except subprocess.CalledProcessError as error:
        raise VersionError("no hay ninguna etiqueta v* de la que partir") from error


def change_of(commit: str, subject: str, body: str, titles: dict[int, str]) -> Change:
    merge = MERGE_SUBJECT.match(subject)
    if merge:
        merged_title = next((line for line in body.splitlines() if line.strip()), "")
        number = int(merge.group(1))
        return Change(commit, number, titles.get(number, merged_title))
    squash = SQUASH_SUBJECT.match(subject)
    if squash and int(squash.group(1)) in titles:
        number = int(squash.group(1))
        return Change(commit, number, titles[number])
    return Change(commit, None, subject)


def changes_since(root: Path, since: str, titles: dict[int, str]) -> list[Change]:
    log = git(
        root, "log", "--first-parent", "--format=%H%x1f%s%x1f%b%x1e", f"{since}..HEAD"
    )
    commits = [
        record.strip("\n").split("\x1f", 2)
        for record in log.split("\x1e")
        if record.strip()
    ]
    return [change_of(*commit, titles) for commit in reversed(commits)]


def not_understood(changes: list[Change]) -> list[Change]:
    return [
        change for change in changes if change.pr is not None and change.parsed is None
    ]


def credits(root: Path, commit: str) -> str:
    trailers = git(
        root,
        "log",
        "--reverse",
        "--format=%(trailers:key=Reported-by,valueonly)",
        commit,
        f"^{commit}^1",
    )
    names = list(dict.fromkeys(filter(None, map(str.strip, trailers.splitlines()))))
    if not names:
        return ""
    *others, last = names
    return (
        f" Gracias a {', '.join(others)} y {last}." if others else f" Gracias a {last}."
    )


def section_body(root: Path, changes: list[Change]) -> str:
    lines: dict[str, list[str]] = {category: [] for category in CATEGORY_ORDER}
    for change in changes:
        if change.visible:
            reference = "" if change.pr is None else f" (#{change.pr})"
            lines[change.parsed.category].append(
                change.parsed.line(reference) + credits(root, change.commit)
            )
    blocks = [
        f"### {category}\n" + "\n".join(lines[category])
        for category in CATEGORY_ORDER
        if lines[category]
    ]
    return "\n\n".join(blocks) or NO_VISIBLE_CHANGES


def with_changelog_section(changelog: str, section: str) -> str:
    first_heading = SECTION_HEADING.search(changelog)
    if first_heading is None:
        return changelog.rstrip("\n") + "\n\n" + section
    return (
        changelog[: first_heading.start()]
        + section
        + changelog[first_heading.start() :]
    )


def with_package_version(cargo_toml: str, version: str) -> str:
    lines = cargo_toml.splitlines(keepends=True)
    in_package = False
    for index, line in enumerate(lines):
        stripped = line.strip()
        if stripped.startswith("["):
            in_package = stripped == "[package]"
        elif in_package and re.match(r'version\s*=\s*"[^"]+"', stripped):
            lines[index] = f'version = "{version}"\n'
            return "".join(lines)
    raise VersionError(f"{CARGO_TOML}: no hay version en [package]")


def bump(root: Path, version: str, today: datetime.date, body: str) -> None:
    if not SEMVER.match(version):
        raise VersionError(f"la versión tiene que ser X.Y.Z o X.Y.Z-pre: {version}")
    if version in changelog_versions(root):
        raise VersionError(f"{CHANGELOG} ya tiene una sección para {version}")
    lock = read(root, CARGO_LOCK)
    if not LOCK_ENTRY.search(lock):
        raise VersionError(f"{CARGO_LOCK}: no hay entrada del paquete rfirma")
    metainfo = read(root, METAINFO)
    if not METAINFO_RELEASE.search(metainfo):
        raise VersionError(f"{METAINFO}: no hay <release> que sustituir")
    cargo_toml = with_package_version(read(root, CARGO_TOML), version)
    section = new_section(version, today, body)

    write(root, CHANGELOG, with_changelog_section(read(root, CHANGELOG), section))
    write(root, CARGO_TOML, cargo_toml)
    write(root, CARGO_LOCK, LOCK_ENTRY.sub(rf"\g<1>{version}\g<3>", lock, count=1))
    write_metainfo_release(root, metainfo, version, today)
    digest = hashlib.sha256((root / CARGO_LOCK).read_bytes()).hexdigest()
    write(root, SOURCES_LOCK, f"{digest}  {CARGO_LOCK}\n")


def new_section(version: str, today: datetime.date, body: str) -> str:
    return f"## [{version}] - {today.isoformat()}\n\n{body}\n\n"


def write_metainfo_release(
    root: Path, metainfo: str, version: str, today: datetime.date
) -> None:
    release = f'<release version="{version}" date="{today.isoformat()}">'
    write(root, METAINFO, METAINFO_RELEASE.sub(release, metainfo, count=1))


def refresh_section(root: Path, version: str, today: datetime.date, body: str) -> None:
    changelog = read(root, CHANGELOG)
    headings = list(SECTION_HEADING.finditer(changelog))
    if not headings or headings[0].group(1) != version:
        raise VersionError(f"{version} no es la sección más reciente de {CHANGELOG}")
    end = headings[1].start() if len(headings) > 1 else len(changelog)
    section = new_section(version, today, body)
    write(root, CHANGELOG, changelog[: headings[0].start()] + section + changelog[end:])
    write_metainfo_release(root, read(root, METAINFO), version, today)


def release_parts(version: str) -> tuple[int, ...] | None:
    parts = FINAL_VERSION.match(version)
    return tuple(map(int, parts.groups())) if parts else None


def goes_after(version: str, current: str) -> bool:
    parts = release_parts(version)
    return parts is not None and parts > (release_parts(current) or ())


def next_version(current: str, changes: list[Change]) -> str:
    parts = release_parts(current)
    if parts is None:
        raise VersionError(f"la versión actual, {current}, no es X.Y.Z")
    major, minor, patch = parts
    if any(change.raises_minor for change in changes):
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def chosen_version(current: str, asked: str, open_body: str) -> str | None:
    """La que se pide ahora o, si no, la que alguien eligió en la PR abierta."""
    if asked:
        if not goes_after(asked, current):
            raise VersionError(
                f"la versión elegida tiene que ser X.Y.Z posterior a la {current}: {asked}"
            )
        return asked
    kept = CHOSEN_VERSION.search(open_body)
    return kept.group(1) if kept and goes_after(kept.group(1), current) else None


def propose(
    root: Path,
    today: datetime.date,
    titles: dict[int, str],
    releases: list[str],
    asked: str,
    open_body: str,
) -> tuple[str | None, str]:
    """La versión de la PR que queda preparada en el árbol y su descripción, o `None` y por qué no hay."""
    current = cargo_version(root)
    if f"v{current}" not in releases:
        if asked not in ("", current):
            raise VersionError(
                f"la {current} aún no tiene Release: no se propone otra versión"
            )
        changes = changes_since(root, previous_tag(root, current), titles)
        body = section_body(root, changes)
        if body == changelog_section(root, current):
            return None, nothing_to_propose(changes)
        refresh_section(root, current, today, body)
        return current, pr_body(current, None, changes)

    chosen = chosen_version(current, asked, open_body)
    changes = changes_since(root, f"v{current}", titles)
    version = chosen or next_version(current, changes)
    if not any(change.visible for change in changes):
        if asked:
            raise VersionError(f"no hay nada visible que publicar en la {asked}")
        return None, nothing_to_propose(changes)
    bump(root, version, today, section_body(root, changes))
    return version, pr_body(version, chosen, changes)


def nothing_to_propose(changes: list[Change]) -> str:
    return "\n\n".join(
        ["No hay nada que llevar a una PR de versión.", *pending_notice(changes)]
    )


def pending_notice(changes: list[Change]) -> list[str]:
    pending = not_understood(changes)
    if not pending:
        return []
    return [
        "### Títulos por corregir",
        "El changelog no entiende el título de estas PR y no las anuncia:",
        "\n".join(
            f"- #{change.pr}: `{change.title.replace('`', chr(39))}`"
            for change in pending
        ),
    ]


def pr_body(version: str, chosen: str | None, changes: list[Change]) -> str:
    paragraphs = [
        (
            f"Al fusionarla, `main` lleva la versión {version} y su sección del "
            f"changelog. No publica nada: después, `just release` pone la etiqueta."
        ),
        (
            "La sección se rehace entera con cada push a `main` y al lanzar a mano el "
            "workflow «Version PR»: no la edites. Para corregir una línea, cambia el "
            "título de su PR; para quitarla, ponle un tipo que no sale, como `chore`."
        ),
    ]
    paragraphs += pending_notice(changes)
    if chosen:
        paragraphs += [
            (
                "La versión está elegida a mano y se mantiene hasta fusionar. Para volver "
                "a la propuesta, cierra esta PR y lanza el workflow."
            ),
            f"<!-- rfirma-chosen-version: {chosen} -->",
        ]
    return "\n\n".join(paragraphs) + "\n"


def read_titles(path: Path) -> dict[int, str]:
    listed = json.loads(path.read_text(encoding="utf-8"))
    return {pr["number"]: pr["title"] for pr in listed}


def check_section(root: Path, version: str, titles: dict[int, str]) -> list[str]:
    changes = changes_since(root, previous_tag(root, version), titles)
    failures = [
        f"el changelog no entiende el título de #{change.pr}, «{change.title}»"
        for change in not_understood(changes)
    ]
    if section_body(root, changes) != changelog_section(root, version):
        failures.append(
            f"la sección {version} de {CHANGELOG} no está al día: "
            f"lanza el workflow «Version PR» y fusiona su PR"
        )
    return failures


def parse_arguments(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="app_version.py", description=__doc__)
    parser.add_argument("--root", type=Path, default=DEFAULT_ROOT)
    verbs = parser.add_subparsers(dest="verb", required=True)
    bump_verb = verbs.add_parser("bump", help="sube la versión en todos sus sitios")
    bump_verb.add_argument("version")
    propose_verb = verbs.add_parser(
        "propose", help="prepara la PR de versión e imprime la versión si la hay"
    )
    propose_verb.add_argument(
        "--titles", type=Path, required=True, help="JSON con `number` y `title` por PR"
    )
    propose_verb.add_argument(
        "--releases",
        type=Path,
        required=True,
        help="una etiqueta con Release por línea, borradores incluidos",
    )
    propose_verb.add_argument(
        "--open-body",
        type=Path,
        required=True,
        help="la descripción de la PR de versión abierta, o vacío",
    )
    propose_verb.add_argument(
        "--body", type=Path, required=True, help="dónde escribir la descripción nueva"
    )
    propose_verb.add_argument(
        "--choose", default="", help="otra versión, en vez de la propuesta"
    )
    check_verb = verbs.add_parser("check", help="imprime la versión si todo cuadra")
    check_verb.add_argument(
        "--expected", help="la versión que tiene que tener el árbol"
    )
    check_verb.add_argument(
        "--titles",
        type=Path,
        help="exige además que la sección lleve todo lo fusionado con estos títulos",
    )
    changelog_verb = verbs.add_parser(
        "changelog", help="imprime la sección de una versión"
    )
    changelog_verb.add_argument("version", nargs="?")
    title_verb = verbs.add_parser(
        "title", help="dice qué línea del changelog sale del título de una PR"
    )
    title_verb.add_argument("title")
    return parser.parse_args(argv)


def run(arguments: argparse.Namespace) -> int:
    root = arguments.root
    today = datetime.datetime.now(datetime.UTC).date()
    if arguments.verb == "bump":
        changes = changes_since(root, previous_tag(root, arguments.version), {})
        bump(root, arguments.version, today, section_body(root, changes))
        print(f"versión {arguments.version} en todos sus sitios", file=sys.stderr)
        return report(root, check(root, arguments.version))
    if arguments.verb == "propose":
        version, message = propose(
            root,
            today,
            read_titles(arguments.titles),
            arguments.releases.read_text(encoding="utf-8").split(),
            arguments.choose,
            arguments.open_body.read_text(encoding="utf-8"),
        )
        print(message, file=sys.stderr)
        if version is None:
            return 0
        arguments.body.write_text(message, encoding="utf-8")
        return report(root, check(root, version))
    if arguments.verb == "changelog":
        print(changelog_section(root, arguments.version or cargo_version(root)))
        return 0
    if arguments.verb == "title":
        print(explain_title(arguments.title))
        return 0
    failures = check(root, arguments.expected)
    if arguments.titles and not failures:
        failures = check_section(
            root, cargo_version(root), read_titles(arguments.titles)
        )
    return report(root, failures)


def report(root: Path, failures: list[str]) -> int:
    if failures:
        print("la versión de la aplicación no cuadra:", file=sys.stderr)
        for failure in failures:
            print(f"  - {failure}", file=sys.stderr)
        return 1
    print(cargo_version(root))
    return 0


def main(argv: list[str]) -> int:
    try:
        return run(parse_arguments(argv))
    except VersionError as error:
        print(error, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
