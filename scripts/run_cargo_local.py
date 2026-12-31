"""Run Cargo with the locally cached rsproxy index without changing user config."""
import subprocess
import sys

config = [
    "--config",
    'source.crates-io.replace-with="rsproxy"',
    "--config",
    'source.rsproxy.registry="sparse+https://rsproxy.cn/index/"',
]
command, *options = sys.argv[1:]
# cargo-clippy spawns Cargo and forwards options after the subcommand.
args = ["cargo", *config, command, *options]
if command == "clippy":
    args = ["cargo", command, *config, *options]
result = subprocess.run(args)
raise SystemExit(result.returncode)
