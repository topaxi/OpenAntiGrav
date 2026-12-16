#!/usr/bin/env python3
"""`apply-ghidra-names.py` and `audit-ghidra-names.py` against a stand-in bridge.

A stub HTTP server on a free localhost port answers the ghidra-mcp 7 endpoints
the two scripts use (`docs/ghidra/workflow.md`, "Bridge quirks") with the reply
shapes measured on a live 7.2.0 server, records every request, and refuses what
the real one refuses: a `program` that is not in the query string, an unknown
program, a name with invalid characters, a label that already exists. It writes
nothing outside memory and never touches a real Ghidra.

Run by `just check-ghidra-names-scripts`; `selftest` is the only mode.
"""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import sys
import threading
import unittest
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import oag_tmp  # noqa: E402

HERE = Path(__file__).resolve().parent


def load(name: str):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


apply_names = load("apply-ghidra-names")
audit_names = load("audit-ghidra-names")

PROGRAM = "/pulse/BOOT-psp-pulse-usa.BIN"
OTHER = "/pulse/BOOT-psp-pulse-eu.BIN"


class Stub:
    """Two programs both displayed as `BOOT.BIN`, like the real project's."""

    def __init__(self) -> None:
        self.requests: list[dict] = []
        self.functions = {PROGRAM: self._fresh(), OTHER: self._fresh()}
        self.labels: dict[str, dict[str, str]] = {PROGRAM: {}, OTHER: {}}
        self.saved: list[str] = []

    @staticmethod
    def _fresh() -> dict[int, dict]:
        return {
            0x1000: {"name": "FUN_00001000", "end": 0x1010},
            0x2000: {"name": "FUN_00002000", "end": 0x2010},
            0x3000: {"name": "Game_Old", "end": 0x3010},
            0x4000: {"name": "Stray_Name", "end": 0x4010},
        }

    def writes(self) -> list[dict]:
        return [r for r in self.requests if r["path"] in WRITE_PATHS]

    def containing(self, program: str, addr: int):
        for entry, fn in self.functions[program].items():
            if entry <= addr < fn["end"]:
                return entry, fn
        return None, None

    def handle(self, method: str, path: str, query: dict, body: dict) -> dict:
        self.requests.append({"method": method, "path": path, "query": query, "body": body})
        if path == "/list_open_programs":
            return {
                "programs": [{"name": "BOOT.BIN", "path": p, "is_current": False} for p in self.functions],
                "count": len(self.functions),
            }
        program = query.get("program")
        if program is None:
            return {"error": "Multiple programs open; 'program' is required. Open programs: BOOT.BIN, BOOT.BIN"}
        if program not in self.functions:
            return {"error": f"Program not found: {program} Available programs: BOOT.BIN, BOOT.BIN"}
        fns = self.functions[program]
        if path == "/get_metadata":
            return {"program_name": "BOOT.BIN", "executable_path": f"/disc{program}"}
        if path == "/find_functions":
            ordered = sorted(fns.items())
            offset, limit = int(query.get("offset", 0)), int(query.get("limit", 100))
            page = [
                {"name": f["name"], "address": f"{a:08x}", "xref_count": 0}
                for a, f in ordered[offset : offset + limit]
            ]
            return {"functions": page, "count": len(page), "offset": offset, "limit": limit, "total": len(ordered)}
        if path == "/get_functions":
            entry, fn = self.containing(program, int(query["function"], 16))
            if fn is None:
                return {"error": f"Function not found: '{query['function']}' (no function at or containing that address, and no function has that name)"}
            return {"name": fn["name"], "resolved_function": {"name": fn["name"], "address": f"{entry:08x}"}}
        if path == "/rename_function":
            entry, fn = self.containing(program, int(body["old_name"], 16))
            if fn is None:
                return {"error": f"Function not found: '{body['old_name']}'"}
            if " " in body["new_name"]:
                return {"error": f"Rename failed: Symbol name contains invalid characters: {body['new_name']}"}
            fn["name"] = body["new_name"]
            return {
                "status": "success",
                "warnings": ["Function name is not PascalCase"],
                "resolved_function": {"name": fn["name"], "address": f"{entry:08x}"},
            }
        if path == "/create_function":
            addr = int(body["address"], 16)
            fns[addr] = {"name": body["name"], "end": addr + 8}
            return {"success": True, "function_name": body["name"]}
        if path == "/create_label":
            if body["address"] in self.labels[program]:
                return {"error": f"Label '{body['name']}' already exists at address {body['address']}"}
            self.labels[program][body["address"]] = body["name"]
            return {"status": "success", "message": f"Created label '{body['name']}'"}
        if path == "/save_program":
            self.saved.append(program)
            return {"success": True, "saved": True}
        return {"error": f"unknown endpoint {path}"}


WRITE_PATHS = {"/rename_function", "/create_function", "/create_label", "/save_program"}


@contextlib.contextmanager
def serve(stub: Stub):
    class Handler(BaseHTTPRequestHandler):
        def _answer(self, method: str) -> None:
            parsed = urllib.parse.urlsplit(self.path)
            query = dict(urllib.parse.parse_qsl(parsed.query))
            length = int(self.headers.get("Content-Length") or 0)
            body = json.loads(self.rfile.read(length)) if length else {}
            payload = json.dumps(stub.handle(method, parsed.path, query, body)).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)

        def do_GET(self) -> None:
            self._answer("GET")

        def do_POST(self) -> None:
            self._answer("POST")

        def log_message(self, *args) -> None:
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_address[1]}"
    finally:
        server.shutdown()
        server.server_close()


class Args:
    dry_run = False
    no_save = False
    wait = 0.0

    def __init__(self, url: str) -> None:
        self.url = url


def run(fn, *args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        rc = fn(*args)
    return rc, out.getvalue() + err.getvalue()


class ApplyTests(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = oag_tmp.temp_root() / "ghidra-names-scripts"
        self._tmp.mkdir(exist_ok=True)

    def table(self, rows: list[str]) -> Path:
        path = self._tmp / "names.tsv"
        path.write_text("".join(r + "\n" for r in rows))
        return path

    def apply(self, stub: Stub, rows: list[str], program: str = PROGRAM, **flags):
        with serve(stub) as url:
            args = Args(url)
            for k, v in flags.items():
                setattr(args, k, v)
            return run(apply_names.apply_group, [self.table(rows)], program, args)

    def test_request_shape_of_every_endpoint(self) -> None:
        stub = Stub()
        rc, out = self.apply(
            stub,
            [
                "0x1000\tfunction\tGame_Update\t90\t-",
                "0x9000\tfunction\tGame_Missing\t75\t-",
                "0x8000\tdata\tg_table\t90\t-",
            ],
        )
        self.assertEqual(rc, 0, out)
        for req in stub.requests:
            if req["path"] != "/list_open_programs":
                self.assertEqual(req["query"].get("program"), PROGRAM, req)
            self.assertNotIn("program", req["body"], req)
        by_path = {r["path"]: r for r in stub.requests if r["path"] in WRITE_PATHS}
        self.assertEqual(by_path["/rename_function"]["method"], "POST")
        self.assertEqual(by_path["/rename_function"]["body"], {"old_name": "0x1000", "new_name": "Game_Update"})
        self.assertEqual(by_path["/create_function"]["body"], {"address": "0x9000", "name": "Game_Missing"})
        self.assertEqual(by_path["/create_label"]["body"], {"address": "0x8000", "name": "g_table"})
        self.assertEqual(by_path["/save_program"]["method"], "GET")
        self.assertEqual(stub.saved, [PROGRAM])
        self.assertEqual(stub.functions[PROGRAM][0x1000]["name"], "Game_Update")
        self.assertEqual(stub.functions[PROGRAM][0x9000]["name"], "Game_Missing")
        self.assertEqual(stub.functions[OTHER][0x1000]["name"], "FUN_00001000")

    def test_low_confidence_gets_q_and_below_fifty_is_skipped(self) -> None:
        stub = Stub()
        rc, _ = self.apply(stub, ["0x1000\tfunction\tGame_Guess\t60\t-", "0x2000\tfunction\tGame_Wild\t40\t-"])
        self.assertEqual(rc, 0)
        self.assertEqual(stub.functions[PROGRAM][0x1000]["name"], "Game_Guess_q")
        self.assertEqual(stub.functions[PROGRAM][0x2000]["name"], "FUN_00002000")

    def test_refused_rename_fails_the_run_and_skips_the_save(self) -> None:
        stub = Stub()
        rc, out = self.apply(stub, ["0x1000\tfunction\tbad name\t90\t-", "0x2000\tfunction\tGame_Fine\t90\t-"])
        self.assertEqual(rc, 1)
        self.assertIn("1 applied, 0 skipped, 1 failed", out)
        self.assertIn("FAIL  0x1000", out)
        self.assertEqual(stub.saved, [])

    def test_address_inside_a_function_is_refused_not_renamed(self) -> None:
        stub = Stub()
        rc, out = self.apply(stub, ["0x1004\tfunction\tGame_Inner\t90\t-"])
        self.assertEqual(rc, 1)
        self.assertIn("inside the function at 00001000", out)
        self.assertEqual([r for r in stub.writes() if r["path"] != "/save_program"], [])
        self.assertEqual(stub.functions[PROGRAM][0x1000]["name"], "FUN_00001000")

    def test_data_label_second_run_counts_as_applied(self) -> None:
        stub = Stub()
        row = ["0x8000\tdata\tg_table\t90\t-"]
        self.assertEqual(self.apply(stub, row)[0], 0)
        rc, out = self.apply(stub, row)
        self.assertEqual(rc, 0, out)
        self.assertEqual(stub.labels[PROGRAM], {"0x8000": "g_table"})

    def test_program_not_open_refuses_before_any_write(self) -> None:
        stub = Stub()
        rc, out = self.apply(stub, ["0x1000\tfunction\tGame_Update\t90\t-"], program="/pulse/NOT-OPEN.BIN")
        self.assertEqual(rc, 1)
        self.assertIn("never appeared", out)
        self.assertEqual(stub.writes(), [])

    def test_program_in_body_only_is_not_accepted_by_the_bridge(self) -> None:
        stub = Stub()
        with serve(stub) as url:
            raw = apply_names.Bridge(url, "")
            reply = json.loads(raw.post("rename_function", old_name="0x1000", new_name="Game_Update", program=PROGRAM))
        self.assertIn("'program' is required", reply["error"])
        self.assertEqual(stub.functions[PROGRAM][0x1000]["name"], "FUN_00001000")


class AuditTests(unittest.TestCase):
    def setUp(self) -> None:
        self._sanctioned = audit_names.sanctioned
        self._programs = audit_names.BINARY_PROGRAMS
        self._page = audit_names.PAGE
        audit_names.BINARY_PROGRAMS = {"stub": PROGRAM}
        audit_names.sanctioned = lambda binary: {
            "00001000": ("Game_Update", 90, "a.md"),
            "00003000": ("Game_New", 90, "b.md"),
        }
        audit_names.PAGE = 2

    def tearDown(self) -> None:
        audit_names.sanctioned = self._sanctioned
        audit_names.BINARY_PROGRAMS = self._programs
        audit_names.PAGE = self._page

    def test_listing_pages_and_reports_mismatch_and_unsanctioned(self) -> None:
        stub = Stub()
        stub.functions[PROGRAM][0x1000]["name"] = "Game_Update"
        with serve(stub) as url:
            rc, out = run(audit_names.audit, url, "stub")
        self.assertEqual(rc, 1)
        self.assertIn("3 named function(s) live", out)
        self.assertIn("database `Game_Old`  ->  names.tsv `Game_New`", out)
        self.assertIn("00004000  `Stray_Name`", out)
        listings = [r for r in stub.requests if r["path"] == "/find_functions"]
        self.assertEqual([r["query"]["offset"] for r in listings], ["0", "2"])
        self.assertEqual(stub.writes(), [])

    def test_prune_reverts_only_the_unsanctioned_and_saves(self) -> None:
        stub = Stub()
        with serve(stub) as url:
            rc, out = run(audit_names.audit, url, "stub", True)
        self.assertEqual(rc, 0, out)
        self.assertEqual(stub.functions[PROGRAM][0x4000]["name"], "FUN_00004000")
        self.assertEqual(stub.functions[PROGRAM][0x3000]["name"], "Game_Old")
        self.assertEqual(stub.functions[OTHER][0x4000]["name"], "Stray_Name")
        self.assertEqual(stub.saved, [PROGRAM])
        for req in stub.writes():
            self.assertEqual(req["query"].get("program"), PROGRAM, req)

    def test_program_not_open_is_reported_and_prune_writes_nothing(self) -> None:
        stub = Stub()
        audit_names.BINARY_PROGRAMS = {"stub": "/pulse/NOT-OPEN.BIN"}
        with serve(stub) as url:
            rc, out = run(audit_names.audit, url, "stub", True)
        self.assertEqual(rc, 1)
        self.assertIn("cannot list /pulse/NOT-OPEN.BIN", out)
        self.assertEqual(stub.writes(), [])


def main() -> int:
    if sys.argv[1:] != ["selftest"]:
        print("usage: check-ghidra-names-scripts.py selftest", file=sys.stderr)
        return 2
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    return 0 if unittest.TextTestRunner(verbosity=1).run(suite).wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
