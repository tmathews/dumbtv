# Contributing

This page explains which changes dumbtv accepts and how to send them.

dumbtv is developed on one TV (see [Other TVs](README.md#other-tvs)). The
maintainer can only test on that TV, so reports and changes from other
hardware are the most useful help you can give.

## Reports

[Open an issue](../../issues/new/choose) and pick a template:

- **Bug report**: something broke on a TV, or a script failed.
- **TV report**: you tried dumbtv on a TV that isn't listed as tested. Send
  it even when everything worked, so the tested list can grow.
- **Idea**: a change you'd like to see. Check the scope below first.

Every report needs your TV's details. Get them with:

```sh
source env.sh
adb shell getprop ro.product.model
adb shell getprop ro.build.fingerprint
```

The first line is the model, the second is the exact firmware build.

## What fits

dumbtv is a home screen with nothing in it. These changes are welcome:

- Support for other TVs, as long as the tested TV keeps working.
- Packages to add to, or keep out of, `debloat.sh` for a model.
- Bug fixes, and clearer messages when something fails.
- Better privacy checks.
- Documentation fixes.

These changes aren't accepted:

- Anything that sends data off the TV or needs the internet at run time.
- Apps, app shortcuts, channel guides, recommendations or ads on the home
  screen.
- Java, Kotlin, Gradle or OpenGL in the launcher. It stays a `NativeActivity`
  drawn in software.
- New dependencies that only save a few lines.

When you aren't sure, open an issue before you write the code.

## Supporting another TV

When something is specific to a brand or model, the launcher should detect it
at run time and fall back to standard Android. For example, the connection
circles already fall back to `getInputState()` when Sony's table isn't there.
A check on `ro.product.model` or on whether a package exists both work.

For `debloat.sh`, keep shared packages in the main list. Packages that only
exist on your model can go in the same list, under a comment naming the
model. On other TVs, `pm uninstall` prints "not installed" for them and the
script moves on.

## Pull requests

1. Keep each pull request to one change.
2. Test it on a real TV. Say which model and firmware in the pull request.
3. When you changed the launcher, run `./build.sh install` and use the remote
   to check every row and the per-input menu.
4. When you changed `debloat.sh`, run `./debloat.sh restore` too, and check
   that the TV still boots and switches inputs.
5. Run `./privacy-check.sh` and note any new warnings.
6. Update the README when the behaviour or the setup changes.

The maintainer tests each pull request on the 2016 Bravia before merging.
Because that's one TV, a change that can't be checked there may wait for a
second person with the same hardware to confirm it.

### Code style

- Match the code around your change. The launcher isn't formatted with
  `cargo fmt`, so don't reformat lines you didn't change.
- Shell scripts are bash and start with `set -euo pipefail` (or `-uo` when a
  failed command shouldn't stop the script, as in `debloat.sh`).
- Comments say why, not what. Match the tone of the existing ones.

### Writing style

The README and comments use short, plain sentences. Address the reader as
"you", put the command before its explanation, and state limits flatly ("X
isn't supported"). Don't use em dashes.

## License

By sending a pull request, you agree that your change is released under the
[MIT License](LICENSE).
