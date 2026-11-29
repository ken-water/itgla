# Read-only host collection and review

This local candidate supports Linux and Windows TCP listener collection. It does not remotely log in, guess passwords, inspect configuration, extract secrets or execute service commands. Run only on hosts you administer. Python 3 is required; Linux also needs `ss`, Windows needs PowerShell and Get-NetTCPConnection. Elevated privileges are not required by the script. An operating system may hide process names from an unprivileged user; those rows are called TCP listener. Versions remain unknown rather than inferred from port numbers.

```powershell
python scripts/collect-host.py --address 192.168.1.7 --output host-collection.json
```

The address is the host identity selected by the operator; it is not an assertion that every listener is accessible at that address. The file includes hostname, operating system, collection UTC time and up to 256 TCP listeners. Listener bind addresses are retained, including loopback. IPv4 and IPv6 wildcard sockets on the same port are grouped into one proposed service. UDP, containers, service configuration, installed package inventory and authenticated remote execution are outside this collector's current scope.

In ITGLA, open Overview → Discover from URL → Import server collection. The file is read locally with a 1 MiB limit and strict schema validation. Select Server or a listener to compare observed names and versions with existing fields. Replacement checkboxes are off by default and apply separately to each selected record. Confirm imports new listeners as proposals; Cancel writes nothing. An address shared by multiple server records, ambiguous listener matches or hidden matching records must be resolved explicitly first.

Import is transactional. If any write or safety limit fails, all changes roll back. Repeated imports reuse the server address and service host/port/bind identity. Existing notes, credentials, responsibility context and links are preserved. Missing listeners are never silently deleted: a missing process can be temporary, inaccessible or unavailable to the collector. A separate proposed SSH entry may appear under the existing server workflow; it does not prove SSH is running.

Collection source and timestamp are retained locally. Re-import a later collection to compare changes. A review becomes invalid if inventory changes while its preview is open. Keep original collection files for an independent evidence trail. Do not treat a listener, successful TCP connection, HTTP response or TLS certificate validation as an application health check.
