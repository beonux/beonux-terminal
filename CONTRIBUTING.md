# Contributing to beonux-terminal

1. Read [the design](docs/DESIGN.md). A change to what must hold begins there.
2. Until 0.0.1 is released, `main` is empty and all work is on `feat/v0.0.1`: branch from there. After that, branch from `main` as `feat/v<next-version>`. Never commit directly to `main`.
3. Run `make test` and `make coverage` locally and ensure all checks pass.
4. Add no unapproved third-party dependencies.
5. Open a pull request against `main`.

Write a test for each way it can go wrong, not only for the right one. See it fail once.
