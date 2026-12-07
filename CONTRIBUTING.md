# Contributing

Which changes dumbtv accepts, and how to send them.

dumbtv is developed and tested on one TV, see [docs/tvs](docs/tvs). Reports
and changes from other hardware are the most useful contributions.

## Reports

[Open an issue](../../issues/new/choose) with one of the templates:

- **Bug report**: a broken feature or a failing script.
- **TV report**: results from a TV not yet in `docs/tvs`, including when
  everything works.
- **Idea**: a suggested change. Check the scope below first.

Every report needs the TV's details:

```sh
python3 scripts/adb.py shell getprop ro.product.model
python3 scripts/adb.py shell getprop ro.build.fingerprint
```

## Scope

dumbtv is a home screen with nothing in it.

Accepted:

- Support for other TVs, without breaking tested ones.
- Debloat packages for other models.
- Bug fixes and clearer error messages.
- Privacy check improvements.
- Documentation fixes.

Not accepted:

- Anything that sends data off the TV or needs the internet.
- Apps, shortcuts, channel guides, recommendations or ads on the home screen.
- Java, Kotlin, Gradle or OpenGL in the launcher.
- Dependencies that only save a few lines.

When in doubt, open an issue before writing code.

## Supporting another TV

- Brand or model specifics are detected at run time, with a fallback to
  standard Android. The connection state already falls back to
  `getInputState()` without Sony's provider.
- Packages specific to a model go in the `scripts/debloat.py` list under a comment
  naming the model. Other TVs print "not installed" for them and move on.
- Each tested TV gets a page in `docs/tvs`, named `<brand>-<model>.md`. Use
  [sony-bravia-4k-gb.md](docs/tvs/sony-bravia-4k-gb.md) as the template.

## Pull requests

1. One change per pull request.
2. Tested on a real TV, with its model and firmware in the description.
3. Launcher changes: `scripts/build.sh install`, then every entry and the
   per-input menu checked with the remote.
4. `debloat.py` changes: `python3 scripts/debloat.py restore` also checked, and the TV
   still boots and switches inputs.
5. `python3 scripts/privacy-check.py` shows no new warnings, or they're explained.
6. README and `docs/tvs` updated when behaviour or setup changes.

Each pull request is tested on the maintainer's Bravia before merging.
Changes that can't be checked there may wait for a second tester with the
same hardware.

## Code style

- Rust: `cargo fmt` in `launcher/`.
- Python: standard library only, Python 3.8 or later. Scripts that talk to
  the TV run on Linux, macOS and Windows.
- Shell (Linux build only): bash, starting with `set -euo pipefail`.
- Comments explain why, not what.

## Writing style

Short, plain sentences. Commands before their explanation. Limits stated
flatly ("X isn't supported"). No em dashes.
