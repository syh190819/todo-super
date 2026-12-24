#!/usr/bin/env python3
"""Black-box MCP acceptance for the packaged todosuper-mcp.exe.

Runs against NEW temporary data directories only (never the user's database):
  * stdio: initialize -> tools/list -> actually invoke every one of the 11 tools;
  * HTTP:  health, 401 without token, initialize, tools/list, create + search + complete.

Usage:
  python scripts/verify-mcp.py --exe dist/<payload>/todosuper-mcp.exe --report docs/mcp-verification.json
Exit code 0 only when every assertion passes. Temporary data is removed in finally.
"""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

EXPECTED_TOOLS = [
    "todo_list", "todo_search", "todo_get", "todo_create", "todo_add", "todo_update",
    "todo_complete", "todo_reopen", "todo_delete", "todo_stats", "todo_projects",
]


class StdioClient:
    def __init__(self, exe, data_dir):
        self.proc = subprocess.Popen(
            [str(exe), "--data-dir", str(data_dir)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            text=True, encoding="utf-8", errors="replace", bufsize=1,
        )
        self.next_id = 0

    def _send(self, obj):
        self.proc.stdin.write(json.dumps(obj, ensure_ascii=False) + "\n")
        self.proc.stdin.flush()

    def rpc(self, method, params=None):
        self.next_id += 1
        obj = {"jsonrpc": "2.0", "id": self.next_id, "method": method}
        if params is not None:
            obj["params"] = params
        self._send(obj)
        line = self.proc.stdout.readline()
        if not line:
            err = self.proc.stderr.read() if self.proc.poll() is not None else ""
            raise AssertionError(f"stdio EOF waiting for {method}: {err[:400]}")
        reply = json.loads(line)
        assert reply.get("jsonrpc") == "2.0" and reply.get("id") == self.next_id, reply
        assert "error" not in reply, f"{method} returned protocol error: {reply}"
        return reply["result"]

    def notify(self, method, params=None):
        obj = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            obj["params"] = params
        self._send(obj)

    def call(self, name, arguments, invoked):
        result = self.rpc("tools/call", {"name": name, "arguments": arguments})
        invoked.append(name)
        assert result.get("isError") is False, f"{name} failed: {result}"
        sc = result.get("structuredContent")
        assert sc and sc.get("ok") is True, f"{name} missing structuredContent: {result}"
        assert result.get("content", [{}])[0].get("type") == "text", f"{name} missing text content"
        # The structured payload and the fallback text must describe the same envelope.
        assert json.loads(result["content"][0]["text"]) == sc, f"{name} text/structured mismatch"
        return sc["data"]

    def close(self):
        try:
            self.proc.stdin.close()
            self.proc.wait(timeout=8)
        except Exception:
            self.proc.kill()
        assert self.proc.returncode == 0, f"stdio process exit={self.proc.returncode}: {self.proc.stderr.read()[:300]}"
        self.proc.stdout.close()
        self.proc.stderr.close()


def stdio_suite(exe, temp_root, report):
    temp_root.mkdir(parents=True, exist_ok=False)
    c = StdioClient(exe, temp_root)
    invoked, checks = [], []
    def check(cond, msg):
        assert cond, msg
        checks.append(msg)

    try:
        init = c.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "todosuper-verify", "version": "1.0"}})
        check(init["protocolVersion"] == "2025-06-18", "stdio initialize negotiated 2025-06-18")
        check(init["capabilities"]["tools"]["listChanged"] is False, "stdio tools.listChanged=false")
        check(init["serverInfo"]["name"] == "todosuper-mcp" and init["serverInfo"].get("title") == "TodoSuper", "stdio serverInfo.name=todosuper-mcp title=TodoSuper")
        c.notify("notifications/initialized")

        listed = c.rpc("tools/list")
        names = [t["name"] for t in listed["tools"]]
        check(names == EXPECTED_TOOLS, "stdio tools/list returns the 11 expected tools in order")
        for t in listed["tools"]:
            schema = t["inputSchema"]
            check(isinstance(t.get("description"), str) and len(t["description"]) > 10 and schema.get("type") == "object" and schema.get("additionalProperties") is False, f"tools/list schema/description well-formed: {t['name']}")
        d = {t["name"]: t for t in listed["tools"]}
        lim = d["todo_list"]["inputSchema"]["properties"]["limit"]
        check(lim.get("type") == "integer" and lim.get("minimum") == 1 and "1-500" in lim.get("description", ""), "todo_list limit is integer >=1 and documents clamping range 1-500")
        check(set(d["todo_add"]["inputSchema"]["required"]) == {"raw"}, "todo_add requires raw")
        check(d["todo_create"]["inputSchema"]["properties"]["importance"].get("maximum") == 4, "todo_create exposes 0-4 importance")

        projects0 = c.call("todo_projects", {}, invoked)
        check(isinstance(projects0, list) and len(projects0) == 0, "todo_projects on fresh store is empty")
        stats0 = c.call("todo_stats", {}, invoked)
        check(stats0["open"] == 0 and stats0["done_today"] == 0, "todo_stats on fresh store reports zero open/done_today")
        check(all(k in stats0 for k in ["overdue", "due_today", "focus_minutes_today", "streak_days", "week"]), "todo_stats contains all documented counters")

        a = c.call("todo_create", {
            "title": "验收-写周报", "notes": "隔离笔记-初始", "due": "2099-12-25", "due_time": "15:00",
            "importance": 4, "urgency": 1, "tags": ["验收", "MCP"], "estimate_min": 30,
        }, invoked)["task"]
        check(a["title"] == "验收-写周报" and a["importance"] == 4 and a["urgency"] == 1 and a["priority"] == 4, "todo_create persists independent importance=4 / urgency=1 (legacy priority=max=4)")
        check(a["due"] == "2099-12-25" and a["due_time"] == "15:00" and a["tags"] == ["验收", "MCP"] and a["estimate_min"] == 30, "todo_create persists due, due_time, tags, estimate_min")

        got = c.call("todo_get", {"id": a["id"]}, invoked)
        check(got["id"] == a["id"] and got["title"] == "验收-写周报" and got["notes"] == "隔离笔记-初始", "todo_get reads the created task")

        upd = c.call("todo_update", {"id": a["id"], "urgency": 3, "notes": "隔离笔记-已更新"}, invoked)["task"]
        check(upd["importance"] == 4 and upd["urgency"] == 3, "todo_update changes urgency only; importance remains 4")
        check(upd["notes"] == "隔离笔记-已更新", "todo_update updates notes")

        added = c.call("todo_add", {"raw": "2099-12-29 15:00 验收-NL任务 ?高 !急 #验收 +MCP验收清单 @45m"}, invoked)
        b = added["task"]
        check(b["title"] == "验收-NL任务" and b["importance"] == 3 and b["urgency"] == 4, "todo_add parses title and independent ?高 / !急 axes")
        check(b["due"] == "2099-12-29" and b["due_time"] == "15:00" and b["tags"] == ["验收"] and b["estimate_min"] == 45, "todo_add parses absolute date/time, tag, estimate")
        check(added["parsed"].get("project_created") is True and added["parsed"].get("project") == "MCP验收清单" and bool(b.get("project_id")), "todo_add auto-creates and assigns +MCP验收清单")

        projects = c.call("todo_projects", {}, invoked)
        check(any(p["id"] == b["project_id"] and p["name"] == "MCP验收清单" for p in projects), "todo_projects shows the newly created project")

        by_notes = c.call("todo_search", {"query": "隔离笔记-已更新"}, invoked)
        check(by_notes["count"] == 1 and by_notes["tasks"][0]["id"] == a["id"], "todo_search finds task by notes text")
        listed_open = c.call("todo_list", {"status": "open", "tag": "验收", "limit": 10}, invoked)
        check(listed_open["count"] == 2 and {t["id"] for t in listed_open["tasks"]} == {a["id"], b["id"]}, "todo_list filters open tasks by tag and returns both")
        limited = c.call("todo_list", {"limit": 1}, invoked)
        check(limited["count"] == 1 and len(limited["tasks"]) == 1, "todo_list honours limit=1")

        done_b = c.call("todo_complete", {"id": b["id"]}, invoked)
        check(done_b["completed"]["status"] == "done" and "spawned" not in done_b, "todo_complete marks non-recurring task done")
        again = c.call("todo_complete", {"id": b["id"]}, invoked)
        check(again["completed"]["status"] == "done" and "spawned" not in again, "todo_complete is idempotent on a done task")
        reopened = c.call("todo_reopen", {"id": b["id"]}, invoked)["task"]
        check(reopened["status"] == "open", "todo_reopen returns task to open")
        done_a = c.call("todo_complete", {"id": a["id"]}, invoked)["completed"]
        check(done_a["status"] == "done", "todo_complete marks A done")
        hist = c.call("todo_search", {"query": "验收-写周报", "status": "all"}, invoked)
        check(hist["count"] == 1 and hist["tasks"][0]["id"] == a["id"] and hist["tasks"][0]["status"] == "done", "todo_search default/all status finds completed task")
        deleted = c.call("todo_delete", {"id": b["id"]}, invoked)
        check(deleted["ok"] is True and deleted["id"] == b["id"], "todo_delete removes task B")
        stats = c.call("todo_stats", {}, invoked)
        check(stats["open"] == 0 and stats["done_today"] >= 1, "todo_stats after operations reports open=0 and completed A today")
        remaining = c.call("todo_list", {"status": "all"}, invoked)
        check(remaining["count"] == 1 and remaining["tasks"][0]["id"] == a["id"] and remaining["tasks"][0]["status"] == "done", "deleted B is absent; completed A remains")

        check(sorted(set(invoked)) == sorted(EXPECTED_TOOLS), "every one of the 11 tools was actually invoked through tools/call")
        c.close()
        db = temp_root / "todos.db"
        check(db.is_file() and db.stat().st_size > 0, "stdio wrote a real SQLite todos.db to the isolated data dir")
    finally:
        if c.proc.poll() is None:
            try: c.close()
            except Exception: pass

    report["stdio"] = {"ok": True, "protocol": "newline-delimited JSON-RPC over stdio", "tool_invocations": {n: invoked.count(n) for n in EXPECTED_TOOLS}, "assertions_passed": len(checks), "checks": checks, "sqlite_persisted": True}


def http_request(url, method="GET", body=None, token=None):
    headers = {}
    data = None
    if body is not None:
        data = json.dumps(body, ensure_ascii=False).encode("utf-8") if not isinstance(body, bytes) else body
        headers["Content-Type"] = "application/json"
    if token is not None:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(url, data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=8) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")


def http_suite(exe, temp_root, report):
    temp_root.mkdir(parents=True, exist_ok=False)
    token = "verify-local-token-not-a-secret"
    proc = subprocess.Popen(
        [str(exe), "--data-dir", str(temp_root), "--http", "127.0.0.1:0", "--token", token],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace", bufsize=1,
    )
    checks, remote_invoked = [], []
    def check(cond, msg):
        assert cond, msg
        checks.append(msg)
    try:
        ready_line = proc.stdout.readline()
        assert ready_line, f"HTTP process produced no ready line: {proc.stderr.read()[:500]}"
        ready = json.loads(ready_line)
        check(ready.get("event") == "ready" and ready.get("transport") == "streamable-http", "HTTP ready line announces streamable-http")
        url, health = ready["url"], ready["health"]
        check(url.startswith("http://127.0.0.1:"), "HTTP server bound on 127.0.0.1 with ephemeral port")
        st, body = http_request(health)
        check(st == 200 and json.loads(body).get("ok") is True, "GET /health without token returns 200 ok")

        init_req = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "todosuper-verify-http", "version": "1.0"}}}
        st, body = http_request(url, "POST", init_req)
        check(st == 401, "POST /mcp without token is rejected 401 before processing")
        st, body = http_request(url, "POST", init_req, token="wrong-token")
        check(st == 401, "POST /mcp with wrong bearer token is rejected 401")
        st, body = http_request(url, "POST", init_req, token=token)
        reply = json.loads(body)
        check(st == 200 and reply["result"]["protocolVersion"] == "2025-03-26", "HTTP initialize negotiates requested 2025-03-26")

        st, body = http_request(url, "POST", {"jsonrpc": "2.0", "method": "notifications/initialized"}, token=token)
        check(st == 202 and body == "", "notification returns 202 with empty body")
        st, body = http_request(url, "POST", {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}, token=token)
        names = [t["name"] for t in json.loads(body)["result"]["tools"]]
        check(st == 200 and names == EXPECTED_TOOLS, "HTTP tools/list exposes the 11 tools")

        def call(i, name, args):
            st, body = http_request(url, "POST", {"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {"name": name, "arguments": args}}, token=token)
            assert st == 200, (st, body)
            sc = json.loads(body)["result"]["structuredContent"]
            assert sc.get("ok") is True, body
            remote_invoked.append(name)
            return sc["data"]
        task = call(3, "todo_create", {"title": "HTTP验收任务", "importance": 2, "urgency": 3})["task"]
        check(task["importance"] == 2 and task["urgency"] == 3, "HTTP todo_create persists dual axes")
        found = call(4, "todo_search", {"query": "HTTP验收"})
        check(found["count"] == 1 and found["tasks"][0]["id"] == task["id"], "HTTP todo_search finds the created task")
        done = call(5, "todo_complete", {"id": task["id"]})["completed"]
        check(done["status"] == "done", "HTTP todo_complete marks it done")

        st, body = http_request(url, "POST", b"{bad json", token=token)
        check(st == 400 and json.loads(body).get("error", {}).get("code") == -32700, "malformed JSON returns 400 with JSON-RPC parse error")
        st, body = http_request(url, "POST", {"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": "todo_nope", "arguments": {}}}, token=token)
        check(st == 200 and json.loads(body).get("error", {}).get("code") == -32602, "unknown tool returns JSON-RPC -32602")
        st, body = http_request(ready["health"].rsplit("/", 1)[0] + "/mcp", "GET", token=token)
        check(st == 405, "GET /mcp returns 405")
        report["http"] = {"ok": True, "endpoint": "loopback 127.0.0.1, ephemeral port", "token_auth_required": True, "tools_listed": 11, "tool_invocations": {n: remote_invoked.count(n) for n in sorted(set(remote_invoked))}, "assertions_passed": len(checks), "checks": checks}
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)
        if proc.stdout: proc.stdout.close()
        if proc.stderr: proc.stderr.close()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--report")
    ap.add_argument("--keep-temp", action="store_true")
    args = ap.parse_args()
    exe = Path(args.exe).resolve()
    assert exe.is_file(), f"missing executable: {exe}"
    root = Path(__file__).resolve().parent.parent
    base = root / ".tmp" / f"mcp-verify-{os.getpid()}"
    base.mkdir(parents=True, exist_ok=True)
    report = {
        "generated_at_utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "binary": exe.name,
        "binary_sha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
        "isolation": "fresh temp data dir; --data-dir pinned; never touches the user database",
        "expected_tools": EXPECTED_TOOLS,
    }
    try:
        stdio_suite(exe, base / "stdio", report)
        print(f"PASS stdio: {report['stdio']['assertions_passed']} assertions; all 11 tools invoked")
        http_suite(exe, base / "http", report)
        print(f"PASS http: {report['http']['assertions_passed']} assertions")
    finally:
        if args.keep_temp:
            print(f"kept temp: {base}")
        else:
            shutil.rmtree(base, ignore_errors=True)
            report["temp_cleaned"] = not base.exists()
            print(f"temp cleaned={not base.exists()}")
            if base.exists():
                raise AssertionError(f"temporary data dir was not removed: {base}")
    if args.report:
        out = Path(args.report)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(f"report: {out}")
    print("ALL MCP ACCEPTANCE CHECKS PASSED")


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print("FAILED:", exc, file=sys.stderr)
        sys.exit(1)
