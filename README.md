# HyperCrunch

![HyperCrunch window with a history of calculations and the variables panel](assets/screenshot.png)

A keyboard-first calculator for Windows, Linux and macOS. Type an expression, press Enter, and keep going from the result. It is a rewrite of [SpeedCrunch](https://speedcrunch.org) in Rust with [egui](https://github.com/emilk/egui).

## What it does

- Shows the result as you type, before you press Enter.
- Keeps a history. Up and Down step through earlier inputs. Click a line to edit it again, or a result to insert it.
- Stores variables: `x = 3`.
- Stores your own functions: `f(x) = x^2 + 1`.
- Keeps the last result in `ans`. A line that starts with `+`, `*`, `/` or `^` continues from it.

## Syntax

| Input | Result |
|---|---|
| `1 + 2 * 3` | `7` |
| `2^10` | `1024` |
| `2pi` | `6.28318530717959` |
| `3(4 + 1)` | `15` |
| `5!` | `120` |
| `50%` | `0.5` |
| `7 mod 3` | `1` |
| `0xff + 0b101` | `260` |
| `log(2; 8)` | `3` |
| `x = 3` | `x = 3` |
| `hyp(a; b) = sqrt(a^2 + b^2)` | `hyp defined` |
| `hyp(x; 4)` | `5` |

Arguments are separated by `;` or `,`.

Constants: `pi`, `e`.

Functions: `sqrt` `cbrt` `abs` `sgn` `exp` `ln` `lg` `lb` `log` `sin` `cos` `tan` `asin` `acos` `atan` `sinh` `cosh` `tanh` `floor` `ceil` `round` `trunc` `frac` `min` `max` `sum` `average` `mod` `gcd` `ncr` `radians` `degrees`.

Trigonometry uses radians or degrees. Switch with the Rad and Deg buttons.

## Build and run

You need [Rust](https://rustup.rs) 1.95 or later.

```sh
cargo run --release
```

On Linux, install the windowing libraries first:

```sh
sudo apt-get install libxkbcommon-dev libwayland-dev
```

On macOS, `make install` builds the app and puts `HyperCrunch.app` in `~/Applications`, where Spotlight finds it. `make uninstall` removes it.

Run the tests with `cargo test`.

## Limits

- Numbers are 64-bit floats, shown with up to 15 significant digits. There is no arbitrary precision.
- History and variables are not saved between runs.
- No units, complex numbers, or hex and binary output.

## Layout

- `src/engine.rs`: the lexer, parser and evaluator, with the tests.
- `src/main.rs`: the window.
