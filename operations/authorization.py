"""Explicit local workspace roles. Tokens are shown once and stored only as hashes."""
import contextvars
import hashlib
import hmac
import secrets
import time
import uuid

ACTOR = contextvars.ContextVar("itgla_operator", default="local-executor")
ROLES = {"admin", "operator", "viewer"}


def initialize(db):
    db.executescript("""
        CREATE TABLE IF NOT EXISTS members(id TEXT PRIMARY KEY, name TEXT NOT NULL, role TEXT NOT NULL,
            digest TEXT NOT NULL UNIQUE, created INTEGER NOT NULL, revoked INTEGER);
        CREATE TABLE IF NOT EXISTS audit(id INTEGER PRIMARY KEY, at INTEGER NOT NULL, actor TEXT NOT NULL,
            action TEXT NOT NULL, subject TEXT NOT NULL);
    """)


def authenticate(store, authorization, owner_token):
    if not authorization.startswith("Bearer "):
        return None
    token = authorization.removeprefix("Bearer ")
    if hmac.compare_digest(token, owner_token):
        return {"id": "owner", "name": "Local owner", "role": "admin"}
    if not 32 <= len(token) <= 128:
        return None
    digest = hashlib.sha256(token.encode()).hexdigest()
    with store.db() as db:
        row = db.execute("SELECT id,name,role FROM members WHERE digest=? AND revoked IS NULL", (digest,)).fetchone()
    return dict(row) if row else None


def issue(store, name, role):
    if role not in ROLES or not isinstance(name, str) or not 1 <= len(name.strip()) <= 200 or "\x00" in name:
        raise ValueError("Invalid member name or role")
    key, token = uuid.uuid4().hex, secrets.token_urlsafe(32)
    with store.db() as db:
        if db.execute("SELECT count(*) FROM members WHERE revoked IS NULL").fetchone()[0] >= 100:
            raise ValueError("Member limit reached")
        db.execute("INSERT INTO members(id,name,role,digest,created) VALUES(?,?,?,?,?)",
                   (key, name.strip(), role, hashlib.sha256(token.encode()).hexdigest(), int(time.time())))
        store.event(db, "member_created", key)
    return {"id": key, "token": token}


def revoke(store, key):
    with store.db() as db:
        if not db.execute("UPDATE members SET revoked=? WHERE id=? AND revoked IS NULL", (int(time.time()), key)).rowcount:
            raise ValueError("Unknown active member")
        store.event(db, "member_revoked", key)


def members(store):
    with store.db() as db:
        return [dict(row) for row in db.execute("SELECT id,name,role,created,revoked FROM members ORDER BY created")]


def can_post(role, path, data):
    if role == "admin":
        return True
    if path == "/api/containers" or (role == "operator" and path == "/api/logs"):
        return True
    if role == "viewer":
        return False
    if role != "operator":
        return False
    if path == "/api/jobs/action":
        return data.get("action") == "cancel"
    return path in {"/api/tasks", "/api/tasks/pause", "/api/run", "/api/connect", "/api/sessions/close", "/api/associations"}
