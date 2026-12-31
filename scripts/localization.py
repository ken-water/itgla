"""Build deterministic German/French catalogs and pages from source dictionaries."""
from __future__ import annotations

import json
import re
import html
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def catalog(language: str = "de", include_website: bool = False) -> dict[str, str]:
    values = json.loads((ROOT / f"locales/{language}.json").read_text(encoding="utf-8"))
    for path in sorted((ROOT / "locales").glob(f"{language}-*.tsv")):
        for line in path.read_text(encoding="utf-8").splitlines():
            if line and not line.startswith("#"):
                key, value = line.split("\t", 1)
                values[key] = value
    if language != "de" and not include_website:
        desktop_keys = catalog("de")
        values = {key: value for key, value in values.items() if key in desktop_keys}
    return values


def write_po(values: dict[str, str], language: str = "de") -> None:
    po = ROOT / f"locales/{language}/LC_MESSAGES/itgla.po"
    po.parent.mkdir(parents=True, exist_ok=True)
    lines = ['msgid ""', 'msgstr ""', '"Content-Type: text/plain; charset=UTF-8\\n"',
             f'"Language: {language}\\n"', '"Plural-Forms: nplurals=2; plural=(n != 1);\\n"', ""]
    for key, value in sorted(values.items()):
        if "\\{" in key:
            continue  # Interpolated Slint strings are translated using their format parameters.
        lines += ["msgid " + json.dumps(key, ensure_ascii=False),
                  "msgstr " + json.dumps(value, ensure_ascii=False), ""]
    content = "\n".join(lines)
    if not po.exists() or po.read_text(encoding="utf-8") != content:
        po.write_text(content, encoding="utf-8")


def website_catalog(language: str = "de") -> dict[str, str]:
    values = catalog(language, include_website=True)
    for path in sorted((ROOT / "locales").glob(f"website-{language}*.tsv")):
        for line in path.read_text(encoding="utf-8").splitlines():
            if line and not line.startswith("#"):
                key, value = line.split("\t", 1)
                values[key] = value
    return values


class GermanPage(HTMLParser):
    """Translate text and accessible labels while leaving code and URLs untouched."""
    def __init__(self, values: dict[str, str], pages: set[str], language: str = "de"):
        super().__init__(convert_charrefs=True)
        self.values, self.pages = values, pages
        self.language = language
        self.parts: list[str] = []
        self.skip = 0
        self.missing: set[str] = set()

    def translate(self, value: str) -> str:
        key = " ".join(html.unescape(value).split())
        translated = self.values.get(key)
        if translated is None:
            if re.search(r"[A-Za-z]{3,} [A-Za-z]{3,}", key):
                self.missing.add(key)
            return html.escape(value, quote=False)
        return (" " if value[:1].isspace() else "") + html.escape(translated, quote=False) + (" " if value[-1:].isspace() else "")

    def handle_starttag(self, tag, attrs):
        if tag in ("script", "style", "code", "pre"):
            self.skip += 1
        updated = []
        attrs_dict = dict(attrs)
        for key, value in attrs:
            if value is not None:
                if tag == "html" and key == "lang":
                    value = self.language
                elif key in ("alt", "title", "aria-label", "placeholder"):
                    value = html.unescape(self.translate(value))
                elif tag == "meta" and key == "content" and (attrs_dict.get("name") in ("description", "twitter:title", "twitter:description") or attrs_dict.get("property") in ("og:title", "og:description", "twitter:title", "twitter:description")):
                    value = html.unescape(self.translate(value))
                elif key in ("href", "content"):
                    # Only local HTML documents receive a locale prefix, never APIs or artifacts.
                    value = re.sub(r"^(https://itgla\.com)?(/(?:[^?#]*\.html)?)(?=[?#]|$)", self.localized_url, value)
            updated.append(key if value is None else key + '="' + html.escape(value, quote=True) + '"')
        self.parts.append("<" + tag + (" " + " ".join(updated) if updated else "") + ">")

    def localized_url(self, match):
        base, path = match[1] or "", match[2]
        return base + "/" + self.language + path if path == "/" or path[1:] in self.pages else match[0]

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)

    def handle_endtag(self, tag):
        self.parts.append("</" + tag + ">")
        if tag in ("script", "style", "code", "pre"):
            self.skip = max(0, self.skip - 1)

    def handle_data(self, data):
        self.parts.append(data if self.skip else self.translate(data))

    def handle_entityref(self, name):
        self.parts.append("&" + name + ";")

    def handle_charref(self, name):
        self.parts.append("&#" + name + ";")

    def handle_comment(self, data):
        self.parts.append("<!--" + data + "-->")

    def handle_decl(self, decl):
        self.parts.append("<!" + decl + ">")


def build_website(language: str = "de") -> None:
    values = website_catalog(language)
    site = ROOT / "website"
    # Keep public UI scripts independent of legacy nginx routes proxied to the backend.
    public = site / "public"
    public.mkdir(exist_ok=True)
    for filename in ("auth.js", "feedback.js"):
        (public / filename).write_bytes((site / filename).read_bytes())
    pages = {p.name for p in site.glob("*.html")}
    output = site / language
    output.mkdir(exist_ok=True)
    missing = set()
    for filename in sorted(pages):
        path = site / filename
        source = path.read_text(encoding="utf-8")
        # Synchronous early detection prevents a flash of the wrong language.
        error_page = filename.split(".", 1)[0] in {"400", "403", "404", "500", "502", "503", "504"}
        if not error_page and '/site-language.js' not in source:
            source = source.replace('<head>', '<head>\n<script src="/site-language.js"></script>\n<link rel="stylesheet" href="/site-language.css">', 1)
        source = re.sub(r'\s*<link rel="alternate" hreflang="(?:en|de|fr|x-default)"[^>]*>', '', source)
        route = "/" if filename == "index.html" else "/" + filename
        alternatives = ''.join(f'\n<link rel="alternate" hreflang="{lang}" href="https://itgla.com{prefix}{route}">' for lang, prefix in (("en", ""), ("de", "/de"), ("fr", "/fr"), ("x-default", "")))
        source = source.replace('</head>', alternatives + '\n</head>', 1)
        path.write_text(source, encoding="utf-8")
        parser = GermanPage(values, pages, language)
        parser.feed(source)
        german = ''.join(parser.parts)
        # Alternate language URLs must point to each actual language, not all to German.
        german = re.sub(r'<link rel="alternate"[^>]*>', '', german)
        german = german.replace('</head>', alternatives + '\n</head>', 1)
        # Structured data must describe the same translated page and answers.
        def structured(match):
            def walk(value):
                if isinstance(value, dict):
                    return {k: (language if k == "inLanguage" else walk(v)) for k, v in value.items()}
                if isinstance(value, list):
                    return [walk(v) for v in value]
                if isinstance(value, str):
                    if value.startswith("https://itgla.com/"):
                        route = value.removeprefix("https://itgla.com/")
                        if not route or route.split("#")[0] in pages:
                            return value.replace("https://itgla.com/", f"https://itgla.com/{language}/", 1)
                    return values.get(value, value)
                return value
            try:
                return '<script type="application/ld+json">' + json.dumps(walk(json.loads(match[1])), ensure_ascii=False) + '</script>'
            except json.JSONDecodeError:
                return match[0]
        german = re.sub(r'<script type="application/ld\+json">(.*?)</script>', structured, german, flags=re.S)
        (output / filename).write_text(german, encoding="utf-8")
        missing.update(parser.missing)
    (site / f"locale-{language}.js").write_text(f'window.ITGLA_{language.upper()} = ' + json.dumps(values, ensure_ascii=False) + ';\n', encoding="utf-8")
    (ROOT / "output").mkdir(exist_ok=True)
    (ROOT / f"output/website-untranslated-{language}.json").write_text(json.dumps(sorted(missing), ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Generated {len(pages)} {language} pages; {len(missing)} longer source strings need review.")


def build_discovery_links() -> None:
    site = ROOT / "website"
    sitemap = site / "sitemap.xml"
    xml = sitemap.read_text(encoding="utf-8")
    xml = re.sub(r'\s*<url><loc>https://itgla.com/(?:de|fr)/.*?</url>', '', xml)
    entries = re.findall(r'<loc>(https://itgla.com/(?!de/|fr/)[^<]*)</loc>', xml)
    additions = ''.join('\n  <url><loc>' + url.replace('https://itgla.com/', f'https://itgla.com/{language}/', 1) + '</loc></url>' for language in ("de", "fr") for url in entries)
    xml = re.sub(r'\s*</urlset>', additions + '\n</urlset>', xml)
    sitemap.write_text(xml, encoding="utf-8")
    llms = site / "llms.txt"
    text = re.split(r'\n## (?:German|French) pages', llms.read_text(encoding="utf-8"))[0]
    for language, heading in (("de", "German"), ("fr", "French")):
        text += f'\n## {heading} pages\n' + '\n'.join('- ' + url.replace('https://itgla.com/', f'https://itgla.com/{language}/', 1) for url in entries) + '\n'
    llms.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    for language in ("de", "fr"):
        values = catalog(language)
        values["en"] = language
        write_po(values, language)
        desktop = ROOT / f"locales/desktop-{language}.json"
        content = json.dumps(values, ensure_ascii=False, indent=2) + '\n'
        if not desktop.exists() or desktop.read_text(encoding="utf-8") != content:
            desktop.write_text(content, encoding="utf-8")
        build_website(language)
    build_discovery_links()
