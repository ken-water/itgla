"""Author French catalogs from public application copy; never send workspace data.

This is an opt-in authoring utility, not a build/runtime network dependency.
Machine-translated prose still requires native editorial and legal review.
"""
import concurrent.futures
import json
import re
import time
import urllib.parse
import urllib.request

from localization import ROOT, website_catalog


def translate(batch):
    source = batch[0] if len(batch) == 1 else "\n".join(f"[[{i:04d}]] {key}" for i, key in enumerate(batch))
    url = "https://translate.google.com/translate_a/single?" + urllib.parse.urlencode(
        {"client": "gtx", "sl": "en", "tl": "fr", "dt": "t", "q": source})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(url, timeout=25) as response:
                payload = json.load(response)
            result = "".join(part[0] or "" for part in payload[0])
            if len(batch) == 1:
                return {batch[0]: result.strip()}
            matches = list(re.finditer(r"\[\[\s*(\d{4})\s*\]\]", result))
            if len(matches) != len(batch):
                middle = len(batch) // 2
                return {**translate(batch[:middle]), **translate(batch[middle:])}
            values = {}
            for index, match in enumerate(matches):
                end = matches[index + 1].start() if index + 1 < len(matches) else len(result)
                translated = result[match.end():end].strip()
                key = batch[int(match[1])]
                if sorted(re.findall(r"\{[^{}]*\}", key)) != sorted(re.findall(r"\{[^{}]*\}", translated)):
                    raise ValueError("Translation placeholders changed")
                values[key] = translated
            return values
        except Exception:
            if attempt == 2:
                raise
            time.sleep(attempt + 1)


if __name__ == "__main__":
    destination = ROOT / "locales/fr.json"
    values = json.loads(destination.read_text(encoding="utf-8")) if destination.exists() else {}
    pending = [key for key in website_catalog() if key not in values and key != "en"]
    batches, batch, size = [], [], 0
    for key in pending:
        if batch and size + len(key) > 1900:
            batches.append(batch)
            batch, size = [], 0
        batch.append(key)
        size += len(key) + 12
    if batch:
        batches.append(batch)
    print(f"Translating {len(pending)} public strings in {len(batches)} batches", flush=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
        futures = [pool.submit(translate, batch) for batch in batches]
        failures = []
        for future in concurrent.futures.as_completed(futures):
            try:
                values.update(future.result())
                destination.write_text(json.dumps(values, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            except Exception as error:
                failures.append(str(error))
    print(f"Saved {len(values)} French translations; failed batches: {len(failures)}", flush=True)
    if failures:
        print("\n".join(failures))
        raise SystemExit(1)
