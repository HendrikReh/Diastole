"""Offline local links, page assets and privacy declarations."""

from html.parser import HTMLParser
from pathlib import Path
import plistlib
import re
from urllib.parse import urlsplit, unquote

ROOT = Path(__file__).resolve().parents[1]


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links = []
        self.ids = set()

    def handle_starttag(self, tag, attrs):
        for key, value in attrs:
            if key in ("href", "src", "poster") and value:
                self.links.append(value)
            if key == "id":
                self.ids.add(value)


def parse(path):
    text = path.read_text()
    if path.suffix == ".html":
        page = Page()
        page.feed(text)
        return page.links, page.ids
    text = re.sub(r"(?ms)^```.*?^```", "", text)
    ids = {re.sub(r"[^\w -]", "", title.lower()).replace(" ", "-")
           for title in re.findall(r"^#+ (.+)$", text, re.M)}
    return re.findall(r"\[[^\]\n]*\]\(([^) ]+)\)", text), ids


def links(root):
    pages = [*root.glob("*.md"), *(root / "docs").rglob("*.md"), *(root / "pages").glob("*.html"),
             root / "assets/levels/README.md"]
    index = {page: parse(page) for page in pages if page.is_file()}
    for page, (targets, _) in index.items():
        for target in targets:
            url = urlsplit(target)
            if url.scheme or url.netloc:
                continue
            path = (page.parent / unquote(url.path)).resolve() if url.path else page
            if not path.is_relative_to(root) or not path.exists():
                raise ValueError(f"{page.name} missing local target {target}")
            if re.fullmatch(r"L[1-9]\d*(?:-L[1-9]\d*)?", url.fragment):
                continue
            if url.fragment and path in index and unquote(url.fragment) not in index[path][1]:
                raise ValueError(f"{page.name} missing anchor {target}")


def privacy(root):
    manifest = plistlib.loads((root / "tools/ios/PrivacyInfo.xcprivacy").read_bytes())
    if (manifest["NSPrivacyTracking"] is not False or manifest["NSPrivacyTrackingDomains"]
            or manifest["NSPrivacyCollectedDataTypes"]):
        raise ValueError("Review collection and tracking disclosures in About and privacy.html")
    reasons = {entry["NSPrivacyAccessedAPIType"]: entry["NSPrivacyAccessedAPITypeReasons"]
               for entry in manifest["NSPrivacyAccessedAPITypes"]}
    if reasons != {"NSPrivacyAccessedAPICategoryFileTimestamp": ["C617.1"],
                   "NSPrivacyAccessedAPICategorySystemBootTime": ["35F9.1"]}:
        raise ValueError("Review privacy manifest reasons")
    if "<key>ITSAppUsesNonExemptEncryption</key><false/>" not in (root / "tools/ios.sh").read_text():
        raise ValueError("Review encryption disclosure")
    for path in ["pages/privacy.html", "pages/help.html"]:
        for label in ["Review Bug Report", "Copy Report"]:
            if label not in (root / path).read_text():
                raise ValueError(f"{path} missing report step {label}")


if __name__ == "__main__":
    links(ROOT)
    privacy(ROOT)
