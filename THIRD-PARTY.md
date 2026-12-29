# Сторонні джерела

- Протокол, таблиці клавіш, розкладка й тайминги ефектів AULA F75: https://github.com/marcoslor/Aula-F87-Controller (MIT, текст нижче).
- Ідея програми й обмін із Logitech G305 (`src/mouse.rs` — порт `src/hidpp.rs`): https://github.com/avana7399/periphctl. Ліцензії в тому репозиторії не вказано.
- Протокол Logitech G325: https://github.com/Sapd/HeadsetControl. Використано лише опис обміну, код власний.
- Бібліотеки Rust (wgpu, egui, winit, glam, resvg та інші) перелічено в `Cargo.toml`; їхні ліцензії — у самих пакунках на crates.io.

```
MIT License

Copyright (c) 2026 Marcos Rios

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
