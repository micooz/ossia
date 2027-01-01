"""Bundle local assets and snapshot data for offline use."""

from pathlib import Path

from samples import BENCH, canonical

HERE = Path(__file__).parent


def page(name, data):
    assets = BENCH.parent / "packages/desktop/src/main/assets"
    template = (HERE / f"{name}.html").read_text()
    styles = ["report", "tables", "navigation", name, "preview"]
    scripts = ["report", "audition", "preview"]
    if name == "iterations":
        scripts.append("comparison")
    scripts.append(name)
    return (
        template.replace("<!--__ICON__-->", (assets / "ossia-icon.svg").read_text())
        .replace("<!--__LOGO__-->", (assets / "ossia-logo.svg").read_text())
        .replace("/*__CSS__*/", "\n".join((HERE / f"{s}.css").read_text() for s in styles))
        .replace("/*__APP__*/", "\n".join((HERE / f"{s}.js").read_text() for s in scripts))
        .replace("__DATA__", canonical(data).replace("<", r"\u003c"))
    )
