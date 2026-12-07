# Какой CSS работает

Проверено сравнением с Chrome, если не сказано иное.

| Что | Состояние |
|---|---|
| Раскладка: block, flex, `position`, `z-index` | работает |
| Grid | работает в примерах, с Chrome не сравнивался |
| Рамки всех видов, скругления, `outline` | работает |
| `outline-offset` | нет |
| `box-shadow`, внешняя и внутренняя | работает |
| Градиенты: линейные, радиальные, конические, повторяющиеся | работает |
| Картинки, повторяющийся фон, `object-fit`, `image-rendering: pixelated` | работает |
| SVG: контуры, обводки, градиенты | работает |
| `transform`: сдвиг, поворот, масштаб, наклон | работает |
| `overflow: hidden` со скруглением | работает, в том числе вложенное |
| `opacity` у блока | работает; перекрывающиеся дети просвечивают друг сквозь друга |
| `opacity` у строчного элемента | нет |
| Жирность, курсив, подчёркивание, `letter-spacing`, `text-transform` | работает |
| Шрифты с плавной жирностью (variable) | работает |
| `text-shadow`, в том числе с размытием | работает |
| `text-overflow: ellipsis` | нет, текст просто обрезается |
| Фон у строчного элемента | цвет есть, но без `padding` и `border-radius`; поможет `display: inline-block` |
| `filter`, `backdrop-filter`, маски, `background-clip: text` | нет |
| `transition` | работает |
| `@keyframes`, `animation` | работает, с Chrome не сравнивалось |
| `:hover`, `:active`, `:focus`, `:focus-visible`, `:checked`, `:disabled` | работает |
| `cursor` | работает; своей картинкой нельзя |
| `overflow: scroll` | работает: колесо, тачпад, палец, полоса прокрутки; полоса видна, пока список движется |
| `scrollbar-color`, `scrollbar-width` | работает |

| Поля | Состояние |
|---|---|
| `input type="text"`, `textarea`, `maxlength` | работает |
| `input type="checkbox"` | работает; цвет галочки задаёт `color`, а не `accent-color` |
| `placeholder` | нет |
| `input type="password"` | текст не скрывается |
| `select`, `input type="range"` | нет |
| Отмена набора (Ctrl+Z) | нет |

Строки текста могут стоять на пиксель выше, чем в браузере.
