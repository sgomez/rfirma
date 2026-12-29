#!/usr/bin/env python3
"""End-to-end checks of the prototype. With no arguments, against fake_drive.py; with --real, against Google Drive.

Runs a collision (everyone asks at once) and the lifecycle (cancel, expiry, late signature), each in its own procedure.
"""

import contextlib
import io
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.parse
from pathlib import Path

HERE = Path(__file__).resolve().parent
REAL = "--real" in sys.argv
CONTRACT = str(HERE / "contrato.pdf")


def start_fake(mode, port, ttl):
    server = subprocess.Popen([sys.executable, HERE / "fake_drive.py", mode, str(port)])
    time.sleep(0.7)
    base = f"http://127.0.0.1:{port}"
    os.environ.update(
        POC_API=base,
        POC_DOWNLOAD=f"{base}/uc",
        POC_TOKEN="fake",
        POC_SETTLE="1",
        POC_PIN="0",
        POC_TTL=str(ttl),
        POC_LOCAL=tempfile.mkdtemp(),
    )
    return server


def new_procedure(poc, *people):
    output = io.StringIO()
    with contextlib.redirect_stdout(output):
        poc.create(CONTRACT, *people)
    return re.search(r"Copia local: (.+)", output.getvalue())[1]


def anonymous(poc, file_id):
    query = urllib.parse.urlencode({"id": file_id, "export": "download"})
    status, headers, body = poc.http("GET", f"{poc.DOWNLOAD}?{query}")
    return body if status == 200 and headers.get_content_type() != "text/html" else None


def collision(poc):
    path = new_procedure(poc, "Marta", "Ana", "Luis")
    sheet, _ = poc.open_link(path)
    assert anonymous(poc, sheet["invitation"]) is None, (
        "la invitación se abre sin cuenta"
    )
    original = anonymous(poc, sheet["original"])
    assert (
        original.startswith(b"age-encryption.org/v1")
        and poc.decrypt(poc.new_key(), original) is None
    )
    poc.collide(path)
    for slots in sheet["turns"]:
        for slot in slots.values():
            content = anonymous(poc, slot["id"])
            assert content == poc.EMPTY or content.startswith(b"age-encryption.org/v1")
    assert len(poc.read_state(sheet).signers) == 3
    poc.delete(path)


def lifecycle(poc):
    path = new_procedure(poc, "Ana", "Luis")
    ana, luis = f"{path}:1", f"{path}:2"
    sheet, _ = poc.open_link(path)
    original = poc.read_state(sheet).latest
    poc.cancel(luis)
    assert poc.read_state(sheet).holder is None, "cancelar no suelta el lock"
    poc.abandon(ana)
    assert poc.sign(luis) is False, "Luis firma con el lock de Ana"
    time.sleep(poc.TTL * 1.1 + 1)
    poc.abandon(luis)
    late = (
        max(
            n
            for n, slots in enumerate(sheet["turns"])
            if poc.read_slot(slots["lock"]) is not poc.OPEN
        )
        - 1
    )
    poc.upload(
        sheet["turns"][late]["pdf"],
        poc.pades(original, *poc.certificate(1)),
        sheet["key"],
    )
    state = poc.read_state(sheet)
    assert not state.signers and state.holder == 2 and state.latest == original, (
        "cuenta una firma tardía"
    )
    poc.sign(luis)
    poc.sign(ana)
    assert poc.read_state(sheet).signers == [2, 1]
    poc.delete(path)


def main():
    if "--case" in sys.argv:
        case, mode, port, ttl = sys.argv[sys.argv.index("--case") + 1 :][:4]
        server = None if REAL else start_fake(mode, port, ttl)
        try:
            if REAL:
                os.environ.setdefault("POC_TTL", "40" if case == "lifecycle" else "600")
            import poc

            {"collision": collision, "lifecycle": lifecycle}[case](poc)
        finally:
            if server:
                server.terminate()
        return
    cases = (
        [("collision", "real", 0, 600), ("lifecycle", "real", 0, 40)]
        if REAL
        else [
            ("collision", "win", 9301, 600),
            ("collision", "burn", 9302, 600),
            ("collision", "late", 9303, 600),
            ("lifecycle", "win", 9304, 15),
        ]
    )
    extra = ["--real"] if REAL else []
    runs = [
        (
            case,
            subprocess.Popen(
                [sys.executable, __file__, *extra, "--case", *map(str, case)],
                stdout=subprocess.DEVNULL,
            ),
        )
        for case in cases
    ]
    failed = [case for case, run in runs if run.wait() != 0]
    for case, _ in runs:
        print(f"{'FALLA' if case in failed else 'OK':6}{case[0]} ({case[1]})")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
