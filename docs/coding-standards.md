# Coding standards

- Rust 2021 or newer.
- `cargo clippy --all-targets -- -D warnings` is clean.
- Library code does not call `unwrap` outside tests.
- `mnemic-core` returns errors with `thiserror`.
- Every commit is a Conventional Commit.
- The `conventional commits` check enforces pull request titles (`.github/workflows/ci.yml` line 79). The Linear id goes only in the pull request body as `Fixes SYL-N`.
