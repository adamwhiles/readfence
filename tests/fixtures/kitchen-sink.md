---
title: Kitchen Sink
tags: [test]
---

<p align="center"><img src="https://readfence.com/screenshot.png" width="200" alt="logo"></p>

# Kitchen Sink

[![License](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Build](https://img.shields.io/badge/build-passing-green.svg)](x) [![Platform](https://img.shields.io/badge/platform-mac-blue.svg)](y)

## Table of contents

- [Lists](#lists)
- [Code](#code)
- [Other doc](./other.md)

A paragraph with **bold**, *italic*, `inline code`, ~~strike~~, and a [link](https://example.com). Press <kbd>Ctrl</kbd>+<kbd>C</kbd> to copy. H<sub>2</sub>O.

> A plain quote.
>
> > A nested quote.

> [!WARNING]
> An alert with a list:
> - one
> - two

## Lists

1. First
   - nested bullet
     - deeper
   ```sh
   echo "code inside a list item"
   ```
2. Second

- [x] done task
- [ ] open task

## Code

```rust
fn main() {
    // a comment
    let greeting: &str = "hello";
    println!("{greeting}, {}", 42);
}
```

| Left | Center | Right |
|:-----|:------:|------:|
| `a`  | **b**  | 1     |
| long cell with a [link](https://example.com) | x | 2 |

<details>
<summary>Click to expand</summary>

Hidden content here.

</details>

Footnote ref[^1].

[^1]: The footnote text.

##### Heading five
###### Heading six

![local missing](./nope.png)
