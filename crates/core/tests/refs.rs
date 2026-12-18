use simple_html_ui_core::refs::refs;

#[test]
fn finds_what_a_page_names() {
    let html = r#"<link rel=stylesheet href="a.css"><img src='b c.png'><img src=c.png><IMG alt="" SRC = "d.png">
        <style>@import "e.css"; @import url(f.css); p { background: url( "g.png" ), url('h.png'), URL(i.png) }</style>"#;
    let mut found = refs(html);
    found.sort();
    assert_eq!(found, ["a.css", "b c.png", "c.png", "d.png", "e.css", "f.css", "g.png", "h.png", "i.png"]);
}

#[test]
fn leaves_out_what_is_not_a_file() {
    assert!(refs("<a href='#top'><a href=''><a href='https://x.y/z'><img src='data:image/png;base64,AA=='><p>src=").is_empty());
}

#[test]
fn names_each_once() {
    assert_eq!(refs("url(a.png) url(a.png)"), ["a.png"]);
}

#[test]
fn survives_anything() {
    for text in ["url(", "url('", "src=\"", "@import", "href=\u{441}", "url(\u{441}\u{441}\u{441}"] {
        refs(text);
    }
}
