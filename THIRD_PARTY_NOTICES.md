# Уведомления сторонних компонентов

ORB ARENA содержит или использует следующие сторонние компоненты. Каждый компонент
распространяется на условиях собственной лицензии; тексты лицензий лежат в каталоге
[`licenses/`](licenses/).

## Шрифты

Шрифты в `assets/fonts/` распространяются по лицензии SIL Open Font License 1.1.
Тексты лицензий с копирайтом и зарезервированными именами:

- **JetBrains Mono SemiBold** — © 2020 The JetBrains Mono Project Authors; см. [`licenses/OFL-JetBrainsMono.txt`](licenses/OFL-JetBrainsMono.txt).
- **Play** (Regular, Bold) — © 2011 Jonas Hecksher, Playtypes, e-types AS; см. [`licenses/OFL-Play.txt`](licenses/OFL-Play.txt).
- **Russo One** — © 2011–2012 Jovanny Lemonad; см. [`licenses/OFL-RussoOne.txt`](licenses/OFL-RussoOne.txt).

## Godot Engine

Готовый установщик содержит **Godot Engine 4.7.2** (MIT), © 2014–present Godot Engine
contributors, © 2007–2014 Juan Linietsky, Ariel Manzur. Текст лицензии —
[`licenses/MIT-Godot.txt`](licenses/MIT-Godot.txt). Исходный код: https://github.com/godotengine/godot.

## Rust-зависимости

Игровая библиотека `orb_arena.dll` собрана из Rust-кода и зависимостей, закреплённых
в `Cargo.lock`. Список всех пакетов с версиями и SPDX-идентификаторами лицензий —
[`licenses/RUST-DEPENDENCIES.md`](licenses/RUST-DEPENDENCIES.md).

Основные группы лицензий:

- **Mozilla Public License 2.0** — `godot`, `godot-*`, `gdextension-api`; см. [`licenses/MPL-2.0.txt`](licenses/MPL-2.0.txt). Исходный код этих пакетов доступен на crates.io и в репозитории https://github.com/godot-rust/gdext.
- **MIT / Apache-2.0** — большинство остальных пакетов; см. [`licenses/MIT.txt`](licenses/MIT.txt) и [`licenses/Apache-2.0.txt`](licenses/Apache-2.0.txt).
- **BSD-3-Clause** — `neli`, `neli-proc-macros`; см. [`licenses/BSD-3-Clause.txt`](licenses/BSD-3-Clause.txt).
- **Unlicense / MIT** — `byteorder`, `memchr`; см. [`licenses/Unlicense.txt`](licenses/Unlicense.txt) и [`licenses/MIT.txt`](licenses/MIT.txt).
- **Unicode-3.0** — `unicode-ident`; см. [`licenses/Unicode-3.0.txt`](licenses/Unicode-3.0.txt).
- **Apache-2.0 WITH LLVM-exception** — `linux-raw-sys`; см. [`licenses/Apache-2.0.txt`](licenses/Apache-2.0.txt).

Исходные тексты пакетов доступны по адресам `https://crates.io/crates/<имя>/<версия>`,
а также в кэше Cargo после сборки. Авторские права принадлежат участникам соответствующих
проектов.

## Инструменты сборки

- **Rust (rustup/cargo)** — только инструмент сборки, в установщик не входит.
- **WiX Toolset 3.14.1** — только инструмент сборки установщика, в установщик не входит.
- **Godot Engine** — движок, упакованный в установщик (см. выше).

## Лицензия проекта

Собственный код ORB ARENA распространяется по лицензии MIT; см. [`LICENSE`](LICENSE).
