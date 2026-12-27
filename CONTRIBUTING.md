# Contributing to Comix

**English** · [Español](CONTRIBUTING.es.md)

Thank you for wanting to help. You can write in English or Spanish.

## Bugs and ideas

Use the [issue templates](https://github.com/Softsoto/Comix/issues/new/choose).
Do not upload copyrighted comics: tell us the format and how the file was made.

## Code changes

1. Create a branch from `main`.
2. Build and run the tests:

       cargo build --release
       cargo test

   The interface tests open no windows: they leave captures in `target/ui`.
   The packages Linux needs are in `.github/workflows/linux.yml`.
3. Open a PR that explains what changes and why. If it changes the interface,
   include a screenshot.

Keep in mind:

- The period themes follow the look of the original Comix; style changes belong
  in the other themes or in a skin.
- Comix is GPL v2 or later. Code and libraries under incompatible licences, such
  as UnRAR, cannot be added.
- If you add a test that needs files, make them yourself or use public domain
  works.

By sending a change you agree to publish it under the project's licence
([COPYING](COPYING)).

© 2005-2009 Pontus Ekberg · © 2026 Sebastian Sotomontes
