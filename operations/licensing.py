"""Optional Gumroad license verification. Disabled until the owner configures offers.

Never store license keys or make real payments. Verification uses the provider's
HTTPS API and does not replace subscription lifecycle reconciliation.
"""
import hashlib
import json
from pathlib import Path
import time
from urllib.parse import urlencode, urlsplit
from urllib.request import Request, build_opener, ProxyHandler, HTTPRedirectHandler

TIERS = {"free", "pro", "team"}


def configuration(directory):
    path = Path(directory) / "offers.json"
    if not path.exists():
        return {"enabled": False, "offers": []}
    if path.stat().st_size > 65536:
        raise ValueError("Offer configuration too large")
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict) or type(data.get("enabled")) is not bool or not isinstance(data.get("offers"), list):
        raise ValueError("Invalid offer configuration")
    seen = set()
    for offer in data["offers"]:
        if offer.get("tier") not in TIERS - {"free"} or not isinstance(offer.get("product_id"), str) or not offer["product_id"] or len(offer["product_id"]) > 200:
            raise ValueError("Invalid Gumroad product mapping")
        if offer["product_id"] in seen:
            raise ValueError("Duplicate Gumroad product")
        seen.add(offer["product_id"])
        parsed = urlsplit(offer.get("url", ""))
        if parsed.scheme != "https" or not parsed.hostname or parsed.username or parsed.password:
            raise ValueError("Invalid public checkout URL")
    return data


def verify(product_id, license_key, config, transport=None):
    if not config["enabled"]:
        raise ValueError("Commercial offers are not enabled")
    offer = next((o for o in config["offers"] if o["product_id"] == product_id), None)
    if not offer or not isinstance(license_key, str) or not 8 <= len(license_key) <= 512:
        raise ValueError("Unknown product or invalid license")
    body = urlencode({"product_id": product_id, "license_key": license_key, "increment_uses_count": "false"}).encode()
    if transport is None:
        class NoRedirect(HTTPRedirectHandler):
            def redirect_request(self, *_args, **_kwargs):
                return None
        request = Request("https://api.gumroad.com/v2/licenses/verify", body,
                          {"Content-Type": "application/x-www-form-urlencoded"}, method="POST")
        with build_opener(ProxyHandler({}), NoRedirect()).open(request, timeout=12) as response:
            raw = response.read(65537)
            if len(raw) > 65536:
                raise ValueError("Provider response too large")
            result = json.loads(raw)
    else:
        result = transport(body)
    purchase = result.get("purchase", {})
    if result.get("success") is not True or purchase.get("product_id") != product_id:
        raise ValueError("License was not verified")
    if any(purchase.get(key) for key in ("refunded", "chargebacked", "disputed", "subscription_ended_at", "subscription_failed_at", "subscription_cancelled_at")):
        raise ValueError("License is refunded, disputed, cancelled or inactive")
    return {"tier": offer["tier"], "product_id": product_id, "sale_id": str(purchase.get("sale_id", ""))[:200],
            "verified_at": int(time.time()), "fingerprint": hashlib.sha256(license_key.encode()).hexdigest()}
