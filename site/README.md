# Nuis public site

![Nuis social preview](../nuis-logo/Nuis_Social.png)

Visit the [developer preview](https://team-silvortex.github.io/nuislang/)
or open [index.html](index.html) in a local browser. The version badge links
to the [gamma-0.0.2 notes](gamma-0.0.2.html) and the corresponding
[source checkpoint](../docs/versioning/nuis-gamma-0.0.0-snapshot.md#gamma-002).

Earlier notes: [gamma-0.0.1](gamma-0.0.1.html), [gamma-0.0.0](gamma-0.0.0.html),
[beta-0.20.9](beta-0.20.9.html),
[beta-0.20.8](beta-0.20.8.html), [beta-0.20.7](beta-0.20.7.html),
[beta-0.20.3](beta-0.20.3.html),
[beta-0.20.2](beta-0.20.2.html), [beta-0.20.1](beta-0.20.1.html)
and the [minor entry](beta-0.20.0.html).
This is an English developer preview, not a binary distribution. The code
examples are excerpts, not a compiler or GPU running in the browser.

## Stage the static files

From the repository root, choose a **new** directory:

```sh
bash scripts/stage-site.sh target/nuis-site
```

Open `target/nuis-site/index.html` to check the result. Only the contents of
that directory are intended for a static host, at its root or on a subpath.
No server runtime, package install, external fonts or analytics are needed.
Staging neither uploads the site nor creates a Git tag or GitHub Release.

## Publish the preview

After reviewing the staged files, run [Publish developer preview](../.github/workflows/pages.yml)
from `main` in GitHub Actions, or use `gh workflow run pages.yml --ref main`.
Pushes and pull requests do not publish the site. Only the deployment job
can publish the checked artifact to GitHub Pages.

For a new release, add a dated page, keep its source links pinned to the
checkpoint and update the homepage and navigation. Check the
[validation checklist](../docs/versioning/nuis-gamma-0.0.0-release-checklist.md)
before making public claims about hardware or self-hosting.

## Social card

The [card layout](social.html) uses the original [Nuis mark](../nuis-logo/README.md).
Capture its viewport at 1280 x 640 CSS pixels, scale 1. For example, with a
Chromium executable on your path, from the repository root:

```sh
chromium --headless --hide-scrollbars --window-size=1280,640 \
  --force-device-scale-factor=1 --screenshot="nuis-logo/Nuis_Social.png" \
  site/social.html
```

Open Graph metadata points to the PNG deployed with the site.
For repository links, upload the
[PNG](../nuis-logo/Nuis_Social.png) separately under
[GitHub Settings > Social preview](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/customizing-your-repositorys-social-media-preview).
