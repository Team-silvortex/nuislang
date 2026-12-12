# Nuis beta-0.20.0 Git Snapshot

Audit date: 2026-12-12.

| Identity | Git commit | Commit date |
| --- | --- | --- |
| Previous minor tip, beta-0.19.9 | `6263f57f` | 2026-12-07 |
| Latest committed patch at this audit, beta-0.20.0 | `0364202d` | 2026-12-12 |

This minor starts at `0364202d`. The documentation follow-up records that
commit without changing the project version. Resolve the entry from Git
rather than using the current branch tip or the Cargo package version:

```sh
git log main --first-parent --format='%h %as %s' --grep='^beta-0\.20\.0$'
```

The [application-led mainline](../current-mainline-map.md) follows an image
from an ns-nova window through Shader submission and into a separate batch
session. This checkpoint covers:

- [Crop, filter and reopen](../reference/nuis-bootstrap-token-hex.md#window-to-batch-handoff):
  distinguish the selected source pixels from the transformed preview.
- [Reflected fragment bindings](../reference/nuis-native-ns-nova-image-showcase.md#reflected-fragment-bindings):
  check the compiled layout, request and live upload together before dispatch.
- [Failure after upload](../reference/nuis-bootstrap-token-hex.md#adapter-failure-after-upload):
  an adapter error retires the request without committing it. Worker exit,
  carrier release and visible delivery are separate observations.

Stage0 and a component-seeded candidate were checked on one M2 Metal backend.
This is not full compiler self-hosting or evidence of GPU memory reclamation.
Output failure after GPU completion remains open. See the
[validation checklist](nuis-beta-0.20.0-release-checklist.md) for reproduction.
