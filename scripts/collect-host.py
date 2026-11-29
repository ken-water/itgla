#!/usr/bin/env python3
"""Read-only local listener inventory. Run on a host you administer; review JSON before import."""
import argparse
import datetime
import ipaddress
import json
import platform
import re
import socket
import subprocess


def run(args):
    result = subprocess.run(args, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20, check=True)
    if len(result.stdout) > 1024 * 1024:
        raise ValueError("Collector output exceeds 1 MiB")
    return result.stdout


def linux_listeners(text):
    listeners = {}
    for line in text.splitlines():
        columns = line.split()
        if len(columns) < 4:
            continue
        endpoint = columns[3]
        match = re.search(r":(\d+)$", endpoint)
        if not match:
            continue
        port = int(match[1])
        if not 1 <= port <= 65535:
            continue
        name = re.search(r'users:\(\("([^"\n]{1,160})"', line)
        # Bind addresses matter: loopback listeners must not look publicly reachable.
        bind = endpoint[:match.start()].strip("[]")
        listeners[(port, bind)] = {"name": name[1] if name else "TCP listener", "port": port, "protocol": "TCP", "version": "", "bind": bind}
    return list(listeners.values())


def collect(address):
    system = platform.system()
    if system == "Linux":
        services = linux_listeners(run(["ss", "-Hltnp"]))
    elif system == "Windows":
        command = "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; $p=@{}; Get-Process | ForEach-Object {$p[$_.Id]=$_.ProcessName}; $rows=@(Get-NetTCPConnection -State Listen | ForEach-Object {[pscustomobject]@{name=$(if($p.ContainsKey([int]$_.OwningProcess)){$p[[int]$_.OwningProcess]}else{'TCP listener'});port=[int]$_.LocalPort;protocol='TCP';version='';bind=$_.LocalAddress}}); ConvertTo-Json -InputObject $rows -Compress"
        services = json.loads(run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", command]))
    else:
        raise ValueError("This collector supports Linux and Windows")
    if len(services) > 256:
        raise ValueError("More than 256 listeners; split the collection before importing")
    return {"schema": 1, "hostname": socket.gethostname(), "os": system.lower(), "address": str(ipaddress.ip_address(address)), "collected_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "services": services}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--address", required=True, help="Host address to identify in ITGLA; never guessed")
    parser.add_argument("--output", required=True, help="New JSON file, never overwritten")
    args = parser.parse_args()
    payload = collect(args.address)
    with open(args.output, "x", encoding="utf-8") as target:
        json.dump(payload, target, ensure_ascii=False, indent=2)
    print(f"Saved {len(payload['services'])} TCP listeners. Review before importing; listeners do not prove application versions or external reachability.")


if __name__ == "__main__":
    main()
