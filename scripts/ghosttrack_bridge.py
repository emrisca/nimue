#!/usr/bin/env python3
"""
Non-interactive CLI bridge for HunxByts/GhostTrack.
Accepts standard CLI flags (--mode ip|phone|username --target <value>)
and prints clean structured JSON to stdout without interactive prompts or ANSI art.
"""

import argparse
import concurrent.futures
import json
import os
import subprocess
import sys
import urllib.parse

import requests

try:
    import phonenumbers
    from phonenumbers import carrier, geocoder, timezone
except ImportError:
    phonenumbers = None

SOCIAL_MEDIA = [
    {"url": "https://www.facebook.com/{}", "name": "Facebook"},
    {"url": "https://www.twitter.com/{}", "name": "Twitter"},
    {"url": "https://www.instagram.com/{}", "name": "Instagram"},
    {"url": "https://www.linkedin.com/in/{}", "name": "LinkedIn"},
    {"url": "https://www.github.com/{}", "name": "GitHub"},
    {"url": "https://www.pinterest.com/{}", "name": "Pinterest"},
    {"url": "https://www.tumblr.com/{}", "name": "Tumblr"},
    {"url": "https://www.youtube.com/{}", "name": "YouTube"},
    {"url": "https://soundcloud.com/{}", "name": "SoundCloud"},
    {"url": "https://www.snapchat.com/add/{}", "name": "Snapchat"},
    {"url": "https://www.tiktok.com/@{}", "name": "TikTok"},
    {"url": "https://www.behance.net/{}", "name": "Behance"},
    {"url": "https://www.medium.com/@{}", "name": "Medium"},
    {"url": "https://www.quora.com/profile/{}", "name": "Quora"},
    {"url": "https://www.flickr.com/people/{}", "name": "Flickr"},
    {"url": "https://www.twitch.tv/{}", "name": "Twitch"},
    {"url": "https://www.dribbble.com/{}", "name": "Dribbble"},
    {"url": "https://www.ello.co/{}", "name": "Ello"},
    {"url": "https://www.producthunt.com/@{}", "name": "Product Hunt"},
    {"url": "https://www.telegram.me/{}", "name": "Telegram"},
]


def get_version(repo_path: str | None) -> str:
    if repo_path and os.path.isdir(repo_path):
        try:
            sha = (
                subprocess.check_output(
                    ["git", "rev-parse", "--short", "HEAD"],
                    cwd=repo_path,
                    stderr=subprocess.DEVNULL,
                )
                .decode()
                .strip()
            )
            if sha:
                return f"GhostTrack {sha}"
        except Exception:
            pass
    return "GhostTrack bridge 1.0.0"


def lookup_ip(target: str) -> dict:
    encoded = urllib.parse.quote(target.strip(), safe=".:")
    resp = requests.get(f"http://ipwho.is/{encoded}", timeout=12)
    resp.raise_for_status()
    data = resp.json()

    if data.get("success") is False:
        raise RuntimeError(data.get("message") or f"IP lookup failed for {target}")

    items = []

    def add(group: str, key: str, value):
        if value is None or value == "":
            return
        items.append({"group": group, "key": key, "value": str(value)})

    add("IP", "IP Address", data.get("ip") or target)
    add("IP", "Type", data.get("type"))
    add("Location", "Country", data.get("country"))
    add("Location", "Country Code", data.get("country_code"))
    add("Location", "Region", data.get("region"))
    add("Location", "Region Code", data.get("region_code"))
    add("Location", "City", data.get("city"))
    add("Location", "Postal", data.get("postal"))
    add("Location", "Continent", data.get("continent"))
    add("Location", "Capital", data.get("capital"))
    add("Location", "Calling Code", data.get("calling_code"))
    add("Location", "EU Member", data.get("is_eu"))

    # Use GPSLatitude / GPSLongitude keys so Nimue's Maps banner triggers automatically
    add("GPS", "GPSLatitude", data.get("latitude"))
    add("GPS", "GPSLongitude", data.get("longitude"))

    conn = data.get("connection") or {}
    add("Network", "ASN", conn.get("asn"))
    add("Network", "ISP", conn.get("isp"))
    add("Network", "Organization", conn.get("org"))
    add("Network", "Domain", conn.get("domain"))

    tz = data.get("timezone") or {}
    add("Timezone", "Timezone ID", tz.get("id"))
    add("Timezone", "Abbreviation", tz.get("abbr"))
    add("Timezone", "UTC Offset", tz.get("utc"))
    add("Timezone", "Current Time", tz.get("current_time"))
    add("Timezone", "DST", tz.get("is_dst"))

    return {"mode": "ip", "target": target, "items": items}


def lookup_phone(target: str, default_region: str) -> dict:
    if phonenumbers is None:
        raise RuntimeError("phonenumbers package is not installed in this Python environment")

    parsed = phonenumbers.parse(target.strip(), default_region.upper() or "US")
    region_code = phonenumbers.region_code_for_number(parsed)
    operator = carrier.name_for_number(parsed, "en")
    location = geocoder.description_for_number(parsed, "en")
    is_valid = phonenumbers.is_valid_number(parsed)
    is_possible = phonenumbers.is_possible_number(parsed)
    intl_fmt = phonenumbers.format_number(
        parsed, phonenumbers.PhoneNumberFormat.INTERNATIONAL
    )
    e164_fmt = phonenumbers.format_number(parsed, phonenumbers.PhoneNumberFormat.E164)
    tz_list = ", ".join(timezone.time_zones_for_number(parsed))

    num_type = phonenumbers.number_type(parsed)
    type_labels = {
        phonenumbers.PhoneNumberType.MOBILE: "Mobile",
        phonenumbers.PhoneNumberType.FIXED_LINE: "Fixed Line",
        phonenumbers.PhoneNumberType.FIXED_LINE_OR_MOBILE: "Fixed Line or Mobile",
        phonenumbers.PhoneNumberType.VOIP: "VoIP",
        phonenumbers.PhoneNumberType.TOLL_FREE: "Toll Free",
        phonenumbers.PhoneNumberType.PREMIUM_RATE: "Premium Rate",
    }
    type_str = type_labels.get(num_type, "Other")

    items = [
        {"group": "Phone", "key": "Valid Number", "value": str(is_valid)},
        {"group": "Phone", "key": "Possible Number", "value": str(is_possible)},
        {"group": "Phone", "key": "Number Type", "value": type_str},
        {"group": "Phone", "key": "Carrier", "value": operator or "Unknown"},
        {"group": "Location", "key": "Location", "value": location or "Unknown"},
        {"group": "Location", "key": "Region Code", "value": region_code or "Unknown"},
        {"group": "Location", "key": "Timezone", "value": tz_list or "Unknown"},
        {"group": "Format", "key": "International", "value": intl_fmt},
        {"group": "Format", "key": "E.164", "value": e164_fmt},
        {"group": "Format", "key": "Country Code", "value": f"+{parsed.country_code}"},
        {"group": "Format", "key": "National Number", "value": str(parsed.national_number)},
    ]

    return {"mode": "phone", "target": target, "items": items}


def check_one_site(site: dict, username: str) -> dict:
    url = site["url"].format(urllib.parse.quote(username, safe=""))
    headers = {
        "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36"
    }
    try:
        resp = requests.get(url, headers=headers, timeout=8, allow_redirects=True)
        found = resp.status_code == 200
        return {
            "site": site["name"],
            "url": url,
            "status": "Found" if found else "Not Found",
            "http_status": resp.status_code,
        }
    except Exception:
        return {
            "site": site["name"],
            "url": url,
            "status": "Error",
            "http_status": None,
        }


def lookup_username(target: str) -> dict:
    items = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=10) as pool:
        futures = [pool.submit(check_one_site, s, target.strip()) for s in SOCIAL_MEDIA]
        for fut in concurrent.futures.as_completed(futures):
            items.append(fut.result())
    items.sort(key=lambda r: (0 if r["status"] == "Found" else 1, r["site"]))
    return {"mode": "username", "target": target, "items": items}


def main():
    parser = argparse.ArgumentParser(description="Non-interactive GhostTrack CLI bridge")
    parser.add_argument("--version", action="store_true", help="Print GhostTrack version")
    parser.add_argument("--mode", choices=["ip", "phone", "username"], default="ip")
    parser.add_argument("--target", type=str, default="")
    parser.add_argument("--region", type=str, default="US")
    parser.add_argument("--repo", type=str, default=None)
    args = parser.parse_args()

    if args.version:
        print(get_version(args.repo))
        return

    if not args.target.strip():
        print("Error: --target is required", file=sys.stderr)
        sys.exit(2)

    try:
        if args.mode == "ip":
            result = lookup_ip(args.target)
        elif args.mode == "phone":
            result = lookup_phone(args.target, args.region)
        else:
            result = lookup_username(args.target)
        print(json.dumps(result))
    except Exception as exc:
        print(f"GhostTrack error: {exc}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
