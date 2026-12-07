//! Finds mistakes in stylesheets.

use hudml_core::css::problems;

fn lines(css: &str) -> Vec<u32> {
    problems(css).iter().map(|p| p.line).collect()
}

#[test]
fn good_css_has_no_problems() {
    let css = "@import \"x.css\"; @import url(y.css) screen;
        @font-face { font-family: X; src: url(x.ttf); font-weight: 100 900 }
        :root { --main: #123 }
        .a { display: grid; grid-template-columns: 1fr 2fr; color: var(--main); transition: width .3s ease }
        .a:hover > b::before { content: 'x'; transform: rotate(3deg) translate(1px, 2px) }
        @media (max-width: 100px) { .a { display: flex; gap: 3px } }
        @keyframes x { from { opacity: 0 } to { opacity: 1 } }";
    assert!(problems(css).is_empty(), "{:?}", problems(css));
}

#[test]
fn misspelled_property_is_found() {
    let found = problems("a {\n  color: red;\n  colr: red;\n}");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].line, 3);
    assert!(found[0].message.contains("colr"), "{}", found[0].message);
}

#[test]
fn wrong_value_is_found() {
    assert_eq!(lines("a {\n width: 10 px }\nb { color: rde }"), [2, 3]);
}

#[test]
fn broken_selector_is_found() {
    assert_eq!(lines("a { color: red }\na >> { color: red }"), [2]);
}

#[test]
fn properties_for_other_browsers_are_fine() {
    assert_eq!(lines("a { -webkit-font-smoothing: antialiased; -moz-nothing: 1 }"), []);
}

#[test]
fn property_that_has_no_effect_is_found() {
    let found = problems("/* filter: none */\na { color: red;\n  text-overflow: ellipsis; }\nb{filter:blur(2px)}\n.filter:hover { color: red }");
    assert_eq!(found.iter().map(|p| p.line).collect::<Vec<_>>(), [3, 4], "{found:?}");
    assert!(found[0].message.contains("text-overflow"));
}
