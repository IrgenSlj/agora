//! The tab page: the wordmark, a tab for each view drawn beside it and a switch between dark
//! and bright. Each view opens in a frame; the page holds no data of its own.

use crate::{head, wordmark};

/// The tab page's script, its own source.
pub(crate) const SCRIPT: &str = include_str!("tabs.js");

/// The views, each a file beside the tab page: its anchor, its name and its file.
pub(crate) const VIEWS: [(&str, &str, &str); 6] = [
    ("overview", "Overview", "overview.html"),
    ("stack", "Stack", "stack.html"),
    ("cube", "Cube", "cube.html"),
    ("june", "June", "june.html"),
    ("mcp", "MCP", "mcp.html"),
    ("slides", "Slides", "slides.html"),
];

/// The bar above the frames, adapted to a phone below 760 pixels.
const CSS: &str = "\
html,body{height:100%}
body{padding:0;display:flex;flex-direction:column;overflow:hidden;font-family:ui-sans-serif,system-ui,sans-serif}
header.bar,main.views{max-width:none;margin:0}
header.bar{display:flex;align-items:center;gap:8px 20px;padding:8px 14px;border-top:0;border-bottom:1px solid var(--line);flex-wrap:wrap;background:var(--panel)}
header.bar h1{line-height:1}
header.bar .wordmark{width:auto;height:34px;margin:0}
nav{display:flex;gap:4px;overflow-x:auto;scrollbar-width:none}
nav a{position:relative;flex:none;display:inline-flex;align-items:center;min-height:34px;padding:0 14px 0 24px;color:var(--dim);text-decoration:none;border-radius:17px 3px 3px 17px}
nav a::before{content:\"\";position:absolute;left:9px;top:50%;width:7px;height:14px;margin-top:-7px;border-radius:7px 0 0 7px;background:var(--line)}
nav a:hover,nav a[aria-current]{color:var(--text);background:var(--raised)}
nav a[aria-current]::before{background:var(--accent);box-shadow:0 0 8px var(--accent)}
nav a[aria-current]::after{content:\"\";position:absolute;left:24px;right:14px;bottom:4px;height:2px;background:var(--accent);box-shadow:0 0 8px var(--accent),0 0 2px var(--accent)}
.meta{margin-left:auto;display:flex;gap:10px}
button{font:inherit;color:var(--text);background:var(--raised);border:1px solid var(--line);min-height:34px;padding:0 14px;border-radius:17px 3px 3px 17px;cursor:pointer}
button[hidden]{display:none}
button:hover{border-color:var(--accent);box-shadow:0 0 14px color-mix(in srgb,var(--accent) 30%,transparent)}
a:focus-visible,button:focus-visible{outline:2px solid var(--person);outline-offset:2px}
main.views{flex:1;position:relative}
main.views .hint{padding:24px}
iframe{position:absolute;inset:0;width:100%;height:100%;border:0;display:block;background:var(--bg)}
iframe[hidden]{display:none}
@media(max-width:760px){header.bar{padding:8px 10px 6px}nav{order:3;flex-basis:100%}nav a,button{min-height:40px}}
";

/// The tab page. Without a script it lists the views as plain links.
pub(crate) fn page() -> String {
    let mut out = head(None, CSS);
    let (notice, svg) = wordmark();
    out.push_str(&format!(
        "<header class=\"bar\">\n{notice}\n<h1>{svg}</h1>\n<nav aria-label=\"Views\">"
    ));
    for (id, name, file) in VIEWS {
        out.push_str(&format!(
            "<a href=\"#{id}\" data-file=\"{file}\">{name}</a>"
        ));
    }
    out.push_str("</nav>\n<div class=\"meta\"><button id=\"mode\" type=\"button\" aria-pressed=\"false\" title=\"Dark or bright, for every view\">Bright</button><button id=\"full\" type=\"button\" hidden title=\"Full screen (Esc leaves)\">Full screen</button></div>\n</header>\n");
    let links: Vec<String> = VIEWS
        .iter()
        .map(|(_, name, file)| format!("<a href=\"{file}\">{name}</a>"))
        .collect();
    out.push_str(&format!(
        "<main id=\"views\" class=\"views\"><p class=\"hint\">The views: {}.</p></main>\n",
        links.join(" · ")
    ));
    out.push_str(&format!("<script>\n{SCRIPT}</script>\n</body>\n</html>\n"));
    out
}
