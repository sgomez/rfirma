#!/usr/bin/env python3
"""PoC: signing rounds on the organiser's Google Drive. One link for everybody, and the link carries the key.

  poc.py crear contrato.pdf "Ana Ruiz" "Luis Gil"
  poc.py estado <mensaje>
  poc.py firmar <mensaje> [certificado.p12]    deduce quién eres por el certificado; si no puede, pregunta
  poc.py guardar <mensaje> [destino.pdf]       el PDF firmado, cuando están todas las firmas
  poc.py choque <mensaje>                      todos piden el lock a la vez y esperan su turno
  poc.py abandonar <mensaje>                   coge el lock y desaparece
  poc.py soltar <mensaje>                      coge el lock y lo suelta sin firmar
  poc.py cancelar <mensaje>                    borra la ronda del Drive (solo quien organiza)

<mensaje> es el enlace rfirma://ronda/<id>#<clave>, o el texto entero que lo contiene, o - para leerlo de la entrada.
El enlace seguido de :2 firma como la segunda persona, sin preguntar.
POC_TTL (al crear), POC_SETTLE y POC_PIN cambian la caducidad, la espera y lo que se tarda en firmar, en segundos.
Sin certificado, cada firmante usa uno de pruebas de la FNMT. POC_P12_PASSWORD es la clave del que se indique.
Only `crear` and `cancelar` use the Google account. Needs age, autofirma, openssl and pdfsig.
"""

import base64
import hashlib
import hmac
import json
import os
import random
import re
import secrets
import subprocess
import sys
import threading
import time
import unicodedata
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
LINK = r"rfirma://ronda/([\w-]{20,100})#([\w-]{22})(?![\w-])(?::(\d+))?"
CLOCK_MARGIN = 60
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


def bech32(prefix, data):
    letters = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
    bits = "".join(f"{byte:08b}" for byte in data)
    words = [int(bits[i : i + 5].ljust(5, "0"), 2) for i in range(0, len(bits), 5)]

    def polymod(values):
        check = 1
        for value in values:
            top, check = check >> 25, (check & 0x1FFFFFF) << 5 ^ value
            for i, term in enumerate(
                (0x3B6A57B2, 0x26508E6D, 0x1EA119FA, 0x3D4233DD, 0x2A1462B3)
            ):
                check ^= term if top >> i & 1 else 0
        return check

    head = [ord(c) >> 5 for c in prefix] + [0] + [ord(c) & 31 for c in prefix]
    check = polymod(head + words + [0] * 6) ^ 1
    words += [check >> 5 * (5 - i) & 31 for i in range(6)]
    return prefix + "1" + "".join(letters[word] for word in words)


def key_from(secret):
    """The age key of the round, derived from the 128 random bits that travel in the link."""
    seed = base64.urlsafe_b64decode(secret + "==")
    derived = hmac.new(b"rfirma-ronda-v1", seed, hashlib.sha256).digest()
    identity = bech32("age-secret-key-", derived).upper()
    recipient = subprocess.run(
        ["age-keygen", "-y"], input=identity, capture_output=True, text=True, check=True
    ).stdout.strip()
    return {"identity": identity, "recipient": recipient}


def new_secret():
    return base64.urlsafe_b64encode(secrets.token_bytes(16)).rstrip(b"=").decode()


def encrypt(key, content):
    return age(["-r", key["recipient"]], content) or fail("age no ha podido cifrar")


def decrypt(key, content):
    """None if it was not encrypted with this procedure's key."""
    return age(["-d"], content, key["identity"])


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

    def share_by_link(self, folder):
        return self.json(
            f"/drive/v3/files/{folder}/permissions",
            {"type": "anyone", "role": "reader"},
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


def create(pdf, *names):
    content = Path(pdf).read_bytes()
    if not content.startswith(b"%PDF"):
        fail(f"{pdf} no es un PDF")
    if len(names) > MAX_GUESTS:
        fail(f"como mucho {MAX_GUESTS} firmantes")
    if len({frozenset(words(name)) for name in names}) != len(names):
        fail("hay nombres repetidos")
    drive, secret = Drive(), new_secret()
    key = key_from(secret)
    # Google and whoever has the link can read folder and file names, so they say nothing about the document
    folder = drive.new_folder(f"rFirma · {time.strftime('%Y-%m-%d %H:%M:%S')}")

    def single_use(name):
        file_id = drive.create(folder, name, EMPTY, "application/octet-stream")
        return {"id": file_id, "upload_url": drive.upload_url(file_id)}

    try:
        drive.share_by_link(folder)
        first = single_use("lock-1")
        download(first["id"])
    except SystemExit as error:
        drive.call("DELETE", f"/drive/v3/files/{folder}")
        fail(f"esta cuenta no deja compartir por enlace; no se ha subido nada\n{error}")
    slot_names = [
        f"{kind}-{n}"
        for n in range(1, TURNS_PER_SIGNER * len(names) + 1)
        for kind in ("lock", "firma")
    ]
    with ThreadPoolExecutor(6) as pool:
        original = drive.create(
            folder, "original", encrypt(key, content), "application/octet-stream"
        )
        slots = [first, *pool.map(single_use, slot_names[1:])]
    sheet = {
        "name": Path(pdf).name,
        "original": original,
        "sha256": sha(content),
        "signers": names,
        "ttl": TTL,
        "turns": [
            {"lock": lock, "pdf": pdf_slot}
            for lock, pdf_slot in zip(slots[::2], slots[1::2])
        ],
    }
    invitation = drive.create(
        folder,
        "invitacion",
        encrypt(key, json.dumps(sheet, ensure_ascii=False).encode()),
        "application/octet-stream",
    )
    link = f"rfirma://ronda/{invitation}#{secret}"
    save_private(LOCAL / invitation / "ronda.json", {"folder": folder, "link": link})
    print(
        f"Mensaje para todos:\n\nTenemos que firmar «{sheet['name']}».\n"
        "1. En el ordenador, instala rFirma si no la tienes: https://rfirma.com\n"
        "2. Copia este mensaje entero y pégalo en rFirma, en «Firma conjunta».\n\n"
        f"{link}\n\nNo lo reenvíes: quien lo tenga puede leer el documento y firmar."
    )


def cancel_round(message):
    invitation = parse_link(message)[0]
    try:
        folder = json.loads((LOCAL / invitation / "ronda.json").read_text())["folder"]
    except OSError:
        fail("esta ronda no se creó en este equipo")
    Drive().call("DELETE", f"/drive/v3/files/{folder}")
    print("Borrada del Drive.")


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
    if status == 404:
        fail("la ronda no existe o se ha cancelado")
    fail(f"descarga sin cuenta fallida ({status}, {headers.get_content_type()})")


def parse_link(message):
    """Id, secret and optional signer number, from the link or from any text around it."""
    if message == "-":
        message = sys.stdin.read()
    # Mail programs may wrap the link or quote it with '>'
    unwrapped = re.sub(r"[\s>]+", "", message)
    found = re.search(LINK, message) or re.search(
        LINK.replace(r"(?![\w-])", ""), unwrapped
    )
    if not found:
        fail(
            "al enlace le falta un trozo; copia el mensaje entero"
            if "rfirma://" in message
            else "ahí no hay ningún enlace de rFirma"
        )
    return found.groups()


def open_link(message):
    invitation, secret, number = parse_link(message)
    key, content = key_from(secret), download(invitation)
    try:
        sheet = {**json.loads(decrypt(key, content) or b""), "key": key}
    except ValueError:
        fail("la clave del enlace no abre esta ronda; copia el mensaje entero")
    if number and not 1 <= int(number) <= len(sheet["signers"]):
        fail("no está en la lista de firmantes")
    return sheet, int(number) if number else None


def words(name):
    plain = unicodedata.normalize("NFD", name.upper())
    plain = "".join(c for c in plain if not unicodedata.combining(c))
    return re.findall(r"\w+", plain)


def holder_name(p12, password):
    pem = subprocess.run(
        ["openssl", "pkcs12", "-in", p12, "-passin", "env:P12_PASSWORD"]
        + ["-nokeys", "-clcerts", "-legacy"],
        capture_output=True,
        env={**os.environ, "P12_PASSWORD": password},
    ).stdout
    subject = subprocess.run(
        ["openssl", "x509", "-noout", "-subject"]
        + ["-nameopt", "multiline,utf8,-esc_msb"],
        input=pem,
        capture_output=True,
    ).stdout.decode()
    found = re.search(r"commonName += (.+)", subject)
    return found[1] if found else fail(f"no se puede abrir el certificado {p12}")


def match_signer(holder, signers, pending):
    """The only pending person whose every written word is in the certificate's name, or None."""
    owned = set(words(holder))
    found = [n for n in pending if set(words(signers[n - 1])) <= owned]
    return found[0] if len(found) == 1 else None


def who(sheet, p12):
    signers = sheet["signers"]
    if p12:
        done = read_state(sheet).signers
        pending = [n for n in range(1, len(signers) + 1) if n not in done]
        holder = holder_name(*p12)
        number = match_signer(holder, signers, pending)
        if number:
            print(f"Firmas como {signers[number - 1]} (certificado de {holder})")
            return number
    for index, label in enumerate(signers, 1):
        print(f"  {index}. {label}")
    answer = input("¿Quién eres? ")
    if not answer.isdigit() or not 1 <= int(answer) <= len(signers):
        fail("no está en la lista de firmantes")
    return int(answer)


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
    age_now = google_now() - lock["at"]
    expired = not -CLOCK_MARGIN <= age_now <= sheet["ttl"] * 1.1
    holder = None if expired or isinstance(pdf, bytes) else lock["signer"]
    return State(latest, signers, holder, lock, turn, burned)


def certificate(number):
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


def save(message, target=None):
    """Rebuilt from the encrypted copy: nobody uploads a readable PDF."""
    sheet, _ = open_link(message)
    state = read_state(sheet)
    if len(state.signers) < len(sheet["signers"]):
        fail(f"faltan firmas: {len(state.signers)} de {len(sheet['signers'])}")
    # The name comes from the invitation: never let it choose the folder
    default = f"{Path(Path(sheet['name']).name).stem}-firmado.pdf"
    target = Path(target or default)
    try:
        with target.open("xb") as file:
            file.write(state.latest)
    except FileExistsError:
        fail(f"{target} ya existe")
    print(f"Guardado en {target}: " + "; ".join(signatures(state.latest)))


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
        print("\nEstán todas las firmas: ya se puede guardar el PDF.")
    return state


def sign(link, p12=None, wait=False, before_lock=lambda: None, leave=None):
    """Takes the lock, waits and reads it back; only then signs. Returns True once the signature counts."""
    sheet, number = open_link(link)
    store = (Path(p12), os.environ.get("POC_P12_PASSWORD", "1234")) if p12 else None
    number = number or who(sheet, store)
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
        signed = pades(after.latest, *(store or certificate(number)))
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
                log("es la última firma; ya se puede guardar el PDF")
            return True
        log(f"la firma no cuenta (HTTP {status}), repite")


def collide(message):
    """Everyone asks for the same lock at once, then checks nobody was told a lie."""
    invitation, secret, _ = parse_link(message)
    links = [
        f"rfirma://ronda/{invitation}#{secret}:{number}"
        for number in range(1, len(open_link(message)[0]["signers"]) + 1)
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


def release(link):
    sign(link, leave="cancel")


COMMANDS = {
    "crear": (create, 2, None),
    "estado": (show_state, 1, 1),
    "firmar": (sign, 1, 2),
    "guardar": (save, 1, 2),
    "choque": (collide, 1, 1),
    "abandonar": (abandon, 1, 1),
    "soltar": (release, 1, 1),
    "cancelar": (cancel_round, 1, 1),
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
