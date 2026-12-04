#!/usr/bin/env python3
"""Takes the home folder's path out of a document OmniGraffle saved.

    python3 corpus/clean_copy.py corpus/probes/NAME.graffle ...

A document made or changed by hand in OmniGraffle has, on each canvas, a
bookmark to the template it was made from (`OutlineStyleURL`), which holds
the path of the home folder of whoever saved it. This takes those out and
writes the document back in the form it had (flat or zipped, XML or
binary), every other file of a zipped one kept. It prints who the document
says made and changed it; that is left alone unless --by gives another
name to put there.

OmniGraffle writes a document again while it is open there, so close it
first, or the bookmark comes back.
"""
import io
import plistlib
import sys
import zipfile


def clean(document, by):
    removed = 0
    for sheet in document.get("Sheets", []):
        if sheet.pop("OutlineStyleURL", None) is not None:
            removed += 1
    was = (document.get("Creator"), document.get("Modifier"))
    if by is not None:
        for key in ("Creator", "Modifier"):
            if key in document:
                document[key] = by
    return removed, was


def form_of(data):
    return plistlib.FMT_BINARY if data[:6] == b"bplist" else plistlib.FMT_XML


def main(arguments):
    by = None
    if "--by" in arguments:
        at = arguments.index("--by")
        by = arguments[at + 1]
        arguments = arguments[:at] + arguments[at + 2:]
    for path in arguments:
        raw = open(path, "rb").read()
        if raw[:2] == b"PK":
            archive = zipfile.ZipFile(io.BytesIO(raw))
            data = archive.read("data.plist")
            document = plistlib.loads(data)
            removed, was = clean(document, by)
            out = io.BytesIO()
            with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as written:
                for entry in archive.infolist():
                    body = archive.read(entry.filename)
                    if entry.filename == "data.plist":
                        body = plistlib.dumps(document, fmt=form_of(data), sort_keys=False)
                    written.writestr(entry, body)
            open(path, "wb").write(out.getvalue())
        else:
            document = plistlib.loads(raw)
            removed, was = clean(document, by)
            open(path, "wb").write(
                plistlib.dumps(document, fmt=form_of(raw), sort_keys=False)
            )
        print(f"{path}: {removed} bookmarks taken out; made by {was[0]!r}, changed by {was[1]!r}")


if __name__ == "__main__":
    main(sys.argv[1:])
