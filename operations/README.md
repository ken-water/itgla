# ITGLA local operations candidate

ITGLA 0.6.7 adds an optional operations console to the local Rust/Slint desktop.  The desktop's Operations button starts a separate Python process and opens an authenticated loopback browser console. It is not a hosted SaaS, an MSP tenancy system, or a replacement for Plesk/cPanel provisioning.

## Requirements and startup

- Python 3.10 or later and an OpenSSH client on the operator computer. No pip packages are required. These are explicit optional runtime dependencies; a Python standard-library companion was chosen to isolate the durable worker without adding native SSH/terminal libraries to the existing desktop crate.
- For interactive sessions: Windows console, macOS Terminal, or a Linux terminal emulator. SSH config supplies user/identity defaults for direct desktop SSH actions. Use a console profile for an explicit user, key path and non-default port.
- For unattended work: a working SSH key or agent, an already verified known-host entry, and a remote Linux shell. Passwords and key passphrases are entered only in the native terminal; scheduled jobs never bypass authentication prompts.
- Docker or Podman permissions for the chosen SSH user. No root/sudo grant is installed automatically.

Open **Operations** in the candidate desktop, or run from a source checkout:

```text
python operations/launcher.py --directory /absolute/private/path/itgla-operations --language en
```

Use `de` or `fr` for German or French. The launcher exits after starting/reusing the separate worker. Closing the browser or desktop does not stop it. The operator computer and SSH agent must remain running. Computer shutdown, logout policies and agent expiry can interrupt work; this is not a promise of execution while the computer is off. For a server-managed lifetime, run `runner.py --directory ...` under an operator-owned process manager using the same account that owns the SSH keys. No service is installed by this candidate.

The console binds only `127.0.0.1` on an allocated port. `console.json` contains the current local owner bearer token and process ID. Never publish it, store it in screenshots, expose the directory through a web server, or put a reverse proxy in front of the console without a separate remote-access security design. Workspace member tokens do not make this a remotely accessible team web terminal.

For a Linux controller that stays on overnight, the same worker can run under an operator-owned service on that server. Place the source/runtime on the controller and run `python3 operations/runner.py --directory /absolute/private/operations-state` under a process manager. Inspect the private `console.json` through SSH. To reach its console without exposing a public HTTP port, forward the **same port number** at both ends: `ssh -N -L PORT:127.0.0.1:PORT operator@controller`. Open `http://127.0.0.1:PORT/#token=TOKEN` locally using the private token. The exact loopback host/port check deliberately rejects a differently numbered forwarded port. Keep tokens out of shell history and shared URLs. Native interactive terminals still open on the controller host; use the desktop's direct SSH action from the operator computer for interactive work on a headless controller. A unified remote browser terminal and desktop-to-remote-controller settings are not implemented.

## SSH and containers

Confirm proposed SSH services in the inventory before connecting. Native desktop SSH opens the system terminal; OpenSSH handles password prompts, key configuration and first-use host fingerprint approval. Existing server passwords are not copied into commands or URLs. Direct desktop terminal launches use SSH config and are not tracked by the companion session list.

Console profiles support Docker and Podman inventory, business labels, an interactive `/bin/sh`, and the last 200 timestamped log lines. Discovery is explicit and read-only. Creating a business label in the companion does not silently modify the desktop inventory graph. Container commands execute with the selected SSH user's existing permissions. Shell availability depends on the image: distroless images may have no `/bin/sh`.

Console-launched terminal processes are recorded and can be closed while attached to the same worker. On macOS the launcher detaches from Terminal; its record becomes detached and must be closed in Terminal. Some Linux emulator wrappers may also detach. Closing a terminal, cancelling a job or losing an SSH connection never proves that the remote process stopped. Old session PIDs are never killed after restarting the worker.

## Task safety and persistence

Tasks contain a selected profile, a name, a shell script, a timeout, dependencies, optional schedule and an execution policy. The default requires administrator approval. Operator-created scripts always require approval, regardless of the requested policy. An administrator may explicitly configure automatic execution. Workflows snapshot scripts and profiles when queued; changing a default later does not grant approval to a pending snapshot.

Commands are sent over SSH stdin using `sh -s` and `set -e`; scripts must use a compatible shell. `set -e` is not transactionality and does not detect every failure inside arbitrary shell constructs. Explicitly check application-specific results. Dependencies must all succeed; failures block dependents. A missed recurring schedule advances from the current time instead of replaying every missed interval. Pause stops future scheduling; cancel already queued jobs separately.

One worker claims jobs transactionally. Pending workflows are capped at 500 jobs, each workflow at 100 steps, each task at 20 direct dependencies, and output at 256 KiB per job. Jobs are not automatically retried. If the worker exits with a running job, it is marked interrupted on restart and requires investigation before a new run. This is **not exactly-once remote execution**, distributed locking across machines, automatic rollback, or a database transaction coordinator. A transport failure after a remote shell starts can leave remote state unknown; inspect the service, logs or an idempotency marker before retrying. Configure release-specific health checks and compensating steps in the script.

Non-success outcomes produce local history and an outbox record. An explicitly configured HTTPS webhook receives job ID/status, without commands or output. Delivery is attempted at most five times with backoff. Failed delivery attempts remain in Activity. Configure provider-specific adapters separately: this generic JSON webhook is not native email/Slack/Telegram support.

History defaults to 15 days. Administrators may configure retention between 1 and 3,650 days while paid entitlements remain undecided. Cleanup preserves dependency records needed by active workflows. Job scripts, webhook URLs, task snapshots and output may contain secrets. SQLite is not encrypted; lock down the operations directory with OS permissions and use encrypted backups. Backups made by this candidate are sensitive and unencrypted.

## Roles and local audit

The local owner is an administrator. Administrators can issue individually revocable tokens for one operations workspace:

| Role | Allowed operations |
| --- | --- |
| Viewer | Read inventory and task metadata; list containers; no scripts, log output, native shell, mutations or approvals |
| Operator | Create approval-required tasks, queue workflows, cancel/pause work, use existing SSH profiles, read logs and associate containers |
| Administrator | Operator capabilities plus profile/settings changes, command approvals, membership and licensing |

Raw member tokens are shown once; only their hashes are stored. Revocation takes effect on the next request. Tokens from another operations database have no access. Local owners who can read `console.json` retain full administrative control; these roles do not protect against a compromised OS account. Audit records identify the token actor and execution events, but the local database is editable by its owner and is not an immutable compliance audit or electronic approval signature.

## Free / Pro / Team and Gumroad

The owner selected self-hosting first, Free/Pro/Team and configurable Gumroad licensing. Prices and paid benefits are **not approved or enforced** in this candidate. No payment is enabled by default. Existing local inventory remains free with no asset limit.

Copy `offers.example.json` to `<operations-directory>/offers.json` when real products and policy have been approved. Example shape (fictional IDs/URLs; do not enable this example):

```json
{
  "enabled": false,
  "offers": [
    {"tier": "pro", "product_id": "REPLACE_WITH_REAL_PRODUCT_ID", "url": "https://YOUR_ACCOUNT.gumroad.com/l/YOUR_PRODUCT"}
  ]
}
```

License verification uses Gumroad's HTTPS API with `increment_uses_count=false`. The license key is not persisted; only a verification receipt and fingerprint are stored. Refunds/disputes/cancelled or inactive subscriptions are rejected. A receipt represents verification at that time, not continuous subscription validity. Automatic renewals/refund reconciliation, offline grace, paid feature gating, seller configuration and real checkout acceptance remain pending. No working task is interrupted because a licensing service is unavailable.

## Backup and rollback

Keep the existing inventory backup **and** the separate operations directory. Stop the worker and verify it has exited before copying SQLite files, or use SQLite's online backup API. Never copy only a live WAL database file and assume it is complete. SSH key files and agent credentials are external and are not included. Protect webhook settings, tokens, command scripts, output and any backup as sensitive data.

To stop a worker, identify its process from the private `console.json` file and use the operating system's normal process controls. Cancellation or forced termination can leave remote state unknown. Do not delete the database to resolve a stuck job. To roll back the desktop, stop the companion, preserve its directory and run the prior desktop binary against the unchanged inventory schema 25. The older desktop ignores the separate operations database.

## Acceptance

```text
python -m unittest discover -s operations -p "test_*.py" -v
python scripts/localization.py
python scripts/test_localization.py
```

Browser fixtures use isolated synthetic records, no SSH execution, no provider payment and no webhook delivery. See `docs/operations-localization-20261230.md` for the dated acceptance record and platform boundaries.
