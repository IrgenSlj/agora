#!/usr/bin/env python3
"""Builds the moving drawings: build.py OUT_FOLDER.

Each page is one file: page.html with the pens, the colours of crates/agora-model/theme.json, the
plan files and the compiled Rust inside it. OUT_FOLDER/stills holds the pictures for the slides and
their style, for `agora draw --slides --stills`.
"""
import base64, json, os, pathlib, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
AGORA = HERE.parent / "crates"
OUT = pathlib.Path(sys.argv[1]).resolve()
TARGET = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", HERE / "target"))

PAGES = {
    "june": ("June, one request", ["request"], ["Factory"], [[45, 27]]),
    "mcp": ("MCP as a process", ["confustudio", "ludwig", "june"], ["Factory", "Cube, opened"], [[28, 32], [35, 22]]),
}


def cargo(command, *words):
    subprocess.run(["cargo", command, "--locked", "-q", "--manifest-path", str(HERE / "Cargo.toml"), *words], check=True, cwd=HERE)


def theme():
    colours = json.loads((AGORA / "agora-model/theme.json").read_text())
    rule = lambda mode: f"color-scheme:{mode};" + "".join(f"--{k}:{v};" for k, v in colours[mode].items())
    return (f":root{{{rule('dark')}}}\n@media(prefers-color-scheme:light){{:root:not([data-theme=dark]){{{rule('light')}}}}}\n"
            f":root[data-theme=bright]{{{rule('light')}}}")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    cargo("build", "--lib", "--profile", "small", "--target", "wasm32-unknown-unknown", "-p", "june", "-p", "mcp")
    pens = (HERE / "pens.css").read_text()
    hues = "\n".join(l for l in pens.split("\n") if l.startswith((".h", ".t")) and l[2].isdigit())
    for name, (title, plans, drafts, views) in PAGES.items():
        texts = [(HERE / "plans" / f"{p}.plan").read_text() for p in plans]
        wasm = (TARGET / "wasm32-unknown-unknown/small" / f"{name}.wasm").read_bytes()
        page = (HERE / "page.html").read_text()
        for key, value in {
            "THEME": theme(), "HUES": hues, "PENS": pens, "TITLE": title,
            "SWITCH": (AGORA / "agora-draw/src/theme.js").read_text(),
            "PLANS": json.dumps(texts, ensure_ascii=False).replace("</", "<\\/"),
            "DRAFTS": json.dumps(drafts), "VIEWS": json.dumps(views), "WASM": base64.b64encode(wasm).decode(),
        }.items():
            page = page.replace(f"@{key}@", value)
        (OUT / f"{name}.html").write_text(page)
        print(f"{name}.html  {len(page):,} characters, module {len(wasm):,} bytes")

    stills = OUT / "stills"
    stills.mkdir(exist_ok=True)
    for old in stills.glob("*.svg"):
        old.unlink()
    (stills / "style.css").write_text(pens)
    cargo("run", "--release", "-p", "stills", "--", str(HERE / "plans"), str(stills))


main()
