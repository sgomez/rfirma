#!/usr/bin/env python3
"""Local stand-in for Drive. Arguments: burn|win|late (what a collision does; late: reported dead, stored 3 s later) and port."""

import itertools
import json
import re
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

LATE, BURN, PORT = (
    sys.argv[1] == "late",
    sys.argv[1] in ("burn", "late"),
    int(sys.argv[2]),
)
files, sessions, parents, public, deleted, lock = (
    {},
    {},
    {},
    set(),
    set(),
    threading.Lock(),
)
ids = itertools.count()


def is_public(file_id):
    if file_id in deleted:
        return False
    return file_id in public or any(
        is_public(parent) for parent in parents.get(file_id, [])
    )


class Handler(BaseHTTPRequestHandler):
    def reply(self, status, body=b"{}", mime="application/json", **headers):
        self.send_response(status)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(body)))
        for key, value in headers.items():
            self.send_header(key, value)
        self.end_headers()
        self.wfile.write(body)

    def body(self):
        return self.rfile.read(int(self.headers.get("Content-Length", 0)))

    def handle_any(self):
        url, body = urlsplit(self.path), self.body()
        query = parse_qs(url.query)
        authorized = self.headers.get("Authorization") == "Bearer fake"
        if url.path == "/uc":
            content = files.get(query["id"][0]) if is_public(query["id"][0]) else None
            return (
                self.reply(200, content, "application/octet-stream")
                if content is not None
                else self.reply(404)
            )
        if url.path == "/session":
            if self.headers.get("Authorization"):
                return self.reply(401)
            file_id = query["id"][0]
            with lock:
                state = sessions.get(file_id, "open")
                if self.headers.get("Content-Range") == "bytes */*":
                    return self.reply(
                        {"open": 308, "busy": 308, "used": 200, "dead": 400}[state]
                    )
                if state == "busy" and BURN:
                    sessions[file_id] = "dead"
                if state != "open":
                    return self.reply({"busy": 503, "used": 200, "dead": 400}[state])
                sessions[file_id] = "busy"
            time.sleep(0.05)
            with lock:
                if sessions[file_id] == "dead":
                    if LATE:
                        threading.Timer(3, files.__setitem__, (file_id, body)).start()
                    return self.reply(400)
                files[file_id], sessions[file_id] = body, "used"
            return self.reply(200)
        if not authorized:
            return self.reply(401)
        if self.command == "PATCH":
            return self.reply(
                200,
                Location=f"http://127.0.0.1:{PORT}/session?id={url.path.rsplit('/', 1)[1]}",
            )
        if self.command == "DELETE":
            target = url.path.rsplit("/", 1)[1]
            deleted.update({target, *(i for i, up in parents.items() if target in up)})
            return self.reply(204, b"")
        if url.path.endswith("/permissions"):
            if json.loads(body)["type"] == "anyone":
                public.add(url.path.split("/")[-2])
            return self.reply(200)
        if url.path.endswith("/about"):
            return self.reply(200, b'{"user": {"emailAddress": "owner@example.com"}}')
        if self.command == "GET":
            if "alt" in query:
                return self.reply(
                    200, files[url.path.rsplit("/", 1)[1]], "application/octet-stream"
                )
            return self.reply(
                200,
                json.dumps(
                    {
                        "files": [
                            {"id": i, "size": len(files[i])}
                            for i, up in parents.items()
                            if i in files
                            and re.search("'(.+)' in", query["q"][0])[1] in up
                        ]
                    }
                ).encode(),
            )
        multipart = query.get("uploadType") == ["multipart"]
        metadata = json.loads(
            re.search(rb"\r\n\r\n(\{.*?\})\r\n", body)[1] if multipart else body
        )
        file_id = f"file{next(ids):029d}"
        parents[file_id] = metadata.get("parents", [])
        if query.get("uploadType") == ["resumable"]:
            return self.reply(
                200, Location=f"http://127.0.0.1:{PORT}/session?id={file_id}"
            )
        files[file_id] = b""
        if url.path.startswith("/upload"):
            boundary = re.search("boundary=(.+)", self.headers["Content-Type"])[
                1
            ].encode()
            content = body.split(b"--" + boundary)[2].split(b"\r\n\r\n", 1)[1][:-2]
            files[file_id] = content
        self.reply(200, json.dumps({"id": file_id}).encode())

    do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = handle_any

    def log_message(self, *_):
        pass


ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
