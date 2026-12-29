#!/usr/bin/env python3
"""PoC: signing rounds on the organiser's Google Drive, with guests who have no account.

  poc.py crear contrato.pdf "Ana=ana@example.com" "Luis=luis@example.com"
  poc.py estado <firmar.rfirma>
  poc.py firmar <firmar.rfirma>                pregunta quién eres; o <firmar.rfirma>:2 para ir directo
  poc.py choque <firmar.rfirma>                todos piden el lock a la vez y esperan su turno
  poc.py abandonar <firmar.rfirma>             coge el lock y desaparece
  poc.py cancelar <firmar.rfirma>              coge el lock y lo suelta sin firmar
  poc.py borrar <firmar.rfirma>

El correo solo da acceso a esa cuenta de Google; no se envía nada. `crear` muestra un mensaje para cada invitado.
Quien no lleva correo es quien organiza.
POC_TTL (al crear), POC_SETTLE y POC_PIN cambian la caducidad, la espera y lo que se tarda en firmar, en segundos.
POC_P12 elige el certificado (clave en POC_P12_PASSWORD); sin él, cada firmante usa uno de pruebas de la FNMT.
Only `crear` and `borrar` use the Google account. Needs age, autofirma and pdfsig.
"""

import base64
import hashlib
import json
import os
import random
import re
import secrets
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import webbrowser
from collections import namedtuple
from concurrent.futures import ThreadPoolExecutor
from email.utils import parsedate_to_datetime
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory, TemporaryFile

CONFIG = Path.home() / ".config" / "rfirma-poc-drive"
CREDENTIALS = CONFIG / "credentials.json"
TOKEN = CONFIG / "token.json"
API = os.environ.get("POC_API", "https://www.googleapis.com")
DOWNLOAD = os.environ.get("POC_DOWNLOAD", "https://drive.google.com/uc")
SCOPE = "https://www.googleapis.com/auth/drive.file"
EMPTY = b"RFIRMA-POC-EMPTY\n"
TURNS_PER_SIGNER = 4
FINAL_ATTEMPTS = 3
MAX_GUESTS = 10
LOCAL = Path(
    os.environ.get("POC_LOCAL", Path(__file__).resolve().parent / "procedimientos")
)
TTL = float(os.environ.get("POC_TTL", 600))
SETTLE = float(os.environ.get("POC_SETTLE", 10))
PIN = float(os.environ.get("POC_PIN", 3))
KIT = (
    Path.home()
    / ".local/share/rfirma-test-certs/Claves RSA/AC FNMT Usuarios/Nuevos"
    / "Kit de certificados con datos del Organismo Supervisor"
)
OPEN, DEAD = object(), object()
CHECKED = {}
PDFS = {}  # uploaded PDFs never change, so each is downloaded once
CLOCK = {"offset": 0.0}  # Google's clock minus ours

State = namedtuple("State", "latest signers holder lock turn burned")


def http(method, url, body=None, headers=None):
    request = urllib.request.Request(
        url, data=body, method=method, headers=headers or {}
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            if response.headers["Date"]:
                CLOCK["offset"] = (
                    parsedate_to_datetime(response.headers["Date"]).timestamp()
                    - time.time()
                )
            return response.status, response.headers, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.headers, error.read()


def google_now():
    return time.time() + CLOCK["offset"]


def sha(content):
    return hashlib.sha256(content).hexdigest()


def age(arguments, content, identity=None):
    with TemporaryFile() as file:
        file.write((identity or "").encode())
        file.flush()
        file.seek(0)
        if identity:
            arguments = [*arguments, "-i", f"/dev/fd/{file.fileno()}"]
        done = subprocess.run(
            ["age", *arguments],
            input=content,
            capture_output=True,
            pass_fds=[file.fileno()],
        )
    return done.stdout if done.returncode == 0 else None


def new_key():
    text = subprocess.run(
        ["age-keygen"], capture_output=True, text=True, check=True
    ).stdout
    return {
        "identity": re.search("AGE-SECRET-KEY-.+", text)[0],
        "recipient": re.search("age1.+", text)[0],
    }


def encrypt(key, content):
    return age(["-r", key["recipient"]], content) or fail("age no ha podido cifrar")


def decrypt(key, content):
    """None if it was not encrypted with this procedure's key."""
    return age(["-d"], content, key["identity"])


def google_link(url, email):
    """Without authuser the browser uses its first Google account, which may not be the invited one."""
    return f"{url}{'&' if '?' in url else '?'}authuser={urllib.parse.quote(email, safe='')}"


def fail(message):
    sys.exit(f"ERROR: {message}")


# --- Organiser: uses the Google account ---


def save_private(path, data):
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with os.fdopen(
        os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w"
    ) as file:
        json.dump(data, file)


def request_token(client, fields):
    form = {
        "client_id": client["client_id"],
        "client_secret": client["client_secret"],
        **fields,
    }
    status, _, body = http(
        "POST", client["token_uri"], urllib.parse.urlencode(form).encode()
    )
    return json.loads(body) if status == 200 else None


def authorize(client):
    received = {}

    class Callback(BaseHTTPRequestHandler):
        def do_GET(self):
            query = urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query)
            if "state" in query:
                received.update({key: values[0] for key, values in query.items()})
            self.send_response(200)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.end_headers()
            self.wfile.write("Ya puedes cerrar esta pestaña.".encode())

        def log_message(self, *_):
            pass

    server = HTTPServer(("127.0.0.1", 0), Callback)
    redirect = f"http://127.0.0.1:{server.server_port}"
    verifier, state = secrets.token_urlsafe(64), secrets.token_urlsafe(16)
    challenge = (
        base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest())
        .rstrip(b"=")
        .decode()
    )
    url = (
        client["auth_uri"]
        + "?"
        + urllib.parse.urlencode(
            {
                "client_id": client["client_id"],
                "redirect_uri": redirect,
                "response_type": "code",
                "scope": SCOPE,
                "state": state,
                "code_challenge": challenge,
                "code_challenge_method": "S256",
                "access_type": "offline",
                "prompt": "consent",
            }
        )
    )
    print(f"Autoriza el acceso en el navegador. Si no se abre:\n{url}\n")
    webbrowser.open(url)
    while not received:
        server.handle_request()
    if received["state"] != state or "code" not in received:
        fail(f"autorización rechazada: {received.get('error', 'state incorrecto')}")
    token = request_token(
        client,
        {
            "code": received["code"],
            "code_verifier": verifier,
            "redirect_uri": redirect,
            "grant_type": "authorization_code",
        },
    )
    return token or fail("Google no ha dado el token")


def access_token():
    if "POC_TOKEN" in os.environ:
        return os.environ["POC_TOKEN"]
    if not CREDENTIALS.exists():
        fail(f"faltan las credenciales en {CREDENTIALS}")
    client = json.loads(CREDENTIALS.read_text()).get("installed")
    if not client:
        fail("las credenciales no son de «aplicación de escritorio»")
    if TOKEN.exists():
        refresh = json.loads(TOKEN.read_text())["refresh_token"]
        token = request_token(
            client, {"refresh_token": refresh, "grant_type": "refresh_token"}
        )
        if token:
            return token["access_token"]
    token = authorize(client)
    save_private(TOKEN, {"refresh_token": token["refresh_token"]})
    return token["access_token"]


class Drive:
    def __init__(self):
        self.auth = {"Authorization": f"Bearer {access_token()}"}

    def call(self, method, path, body=None, headers=None):
        status, response_headers, data = http(
            method, API + path, body, {**self.auth, **(headers or {})}
        )
        if status >= 300:
            fail(
                f"{method} {path.split('?')[0]} -> {status}\n{data.decode(errors='replace')[:800]}"
            )
        return response_headers, json.loads(data) if data else {}

    def json(self, path, payload):
        return self.call(
            "POST",
            path,
            json.dumps(payload).encode(),
            {"Content-Type": "application/json"},
        )[1]

    def new_folder(self, name, parent=None):
        metadata = {"name": name, "mimeType": "application/vnd.google-apps.folder"}
        return self.json(
            "/drive/v3/files", {**metadata, **({"parents": [parent]} if parent else {})}
        )["id"]

    def share(self, folder, email=None):
        if not email:
            return self.json(
                f"/drive/v3/files/{folder}/permissions",
                {"type": "anyone", "role": "reader"},
            )
        return self.json(
            f"/drive/v3/files/{folder}/permissions?sendNotificationEmail=false",
            {"type": "user", "role": "reader", "emailAddress": email},
        )

    def create(self, folder, name, content, mime="application/pdf"):
        boundary = secrets.token_hex(16)
        metadata = json.dumps({"name": name, "parents": [folder], "mimeType": mime})
        body = (
            (
                f"--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n"
                f"--{boundary}\r\nContent-Type: {mime}\r\n\r\n"
            ).encode()
            + content
            + f"\r\n--{boundary}--".encode()
        )
        return self.call(
            "POST",
            "/upload/drive/v3/files?uploadType=multipart",
            body,
            {"Content-Type": f"multipart/related; boundary={boundary}"},
        )[1]["id"]

    def upload_url(self, file_id):
        headers, _ = self.call(
            "PATCH",
            f"/upload/drive/v3/files/{file_id}?uploadType=resumable",
            b"{}",
            {
                "Content-Type": "application/json",
                "X-Upload-Content-Type": "application/pdf",
            },
        )
        return headers["Location"]

    def new_file_url(self, folder, name):
        """The file does not exist in the folder until somebody completes the upload."""
        metadata = json.dumps(
            {"name": name, "parents": [folder], "mimeType": "application/pdf"}
        ).encode()
        headers, _ = self.call(
            "POST",
            "/upload/drive/v3/files?uploadType=resumable",
            metadata,
            {
                "Content-Type": "application/json",
                "X-Upload-Content-Type": "application/pdf",
            },
        )
        return headers["Location"]


def create(pdf, *guests):
    content = Path(pdf).read_bytes()
    if not content.startswith(b"%PDF"):
        fail(f"{pdf} no es un PDF")
    people = [guest.partition("=")[::2] for guest in guests]
    labels, guest_emails = (
        [label for label, _ in people],
        [email for _, email in people if email],
    )
    if len(labels) > MAX_GUESTS:
        fail(f"como mucho {MAX_GUESTS} firmantes")
    drive, key = Drive(), new_key()
    owner = drive.call("GET", "/drive/v3/about?fields=user(emailAddress)")[1]["user"][
        "emailAddress"
    ]
    emails = [email or owner for _, email in people]
    folder = drive.new_folder(
        f"{Path(pdf).stem} · firmas {time.strftime('%Y-%m-%d %H:%M')}"
    )
    work = drive.new_folder("en curso (cifrado)", folder)
    drive.share(work)

    def single_use(name):
        file_id = drive.create(work, name, EMPTY, "application/octet-stream")
        return {"id": file_id, "upload_url": drive.upload_url(file_id)}

    names = [
        f"{kind}-{n}"
        for n in range(1, TURNS_PER_SIGNER * len(labels) + 1)
        for kind in ("lock", "firma")
    ]
    with ThreadPoolExecutor(6) as pool:
        original = drive.create(
            work, "original", encrypt(key, content), "application/octet-stream"
        )
        slots = list(pool.map(single_use, names))
    turns = [
        {"lock": lock, "pdf": pdf_slot}
        for lock, pdf_slot in zip(slots[::2], slots[1::2])
    ]
    final = [
        drive.new_file_url(folder, f"{Path(pdf).stem}-firmado.pdf")
        for _ in range(FINAL_ATTEMPTS)
    ]
    sheet = {
        "folder": folder,
        "key": key,
        "original": original,
        "sha256": sha(content),
        "signers": labels,
        "emails": emails,
        "ttl": TTL,
        "turns": turns,
        "final": final,
    }
    data = json.dumps(sheet, ensure_ascii=False).encode()
    sheet["invitation"] = drive.create(
        folder, "firmar.rfirma", data, "application/octet-stream"
    )
    for email in guest_emails:
        drive.share(folder, email)
    local = LOCAL / folder / "firmar.rfirma"
    save_private(local, sheet)
    print(f"Copia local: {local}")
    download_url = (
        f"https://drive.google.com/uc?export=download&id={sheet['invitation']}"
    )
    for label, email in people:
        if email:
            print(
                f"\nMensaje para {label}:\n\nTienes un documento para firmar. Descárgalo y ábrelo con rFirma:\n"
                f"{google_link(download_url, email)}"
            )


def delete(link):
    sheet, _ = open_link(link)
    Drive().call("DELETE", f"/drive/v3/files/{sheet['folder']}")
    print("Borrado del Drive.")


# --- Guest: never touches the Google account ---


def download(file_id):
    for attempt in range(6):
        query = urllib.parse.urlencode(
            {"id": file_id, "export": "download", "nocache": secrets.token_hex(4)}
        )
        status, headers, data = http("GET", f"{DOWNLOAD}?{query}")
        if status == 200 and headers.get_content_type() != "text/html":
            return data
        if status != 429 and status < 500:
            break
        time.sleep(2**attempt * random.uniform(0.5, 1))
    fail(f"descarga sin cuenta fallida ({status}, {headers.get_content_type()})")


def open_link(link, ask=False):
    path, number = re.fullmatch(r"(.+?)(?::(\d+))?", link).groups()
    try:
        sheet = json.loads(Path(path).read_bytes())
    except (OSError, ValueError):
        fail(f"no se puede abrir {path}")
    if not number and ask:
        for index, label in enumerate(sheet["signers"], 1):
            print(f"  {index}. {label} ({sheet['emails'][index - 1]})")
        number = input("¿Quién eres? ")
    if not number:
        return sheet, None
    if not number.isdigit() or not 1 <= int(number) <= len(sheet["signers"]):
        fail("no está en la lista de firmantes")
    return sheet, int(number)


def upload(slot, content, key):
    return http(
        "PUT",
        slot["upload_url"],
        encrypt(key, content),
        {"Content-Type": "application/octet-stream"},
    )[0]


def read_slot(slot):
    """Content of a single-use file, or OPEN if it can still be written, or DEAD if a collision burned it."""
    for _ in range(10):
        content = download(slot["id"])
        if content != EMPTY:
            return content
        status = http("PUT", slot["upload_url"], b"", {"Content-Range": "bytes */*"})[0]
        if status == 308:
            return OPEN
        if 400 <= status < 500 and status != 429:
            return DEAD
        time.sleep(1)
    fail("Drive no termina de mostrar un fichero ya subido")


def read_lock(content, key):
    try:
        lock = json.loads(decrypt(key, content) or b"")
        return lock if {"signer", "base", "at", "nonce"} <= lock.keys() else None
    except (ValueError, TypeError, AttributeError):
        return None


def read_pdf(slot, key):
    if slot["id"] not in PDFS:
        content = read_slot(slot)
        if content in (OPEN, DEAD):
            return content
        PDFS[slot["id"]] = decrypt(key, content) or b""
    return PDFS[slot["id"]]


def signatures(pdf):
    """Certificate names in signing order, or None unless every signature is intact and the last covers the whole file."""
    with TemporaryDirectory() as folder:
        path = Path(folder, "document.pdf")
        path.write_bytes(pdf)
        report = subprocess.run(
            ["pdfsig", "-nocert", path], capture_output=True, text=True
        ).stdout
    blocks = report.split("Signature #")[1:]
    if any(
        "Signature Validation: Signature is Valid." not in block for block in blocks
    ):
        return None
    if blocks and "Total document signed" not in blocks[-1].replace("Not total", ""):
        return None
    return [re.search("Common Name: (.+)", block)[1] for block in blocks]


def extends(pdf, base):
    """True if pdf is base, byte for byte, plus exactly one valid signature."""
    if not isinstance(pdf, bytes) or not pdf.startswith(base) or len(pdf) == len(base):
        return False
    pair = sha(pdf), sha(base)
    if pair not in CHECKED:
        before, after = signatures(base), signatures(pdf)
        CHECKED[pair] = after is not None and len(after) == len(before or []) + 1
    return CHECKED[pair]


def read_state(sheet):
    """Every reader reaches the same answer: a lock names the PDF it builds on, so the next lock settles
    whether the previous signature counts."""
    key = sheet["key"]
    if sheet["original"] not in PDFS:
        PDFS[sheet["original"]] = decrypt(key, download(sheet["original"])) or b""
    latest = PDFS[sheet["original"]]
    if sha(latest) != sheet["sha256"]:
        fail("el original ha cambiado")
    signers, held, turn, burned = [], None, None, False
    for index, slots in enumerate(sheet["turns"]):
        content = read_slot(slots["lock"])
        if content is OPEN:
            turn = index
            break
        burned = content is DEAD
        lock = None if burned else read_lock(content, key)
        if not lock:
            continue
        if lock["base"] != sha(latest):
            pdf = read_pdf(held[1], key) if held else None
            if not extends(pdf, latest) or lock["base"] != sha(pdf):
                continue
            latest = pdf
            signers.append(held[0]["signer"])
        held = lock, slots["pdf"]
    if not held:
        return State(latest, signers, None, None, turn, burned)
    lock, pdf = held[0], read_pdf(held[1], key)
    if extends(pdf, latest):
        return State(pdf, [*signers, lock["signer"]], None, None, turn, burned)
    expired = google_now() > lock["at"] + sheet["ttl"] * 1.1
    holder = None if expired or isinstance(pdf, bytes) else lock["signer"]
    return State(latest, signers, holder, lock, turn, burned)


def certificate(number):
    if "POC_P12" in os.environ:
        return Path(os.environ["POC_P12"]), os.environ.get("POC_P12_PASSWORD", "")
    kit = sorted(KIT.glob("ESPECIMEN*_*.p12"))
    return kit[(number - 1) % len(kit)] if kit else fail(
        f"no está el kit de la FNMT en {KIT}"
    ), "1234"


def pades(pdf, p12, password):
    """Appends one PAdES signature, keeping every previous byte. None if it fails."""
    with TemporaryDirectory() as folder:
        store, source, target = (
            Path(folder, name) for name in ("store.p12", "in.pdf", "out.pdf")
        )
        store.symlink_to(p12.resolve())
        source.write_bytes(pdf)
        access = ["-store", f"pkcs12:{store}", "-password", password]
        listing = subprocess.run(
            ["autofirma", "listaliases", *access], capture_output=True, text=True
        ).stdout
        aliases = [
            line.strip()
            for line in listing.splitlines()
            if line.strip() and "INFO" not in line and "Proxy" not in line
        ]
        if not aliases:
            return None
        subprocess.run(
            [
                "autofirma",
                "sign",
                "-i",
                source,
                "-o",
                target,
                *access,
                "-alias",
                aliases[-1],
                "-format",
                "pades",
                "-config",
                "alwaysCreateRevision=true",
            ],
            capture_output=True,
        )
        return target.read_bytes() if target.exists() else None


def session_status(url):
    return http("PUT", url, b"", {"Content-Range": "bytes */*"})[0]


def publish_final(sheet, pdf):
    """Whoever signs last leaves the readable PDF in the guests' folder; repeating it is harmless."""
    for url in sheet["final"]:
        status = session_status(url)
        if status == 308:
            http("PUT", url, pdf, {"Content-Type": "application/pdf"})
            status = session_status(url)
        if status in (200, 201):
            return True
    return False


def show_state(link):
    sheet, _ = open_link(link)
    state = read_state(sheet)
    used = len(sheet["turns"]) if state.turn is None else state.turn
    print(
        f"{len(state.signers)} de {len(sheet['signers'])} firmas, {len(state.latest)} bytes, "
        f"locks gastados: {used} de {len(sheet['turns'])}\n"
    )
    for number, label in enumerate(sheet["signers"], 1):
        mark = (
            "✔" if number in state.signers else "✎" if number == state.holder else "·"
        )
        print(f"  {mark} {label}")
    if len(state.signers) == len(sheet["signers"]):
        print("\nCertificados: " + "; ".join(signatures(state.latest)))
        done = publish_final(sheet, state.latest)
        print(
            "\nEl PDF firmado está en la carpeta."
            if done
            else "\nNo se ha podido dejar el PDF firmado en la carpeta."
        )
    return state


def sign(link, wait=False, before_lock=lambda: None, leave=None):
    """Takes the lock, waits and reads it back; only then signs. Returns True once the signature counts."""
    sheet, number = open_link(link, ask=True)
    label, started, checked = sheet["signers"][number - 1], time.time(), set()

    def log(message):
        print(f"  [{time.time() - started:5.1f}s] {label}: {message}", flush=True)

    while True:
        state = read_state(sheet)
        if number in state.signers:
            log("ya había firmado")
            return True
        if state.holder and state.holder != number:
            if not wait:
                log(
                    f"{sheet['signers'][state.holder - 1]} está firmando, prueba en unos minutos"
                )
                return False
            time.sleep(random.uniform(2, 6))
            continue
        if state.turn is None:
            fail("no quedan locks")
        if state.burned and state.turn not in checked:
            checked.add(state.turn)
            time.sleep(SETTLE)
            continue

        before_lock()
        lock = {
            "signer": number,
            "base": sha(state.latest),
            "at": google_now(),
            "nonce": secrets.token_hex(8),
        }
        status = upload(
            sheet["turns"][state.turn]["lock"], json.dumps(lock).encode(), sheet["key"]
        )
        time.sleep(SETTLE)
        after = read_state(sheet)
        if after.lock != lock:
            log(f"lock {state.turn + 1}: HTTP {status}, no es suyo")
            time.sleep(random.uniform(0.5, 4))
            continue
        log(f"lock {state.turn + 1}: HTTP {status}, es suyo; firma")
        pdf = sheet["turns"][state.turn]["pdf"]
        if leave:
            if leave == "cancel":
                upload(pdf, b"cancelado", sheet["key"])
            log(
                "suelta el lock"
                if leave == "cancel"
                else "desaparece con el lock cogido"
            )
            return False

        time.sleep(PIN)
        signed = pades(after.latest, *certificate(number))
        if not signed or not extends(signed, after.latest):
            upload(pdf, b"cancelado", sheet["key"])
            fail("no se ha podido firmar; lock liberado")
        if read_state(sheet).lock != lock or google_now() > lock["at"] + sheet["ttl"]:
            log("ha perdido el lock antes de subir, repite")
            continue
        status = upload(pdf, signed, sheet["key"])
        if google_now() > lock["at"] + sheet["ttl"]:
            time.sleep(SETTLE)
        final = read_state(sheet)
        if number in final.signers:
            log("FIRMADO")
            if len(final.signers) == len(sheet["signers"]):
                log(
                    "es la última firma; PDF final en la carpeta"
                    if publish_final(sheet, final.latest)
                    else "no ha podido dejar el PDF final"
                )
            folder = google_link(
                f"https://drive.google.com/drive/folders/{sheet['folder']}",
                sheet["emails"][number - 1],
            )
            log(f"el PDF firmado por todos estará en {folder}")
            return True
        log(f"la firma no cuenta (HTTP {status}), repite")


def collide(path):
    """Everyone asks for the same lock at once, then checks nobody was told a lie."""
    links = [
        f"{path}:{number}"
        for number in range(1, len(open_link(path)[0]["signers"]) + 1)
    ]
    barrier = threading.Barrier(len(links))

    def together():
        try:
            barrier.wait(timeout=90)
        except threading.BrokenBarrierError:
            pass

    def run(link):
        first = [together]
        return sign(
            link, wait=True, before_lock=lambda: first.pop()() if first else None
        )

    with ThreadPoolExecutor(len(links)) as pool:
        jobs = [pool.submit(run, link) for link in links]
    told = set()
    for link, job in zip(links, jobs):
        if job.exception():
            print(f"  FALLO: {job.exception()}")
        elif job.result():
            told.add(int(link.rpartition(":")[2]))
    counted = set(show_state(links[0]).signers)
    if told - counted:
        fail(f"se les dijo FIRMADO y no cuentan: {sorted(told - counted)}")
    if any(job.exception() for job in jobs):
        sys.exit(1)


def abandon(link):
    sign(link, leave="vanish")


def cancel(link):
    sign(link, leave="cancel")


COMMANDS = {
    "crear": (create, 2, None),
    "estado": (show_state, 1, 1),
    "firmar": (sign, 1, 1),
    "choque": (collide, 1, 1),
    "abandonar": (abandon, 1, 1),
    "cancelar": (cancel, 1, 1),
    "borrar": (delete, 1, 1),
}


def main():
    command, args = (sys.argv[1:2] or [""])[0], sys.argv[2:]
    if command not in COMMANDS:
        sys.exit(__doc__)
    run, least, most = COMMANDS[command]
    if len(args) < least or (most and len(args) > most):
        sys.exit(__doc__)
    run(*args)


if __name__ == "__main__":
    main()
