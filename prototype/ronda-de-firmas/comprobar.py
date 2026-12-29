#!/usr/bin/env python3
"""End-to-end checks of the prototype. With no arguments, against fake_drive.py; with --real, against Google Drive.

Cases: link, names, collision (everyone asks at once) and lifecycle (expiry, late signature), each in its own round.
CASOS=link,names chooses some; CONTRATO and FIRMANTES change the PDF and how many collide.
"""

import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.parse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
REAL = "--real" in sys.argv
CONTRACT = os.environ.get("CONTRATO", str(HERE / "contrato.pdf"))
SIGNERS = int(os.environ.get("FIRMANTES", 3))
CASES = [name for name in os.environ.get("CASOS", "").split(",") if name]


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


def new_round(poc, *names):
    output = io.StringIO()
    started = time.time()
    with contextlib.redirect_stdout(output):
        poc.create(CONTRACT, *names)
    print(f"crear: {time.time() - started:.1f}s", flush=True)
    return output.getvalue()


def anonymous(poc, file_id):
    query = urllib.parse.urlencode({"id": file_id, "export": "download"})
    status, headers, body = poc.http("GET", f"{poc.DOWNLOAD}?{query}")
    return body if status == 200 and headers.get_content_type() != "text/html" else None


def refused(action, *arguments):
    try:
        action(*arguments)
    except SystemExit as error:
        return str(error)
    raise AssertionError(f"{action.__name__} no debía funcionar")


def cancel_and_check(poc, message, sheet):
    """Once cancelled nothing can be read, and nothing written to a left-over upload URL shows up."""
    poc.cancel_round(message)
    started = time.time()
    ids = [poc.parse_link(message)[0], sheet["original"]]
    while any(anonymous(poc, file_id) is not None for file_id in ids):
        assert time.time() - started < 120, "sigue legible tras cancelar"
        time.sleep(3)
    print(f"ilegible {time.time() - started:.0f}s después de cancelar", flush=True)
    status = poc.upload(sheet["turns"][-1]["lock"], b"tarde", sheet["key"])
    print(f"subir tras cancelar: HTTP {status}", flush=True)
    assert anonymous(poc, sheet["turns"][-1]["lock"]["id"]) is None
    assert "cancelado" in refused(poc.open_link, message)


def link(poc):
    """The link alone opens the round, and without its key nothing can be read."""
    message = new_round(poc, "Marta", "Ana")
    invitation, secret, _ = poc.parse_link(message)
    sheet, _ = poc.open_link(message)
    url = f"rfirma://ronda/{invitation}#{secret}"
    quoted = message.replace(url, f"> {url[:40]}\n> {url[40:]}")
    assert poc.parse_link(quoted)[:2] == (invitation, secret)
    assert "falta un trozo" in refused(poc.parse_link, url[:-1])
    other = f"rfirma://ronda/{invitation}#{poc.new_secret()}"
    assert "no abre" in refused(poc.open_link, other)
    for file_id in (invitation, sheet["original"]):
        content = anonymous(poc, file_id)
        assert content.startswith(b"age-encryption.org/v1")
        assert b"%PDF" not in content and b"Marta" not in content
    with ThreadPoolExecutor(10) as pool:
        reads = list(pool.map(lambda _: anonymous(poc, sheet["original"]), range(30)))
    print(f"30 descargas, 10 a la vez: {sum(r is not None for r in reads)} bien")
    cancel_and_check(poc, message, sheet)


def names(poc):
    """Certificates tell who is signing, in any order; saving rebuilds the PDF from the encrypted copy."""
    message = new_round(poc, "Nomtres Especimentres", "Nomdos", "Especimen Uño")
    sheet, _ = poc.open_link(message)
    kit = {path.name.split("_")[0]: path for path in poc.KIT.glob("ESPECIMEN*_*.p12")}
    assert "faltan firmas" in refused(poc.save, message)
    assert poc.sign(message, kit["ESPECIMEN"])
    assert poc.sign(message, kit["ESPECIMENTRES"])
    assert poc.read_state(sheet).signers == [3, 1]
    assert poc.match_signer("ANA RUIZ GIL", ["Ana Ruiz", "Ana Gil"], [1, 2]) is None
    assert poc.sign(f"{link_of(poc, message)}:2")
    with tempfile.TemporaryDirectory() as folder:
        target = Path(folder, "final.pdf")
        poc.save(message, target)
        assert len(poc.signatures(target.read_bytes())) == 3
        assert "ya existe" in refused(poc.save, message, target)
    cancel_and_check(poc, message, sheet)


def link_of(poc, message):
    invitation, secret, _ = poc.parse_link(message)
    return f"rfirma://ronda/{invitation}#{secret}"


def collision(poc):
    message = new_round(poc, *["Marta", "Ana", "Luis", "Eva", "Juan"][:SIGNERS])
    sheet, _ = poc.open_link(message)
    poc.collide(message)
    for slots in sheet["turns"]:
        for slot in slots.values():
            content = anonymous(poc, slot["id"])
            assert content == poc.EMPTY or content.startswith(b"age-encryption.org/v1")
    assert len(poc.read_state(sheet).signers) == SIGNERS
    poc.cancel_round(message)


def lifecycle(poc):
    message = new_round(poc, "Ana", "Luis")
    ana, luis = (f"{link_of(poc, message)}:{n}" for n in (1, 2))
    sheet, _ = poc.open_link(message)
    original = poc.read_state(sheet).latest
    future = {"signer": 1, "base": poc.sha(original), "nonce": "x"}
    future["at"] = poc.google_now() + 86400
    poc.upload(sheet["turns"][0]["lock"], json.dumps(future).encode(), sheet["key"])
    assert poc.read_state(sheet).holder is None, "una reserva futura bloquea"
    poc.release(luis)
    assert poc.read_state(sheet).holder is None, "soltar no suelta el lock"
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
    poc.cancel_round(message)


def main():
    if "--case" in sys.argv:
        case, mode, port, ttl = sys.argv[sys.argv.index("--case") + 1 :][:4]
        server = None if REAL else start_fake(mode, port, ttl)
        try:
            if REAL:
                os.environ.setdefault("POC_TTL", "40" if case == "lifecycle" else "600")
            import poc

            globals()[case](poc)
        finally:
            if server:
                server.terminate()
        return
    cases = [
        ("link", "win", 9301, 600),
        ("names", "win", 9302, 600),
        ("collision", "win", 9303, 600),
        ("collision", "burn", 9304, 600),
        ("collision", "late", 9305, 600),
        ("lifecycle", "win", 9306, 15),
    ]
    if REAL:
        cases = [
            (name, "real", 0, 0) for name in ("link", "names", "collision", "lifecycle")
        ]
    cases = [case for case in cases if not CASES or case[0] in CASES]
    extra = ["--real"] if REAL else []
    logs = Path(tempfile.mkdtemp())
    runs = []
    for case in cases:
        with open(logs / f"{case[0]}-{case[1]}.log", "w") as log:
            command = [sys.executable, "-u", __file__, *extra, "--case"]
            run = subprocess.Popen(
                [*command, *map(str, case)],
                stdin=subprocess.DEVNULL,
                stdout=log,
                stderr=subprocess.STDOUT,
            )
        runs.append((case, run))
    failed = [case for case, run in runs if run.wait() != 0]
    print(f"Registros: {logs}")
    for case, _ in runs:
        print(f"{'FALLA' if case in failed else 'OK':6}{case[0]} ({case[1]})")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
