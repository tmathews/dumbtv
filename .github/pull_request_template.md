## What this changes

<!-- One change per pull request. Link the issue when there is one. -->

## Tested on

- TV model (`ro.product.model`):
- Firmware (`ro.build.fingerprint`):

## Checklist

- [ ] I tested this on a real TV.
- [ ] When the launcher changed: `scripts/build.sh install`, then every row and the per-input menu checked with the remote.
- [ ] When `debloat.py` changed: `python3 scripts/debloat.py restore` works, and the TV still boots and switches inputs.
- [ ] `python3 scripts/privacy-check.py` shows no new warnings, or they're explained below.
- [ ] Nothing here sends data off the TV or needs the internet.
- [ ] README and `docs/tvs` updated when behaviour or setup changed.

## Notes

<!-- Anything the reviewer should know, such as new warnings or parts you couldn't test. -->
