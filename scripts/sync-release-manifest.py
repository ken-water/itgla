#!/usr/bin/env python3
"""Prepare or verify the public update manifest; never publish it."""
import argparse
import json
import hashlib
from pathlib import Path
import re

ROOT=Path(__file__).resolve().parents[1]


FORMATS = [("windows","x86_64","exe","windows-x86_64-setup.exe"),("linux","x86_64","deb","linux-x86_64.deb"),("linux","x86_64","rpm","linux-x86_64.rpm"),("linux","x86_64","appimage","linux-x86_64.AppImage"),("macos","aarch64","dmg","macos-arm64.dmg"),("macos","x86_64","dmg","macos-x86_64.dmg")]

def verify(require_packages=False, platforms=None):
    current=re.search(r'^version\s*=\s*"([^"]+)"', (ROOT/'Cargo.toml').read_text(encoding='utf-8'),re.M)[1]
    manifest=json.loads((ROOT/'website/release.json').read_text(encoding='utf-8'))
    if set(manifest)!={'schema','version','download_url','summary','packages'} or manifest['schema']!=1 or manifest['version']!=current or manifest['download_url']!='https://itgla.com/downloads.html' or len(manifest['summary'].encode('utf-8'))>1200:
        raise ValueError('Update manifest must match the packaged Cargo version and trusted download URL')
    packages = manifest['packages']
    if not isinstance(packages,list) or len(packages)>8:
        raise ValueError('Invalid package list')
    seen=set()
    expected={(os,arch,format):suffix for os,arch,format,suffix in FORMATS}
    for package in packages:
        if set(package)!={'platform','arch','format','url','size','sha256'}:
            raise ValueError('Invalid package fields')
        key=(package['platform'],package['arch'],package['format'])
        suffix=expected.get(key)
        if key in seen or not suffix or package['url']!=f'https://itgla.com/downloads/v{current}/itgla-v{current}-{suffix}':
            raise ValueError('Duplicate or untrusted package')
        if type(package['size']) is not int or not 0<package['size']<=512*1024*1024 or not re.fullmatch('[0-9a-f]{64}',package['sha256']):
            raise ValueError('Invalid package size or checksum')
        seen.add(key)
    required = {key for key in expected if platforms is None or key[0] in platforms}
    if require_packages and seen != required:
        raise ValueError('Publication requires the complete verified package set for the selected platforms')
    return current


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--require-packages',action='store_true',help='Release gate: require all six platform packages')
    parser.add_argument('--platforms', nargs='+', choices=['windows','linux','macos'], help='Explicit platform scope; omitted means all platforms')
    parser.add_argument('--prepare', action='store_true',help='Update candidate manifest to the current Cargo version')
    parser.add_argument('--packages-dir',type=Path,help='Directory containing the complete exact release artifact set')
    parser.add_argument('--summary',default='A newer ITGLA release is available. Back up your workspace before upgrading.')
    args=parser.parse_args()
    if args.prepare:
        current=re.search(r'^version\s*=\s*"([^"]+)"',(ROOT/'Cargo.toml').read_text(encoding='utf-8'),re.M)[1]
        if len(args.summary.encode('utf-8'))>1200:parser.error('Summary exceeds 1200 UTF-8 bytes')
        packages=[]
        if args.packages_dir:
            for os,arch,format,suffix in FORMATS:
                if args.platforms is not None and os not in args.platforms:
                    continue
                name=f'itgla-v{current}-{suffix}'
                file=args.packages_dir/name
                size=file.stat().st_size
                if not 0<size<=512*1024*1024:parser.error(f'Invalid package size: {name}')
                packages.append(dict(platform=os,arch=arch,format=format,url=f'https://itgla.com/downloads/v{current}/{name}',size=size,sha256=hashlib.sha256(file.read_bytes()).hexdigest()))
        (ROOT/'website/release.json').write_text(json.dumps(dict(schema=1,version=current,download_url='https://itgla.com/downloads.html',summary=args.summary,packages=packages),indent=2)+'\n',encoding='utf-8')
    print(f'Update manifest verified: {verify(args.require_packages, args.platforms)} (local only)')
