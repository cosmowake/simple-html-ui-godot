# Which CSS works

Compared with Chrome, unless it says otherwise.

| What | |
|---|---|
| Layout: block, flex, `position`, `z-index` | works |
| Grid | works in the examples, not compared with Chrome |
| All kinds of borders, rounded corners, `outline` | works |
| `outline-offset` | no |
| `box-shadow`, outside and inside | works |
| Gradients: linear, radial, conic, repeating | works |
| Images, repeating backgrounds, `object-fit`, `image-rendering: pixelated` | works |
| SVG: shapes, strokes, gradients | works |
| `transform`: move, turn, scale, skew | works |
| `overflow: hidden` with rounded corners | works, also inside one another |
| `opacity` of a block | works; children that overlap show through one another |
| `opacity` of an inline element | no |
| Bold, italic, underline, `letter-spacing`, `text-transform` | works |
| Variable fonts | works |
| `text-shadow`, also blurred | works |
| `text-overflow: ellipsis` | works for one line of text in a block, without pictures in it and without flex or grid |
| Background of an inline element | color only, without `padding` and `border-radius`; use `display: inline-block` |
| `filter`, `backdrop-filter`, masks, `background-clip: text` | no |
| `transition` | works |
| `@keyframes`, `animation` | works, not compared with Chrome |
| `:hover`, `:active`, `:focus`, `:focus-visible`, `:checked`, `:disabled` | works |
| `cursor` | works, but not with your own image |
| `overflow: scroll` | works with wheel, trackpad, finger and scrollbar; the bar can be seen while the list moves |
| `scrollbar-color`, `scrollbar-width` | works |

| Fields | |
|---|---|
| `input type="text"`, `textarea`, `maxlength` | works |
| `input type="checkbox"` | works; its color is `color`, not `accent-color` |
| `placeholder` | works; its color is that of `::before`, not `::placeholder` |
| `input type="password"` | works |
| `input type="range"` | works; [how to style it](guide.md#sliders-and-lists) |
| `select` | works, but not with `multiple`; [how to style it](guide.md#sliders-and-lists) |
| Undo (Ctrl+Z) | works |

Lines of text can be a pixel higher than in a browser.
