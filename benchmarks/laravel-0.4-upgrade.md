# Laravel Rust 0.2.0 → 0.4.0 (2026-12-16, Apple M4, Rust 1.100.1)

Same commit, only the Laravel Rust upgrade applied. Clean builds alternated between versions.

| | 0.2.0 | 0.4.0 |
|---|---:|---:|
| Packages in Cargo.lock | 887 | 874 |
| Crates compiled (app) | 571 | 565 |
| Clean release build, wall (median of 3) | 242 s | 262 s |
| Clean release build, total CPU (1 run) | 1619 s | 1818 s |
| Incremental rebuild after editing catalog.rs | 5.3 s | 5.1 s |
| Stripped binary | 41.2 MiB | 44.2 MiB |
| Load + rank 172 projects via models (median of 63) | 0.277 ms | 0.180 ms |
| Upsert 172 projects in one transaction (median of 63) | 1.565 ms | 1.119 ms |
| Fuzzy search, control (no Laravel) | 7.74 ms | 7.76 ms |
| Launch → cached projects frame (median of 10) | 218 ms | 215 ms |
| Keystroke → results frame (median of 30) | 46.1 ms | 46.8 ms |
| Peak RSS | 112.8 MiB | 113.1 MiB |

Why the build is slower with fewer crates: sqlx and ring are no longer compiled (about −40 CPU s), but
laravel-rust-core 0.4 enables rustls' `aws_lc_rs` provider with `prefer-post-quantum` (see its `src/tls.rs`),
which builds aws-lc-sys from C sources with cmake (+54 to +81 CPU s).

The 0.4 build opens a catalog created by 0.2: the migrations table is unchanged and all projects remain.
